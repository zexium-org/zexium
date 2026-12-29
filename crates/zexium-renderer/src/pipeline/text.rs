//! テキスト描画（段5 sliceB）。
//!
//! グリフ描画はwgpu_textブラシがwgpuテクスチャへ描くため、
//! ここが境界になる。描画結果はCPU読み戻し→ngpuテクスチャへ
//! アップロードし、frame/draw側はngpu型だけを見る。
//! アウトラインは旧text_outlineエフェクト（Slang）代替として
//! CPU膨張で適用する。

use super::*;
use ngpu::api::{Texture, TextureDesc, TextureFlags, TextureFormat, TextureKind};

pub(super) struct TextRenderTarget {
    texture: wgpu::Texture,
    brush: TextBrush,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) ngpu_texture: Option<Texture>,
}

pub(super) fn load_font_bytes(family: &str, bold: bool, italic: bool) -> Option<Vec<u8>> {
    use font_kit::family_name::FamilyName;
    use font_kit::properties::{Properties, Style, Weight};
    use font_kit::source::SystemSource;
    let requested = if family.is_empty() {
        FamilyName::SansSerif
    } else {
        FamilyName::Title(family.to_owned())
    };
    let mut properties = Properties::new();
    properties.weight(if bold { Weight::BOLD } else { Weight::NORMAL });
    properties.style(if italic { Style::Italic } else { Style::Normal });
    let source = SystemSource::new();
    let handle = source
        .select_best_match(&[requested, FamilyName::SansSerif], &properties)
        .ok()?;
    let font = handle.load().ok()?;
    let data = font.copy_font_data()?;
    eprintln!(
        "{}",
        t!(
            "[Zexium] フォント解決: %{arg0}",
            arg0 = format!("{family} bold={bold} italic={italic}")
        )
    );
    Some(data.to_vec())
}

fn wgpu_device() -> Option<&'static (wgpu::Device, wgpu::Queue)> {
    use std::sync::OnceLock;
    static DEVICE: OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                flags: wgpu::InstanceFlags::default(),
                memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
                backend_options: wgpu::BackendOptions::default(),
                display: None,
            });
            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::None,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                }))
                .ok()?;
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
        })
        .as_ref()
}

impl RenderEngine {
    fn resolve_font(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let key = (family.to_owned(), bold, italic);
        if let Some(font) = self.fonts.get(&key) {
            return Some(font.clone());
        }
        let bytes = load_font_bytes(family, bold, italic)?;
        let font = FontArc::try_from_vec(bytes).ok()?;
        self.fonts.insert(key, font.clone());
        Some(font)
    }

    pub(super) fn resolve_font_stack(
        &mut self,
        stack: &[String],
        text: &str,
        bold: bool,
        italic: bool,
    ) -> Option<FontArc> {
        let mut fallback: Option<FontArc> = None;
        for family in stack {
            let Some(font) = self.resolve_font(family, bold, italic) else {
                continue;
            };
            let covers_all = text.chars().all(|c| c == '\n' || font.glyph_id(c).0 != 0);
            if covers_all {
                return Some(font);
            }
            fallback = Some(font);
        }
        fallback.or_else(|| self.resolve_font("", bold, italic))
    }

