//! 段5縦切り: 写像可能なエフェクトチェーンを ephekta 経由で実行する。
//! 受け渡しは現時点CPUピクセル経由（Rgba16Float readback → f32 →
//! ephekta → f16 write）。ゼロコピーは ngpu import 設計確定後に差し替える。
//! 失敗時は false を返し、従来wgpu経路へフォールバックする。

use super::*;
use std::collections::HashMap;

impl RenderEngine {
    pub(super) fn try_ephekta_chain(
        &mut self,
        src: &wgpu::Texture,
        dst: &wgpu::Texture,
        chain: &[(String, HashMap<String, Value>)],
    ) -> bool {
        if std::env::var_os("ZEXIUM_NO_EPHEKTA").is_some() {
            return false;
        }
        let mapped: Vec<(String, HashMap<String, f32>)> = chain
            .iter()
            .map(|(id, params)| {
                let params = params
                    .iter()
                    .filter_map(|(k, v)| match v {
                        Value::Number(n) => Some((k.clone(), *n)),
                        Value::Bool(b) => Some((k.clone(), if *b { 1.0 } else { 0.0 })),
                        Value::Enum(i) => Some((k.clone(), *i as f32)),
                        _ => None,
                    })
                    .collect();
                (id.clone(), params)
            })
            .collect();
        if !zexium_ephekta::chain_mappable(&mapped) {
            return false;
        }
        if self.ephekta_chain.is_none() {
            self.ephekta_chain = Some(zexium_ephekta::EphektaChain::new().ok());
        }
        let Some(Some(chain_runner)) = &self.ephekta_chain else {
            return false;
        };
        let Some(pixels) = self.read_texture_f32(src) else {
            return false;
        };
        let Ok(out) = chain_runner.run([self.render_width, self.render_height], &pixels, &mapped)
        else {
            return false;
        };
        self.write_texture_f32(dst, &out);
        true
    }

    fn read_texture_f32(&self, texture: &wgpu::Texture) -> Option<Vec<[f32; 4]>> {
        let (width, height) = (self.render_width, self.render_height);
        let unpadded = width * 8;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = unpadded.div_ceil(align) * align;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ephekta Readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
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
        super::locked_submit(&self.queue, [encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        rx.recv().ok()?.ok()?;
        let data = slice.get_mapped_range().ok()?;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for row in 0..height as usize {
            let start = row * padded as usize;
            for px in data[start..start + unpadded as usize].chunks_exact(8) {
                let mut out = [0.0f32; 4];
                for (i, ch) in px.chunks_exact(2).enumerate() {
                    out[i] = half::f16::from_le_bytes([ch[0], ch[1]]).to_f32();
                }
                pixels.push(out);
            }
        }
        drop(data);
        buffer.unmap();
        Some(pixels)
    }

    fn write_texture_f32(&self, texture: &wgpu::Texture, pixels: &[[f32; 4]]) {
        let (width, height) = (self.render_width, self.render_height);
        let mut bytes = Vec::with_capacity(pixels.len() * 8);
        for px in pixels {
            for v in px {
                bytes.extend_from_slice(&half::f16::from_f32(*v).to_le_bytes());
            }
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 8),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
}
