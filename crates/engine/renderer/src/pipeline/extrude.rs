//! 押し出し。画像の不透明な輪郭から三角形メッシュを作り、深度テストで描く。
//!
//! 頂点は頂点シェーダが画像を読んで作る。側面、両面の順に並ぶ。

use super::warp::homography;
use super::{
    Access, Color, ColorAttachment, LoadOp, RenderEngine, RenderPassDesc, RenderPipeline,
    ResourceAccess, ResourceUse, StoreOp, Texture, create_render_target, shaders,
};
use ngpu::api::{BufferDesc, BufferFlags, BufferKind};
use zexium_foundation::num::real;
use zexium_object_api::UNIT_SIZE_PX;

/// 輪郭を調べる升目の 1 辺の画素数。
const CELL: u32 = 2;
/// 升目 1 つの頂点数。側面の四角形が最大 2 枚。
const CELL_VERTICES: u32 = 12;

const SHADER: &str = include_str!("extrude.slang");

/// 押し出しの指定。
pub(super) struct Extrusion {
    /// 厚み（画素）。
    pub(super) depth: f32,
    /// 側面の明るさ。
    pub(super) shade: f32,
    pub(super) opacity: f32,
}

impl RenderEngine {
    fn extrude_pipeline(&mut self) -> RenderPipeline {
        self.extrude_pipeline
            .get_or_insert_with(|| shaders::build_extrude_pipeline(&self.device, SHADER))
            .clone()
    }

    /// `from` の配置で描いた `texture` を、`to` の配置の立体にする。
    pub(super) fn extrude(
        &mut self,
        texture: &Texture,
        from: &[f32; 16],
        to: &[f32; 16],
        extrusion: &Extrusion,
    ) {
        const IDENTITY: [f32; 16] = zexium_effect_api::placement::IDENTITY;
        // 面が潰れる配置は何も見えない。
        let rows = homography(&IDENTITY, from).unwrap_or_default();
        let [width, height] = [self.render_width, self.render_height];
        let pixels = |side: u32| real(usize::try_from(side).unwrap_or(usize::MAX));
        let columns = width.div_ceil(CELL).saturating_add(1);
        let cells = columns.saturating_mul(height.div_ceil(CELL).saturating_add(1));
        let opacity = extrusion.opacity.clamp(0.0, 1.0);
        let uniforms: Vec<u8> = to
            .iter()
            .copied()
            .chain(rows.iter().flat_map(|&[x, y, z]| [x, y, z, 0.0]))
            .chain([
                pixels(width),
                pixels(height),
                // 行列の z の 1 単位は `UNIT_SIZE_PX` 画素。
                extrusion.depth.max(0.0) / UNIT_SIZE_PX,
                extrusion.shade,
            ])
            .chain([
                (opacity * 0.5).max(1.0 / 255.0),
                pixels(CELL),
                pixels(columns),
                opacity,
            ])
            .flat_map(f32::to_le_bytes)
            .collect();
        let pipeline = self.extrude_pipeline();
        let Ok(buffer) = self.device.create_buffer(&BufferDesc {
            label: Some("Extrude Uniforms"),
            size: uniforms.len() as u64,
            kind: BufferKind::Scattered,
            element_stride: u32::try_from(uniforms.len()).ok(),
            flags: BufferFlags::COPY_DST,
        }) else {
            return;
        };
        if self.queue.write_buffer(&buffer, 0, &uniforms).is_err() {
            return;
        }
        let (Some(image), Some(slot)) = (
            texture.bindless_id(ResourceAccess::Read, 0),
            buffer.bindless_id(ResourceAccess::Read),
        ) else {
            return;
        };
        let target = create_render_target(&self.device, width, height);
        let mut encoder = self.device.create_command_encoder(Some("Extrude Encoder"));
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDesc {
                label: Some("Extrude Pass"),
                colors: &[ColorAttachment {
                    target: &target,
                    index: 0,
                    load: LoadOp::Clear(Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    store: StoreOp::Store,
                }],
                depth_clear: Some(1.0),
            });
            pass.declare_uses(&[
                ResourceUse::texture(texture, Access::READ | Access::SAMPLED),
                ResourceUse::buffer(&buffer, Access::READ),
            ]);
            pass.set_pipeline(&pipeline);
            pass.set_bindings(&[image, slot], &[0]);
            let vertices = cells.saturating_mul(CELL_VERTICES).saturating_add(12);
            pass.draw(0..vertices, 0..1);
        }
        encoder.copy_render_target_to_texture(&target, texture);
        self.submit(encoder);
    }
}
