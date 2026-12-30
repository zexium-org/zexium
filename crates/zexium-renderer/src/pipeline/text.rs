//! テキスト描画。CPUでラスタライズし、ngpuテクスチャへアップロードする。

use super::*;
use ab_glyph::{FontVec, VariableFont};
use fontique::{
    Attributes, Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, GenericFamily,
    QueryFamily, QueryFont, QueryStatus, SourceCache,
};
use ngpu::api::{TextureDataLayout, TextureDesc, TextureFlags, TextureFormat, TextureKind};
use zexium_ecs::components::{TextAlign, TextContent};
use zexium_media_runtime::text::{HAlign, TextLayout, layout, rasterize};

pub(super) struct RasterTarget {
    /// 再描画を省く鍵。毎フレーム描き直す画像は `None`。
    pub(super) content: Option<TextContent>,
    pub(super) texture: Texture,
}

pub(super) struct FontSource {
    collection: Collection,
    cache: SourceCache,
}

impl FontSource {
    pub(super) fn system() -> Self {
        Self {
            collection: Collection::new(CollectionOptions {
                system_fonts: true,
                ..CollectionOptions::default()
            }),
            cache: SourceCache::new_shared(),
        }
    }

    /// `family` を優先し、存在しない場合は `sans-serif` を返す。
    pub(super) fn load(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let mut query = self.collection.query(&mut self.cache);
        query.set_families([
            QueryFamily::Named(family),
            QueryFamily::Generic(GenericFamily::SansSerif),
        ]);
        query.set_attributes(Attributes::new(
            FontWidth::NORMAL,
            if italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
            if bold {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            },
        ));
        let mut font = None;
        query.matches_with(|candidate| {
            font = instantiate(candidate);
            match font {
                Some(_) => QueryStatus::Stop,
                None => QueryStatus::Continue,
            }
        });
        font
    }
}

fn instantiate(candidate: &QueryFont) -> Option<FontArc> {
    let bytes = candidate.blob.as_ref().to_vec();
    let mut font = FontVec::try_from_vec_and_index(bytes, candidate.index).ok()?;
    for (tag, value) in candidate.synthesis.variation_settings() {
        font.set_variation(&tag.to_bytes(), value);
    }
    Some(FontArc::new(font))
}

const fn h_align(align: TextAlign) -> HAlign {
    match align {
        TextAlign::Left => HAlign::Left,
        TextAlign::Center => HAlign::Center,
        TextAlign::Right => HAlign::Right,
    }
}

impl RenderEngine {
    fn resolve_font(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let key = (family.to_owned(), bold, italic);
        if let Some(font) = self.fonts.get(&key) {
            return Some(font.clone());
        }
        let font = self.font_source.load(family, bold, italic)?;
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

    /// 描画済みテキストの寸法を返す。内容が前回と同一の場合は再描画しない。
    pub(super) fn render_text_target(
        &mut self,
        clip_instance: u64,
        content: &TextContent,
    ) -> Option<(u32, u32)> {
        if let Some(target) = self.raster_targets.get(&clip_instance)
            && target.content.as_ref() == Some(content)
        {
            return Some((target.texture.width(), target.texture.height()));
        }
        let font = self.resolve_font_stack(
            &content.font_family_stack,
            &content.text,
            content.bold,
            content.italic,
        )?;
        let text_layout = layout(&font, &content.text, content.font_size, content.line_height);
        let TextLayout { width, height, .. } = text_layout;
        let mut pixels = rasterize(&font, &text_layout, content.color, h_align(content.align));
        if content.outline_width > 0.0 {
            apply_outline_cpu(&mut pixels, width, height, content);
        }
        let texture = self.upload_raster(&pixels, width, height)?;
        self.raster_targets.insert(
            clip_instance,
            RasterTarget {
                content: Some(content.clone()),
                texture,
            },
        );
        Some((width, height))
    }

    pub(super) fn upload_raster(
        &self,
        pixels: &[[f32; 4]],
        width: u32,
        height: u32,
    ) -> Option<Texture> {
        let bytes: Vec<u8> = pixels
            .as_flattened()
            .iter()
            .flat_map(|value| half::f16::from_f32(*value).to_le_bytes())
            .collect();
        let texture = self
            .device
            .create_texture(&TextureDesc {
                label: Some("Text Target"),
                width,
                height,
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
                &TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            )
            .ok()?;
        Some(texture)
    }
}

/// 旧text_outlineエフェクト代替のCPU膨張。
fn apply_outline_cpu(pixels: &mut [[f32; 4]], width: u32, height: u32, tc: &TextContent) {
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