    /// テキストを描画し、ngpuテクスチャとして保持する。
    pub(super) fn render_text_target(
        &mut self,
        clip_instance: u64,
        font: &FontArc,
        tc: &zexium_ecs::components::TextContent,
        text_layout: &zexium_media_runtime::text::TextLayout,
    ) -> Option<(u32, u32)> {
        let (tex_w, tex_h) = (text_layout.width.max(1), text_layout.height.max(1));
        let (wgpu_device, wgpu_queue) = wgpu_device()?;
        let needs_rebuild = match self.text_targets.get(&clip_instance) {
            Some(t) => t.width != tex_w || t.height != tex_h,
            None => true,
        };
        if needs_rebuild {
            let texture = wgpu_device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Text Target"),
                size: wgpu::Extent3d {
                    width: tex_w,
                    height: tex_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let brush = BrushBuilder::using_font(font.clone()).build(
                wgpu_device,
                tex_w,
                tex_h,
                wgpu::TextureFormat::Rgba16Float,
            );
            self.text_targets.insert(
                clip_instance,
                TextRenderTarget {
                    texture,
                    brush,
                    width: tex_w,
                    height: tex_h,
                    ngpu_texture: None,
                },
            );
        }
        let h_align = match tc.align {
            zexium_ecs::components::TextAlign::Left => zexium_media_runtime::text::HAlign::Left,
            zexium_ecs::components::TextAlign::Center => zexium_media_runtime::text::HAlign::Center,
            zexium_ecs::components::TextAlign::Right => zexium_media_runtime::text::HAlign::Right,
        };
        let sections = zexium_media_runtime::text::build_sections(
            tc.color,
            tc.font_size,
            h_align,
            text_layout,
            tex_w,
            tex_h,
        );
        let section_refs: Vec<&_> = sections.iter().collect();
        let target = self.text_targets.get_mut(&clip_instance)?;
        {
            let view = target
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let _ = target.brush.queue(wgpu_device, wgpu_queue, section_refs);
            let mut encoder = wgpu_device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Text Glyph Encoder"),
            });
            {
                let mut glyph_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Text Glyph Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                target.brush.draw(&mut glyph_pass);
            }
            wgpu_queue.submit([encoder.finish()]);
        }
        let mut pixels = read_wgpu_rgba16f(wgpu_device, wgpu_queue, &target.texture, tex_w, tex_h)?;
        if tc.outline_width > 0.0 {
            apply_outline_cpu(&mut pixels, tex_w, tex_h, tc);
        }
        let mut bytes = Vec::with_capacity(pixels.len() * 8);
        for px in &pixels {
            for v in px {
                bytes.extend_from_slice(&half::f16::from_f32(*v).to_le_bytes());
            }
        }
        let texture = self
            .device
            .create_texture(&TextureDesc {
                label: Some("Text Target (ngpu)"),
                width: tex_w,
                height: tex_h,
                format: TextureFormat::Rgba16Float,
                kind: TextureKind::Interpolated,
                flags: TextureFlags::COPY_DST,
                mip_levels: 1,
            })
            .ok()?;
        self.queue
            .write_texture(
                &texture,
                &bytes,
                &ngpu::api::TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width: tex_w,
                    height: tex_h,
                },
            )
            .ok()?;
        target.ngpu_texture = Some(texture);
        Some((tex_w, tex_h))
    }
}

fn read_wgpu_rgba16f(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Option<Vec<[f32; 4]>> {
    let unpadded = width * 8;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Text Readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Text Readback Encoder"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
    rx.recv().ok()?.ok()?;
    let mapped = slice.get_mapped_range().ok()?;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        for px in mapped[start..start + unpadded as usize].chunks_exact(8) {
            let mut out = [0.0f32; 4];
            for (i, ch) in px.chunks_exact(2).enumerate() {
                out[i] = half::f16::from_le_bytes([ch[0], ch[1]]).to_f32();
            }
            pixels.push(out);
        }
    }
    drop(mapped);
    buffer.unmap();
    Some(pixels)
}

/// 旧text_outlineエフェクト代替のCPU膨張。
fn apply_outline_cpu(
    pixels: &mut [[f32; 4]],
    width: u32,
    height: u32,
    tc: &zexium_ecs::components::TextContent,
) {
    let radius = tc.outline_width.ceil().max(1.0) as i32;
    let (w, h) = (width as i32, height as i32);
    let src: Vec<[f32; 4]> = pixels.to_vec();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if src[idx][3] > 0.0 {
                continue;
            }
            let mut covered = false;
            'outer: for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    if src[(ny * w + nx) as usize][3] > 0.0 {
                        covered = true;
                        break 'outer;
                    }
                }
            }
            if covered {
                pixels[idx] = tc.outline_color;
            }
        }
    }
}
