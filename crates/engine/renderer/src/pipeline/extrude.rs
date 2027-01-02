//! 押し出し。ephekta が画像の輪郭から作るメッシュを、深度テストで描く。
//!
//! 同じメッシュと深度を、レイトレーシングの影と反射が使う。

use super::warp::homography;
use super::{
    Buffer, BufferUse, Color, ColorAttachment, LoadOp, PushWords, RenderEngine, RenderPassDesc,
    RenderPipeline2, ResourceAccess, ResourceUse, StoreOp, Target2, Texture, TextureUse,
    create_scattered_buffer, create_texture, encoder, shaders,
};
use ngpu::api::device::SlotPolicy;
use ngpu::api::encoder::DrawRange;
use ngpu::api::pipeline::{RenderTargetDesc, SampleCount};
use ngpu::api::resource::{
    BufferSlice, DepthFormat, DirectInterpolatedKind, Extent2D, MipLevels, RenderFormat,
    StorageFormat, TextureDesc, TextureFlags,
};
use zexium_ephekta::{Extrusion as Spec, Mesh, Surface};
use zexium_foundation::num::real;
use zexium_object_api::UNIT_SIZE_PX;

const SHADER: &str = include_str!("extrude.slang");

/// 押し出しの指定。
pub(super) struct Extrusion {
    /// 厚み（画素）。
    pub(super) depth: f32,
    /// 側面の明るさ。
    pub(super) shade: f32,
    pub(super) opacity: f32,
}

/// クリップごとの立体。毎フレーム作り直し、バッファは使い回す。
/// 描く間しか使わない色と深度テストは、`RenderEngine::extrude_target` を共有する。
pub(super) struct Solid<'d> {
    /// 押し出す前の画像。
    source: Texture<'d>,
    /// 見えている面の奥行き。
    depth: Texture<'d>,
    mesh: Option<Mesh<'d>>,
    /// このフレームで描いたか。
    pub(super) drawn: bool,
}

impl<'d> RenderEngine<'d> {
    fn extrude_pipeline(&mut self) -> Result<RenderPipeline2<'d>, String> {
        if let Some(pipeline) = &self.extrude_pipeline {
            return Ok(pipeline.clone());
        }
        let pipeline = shaders::build_extrude_pipeline(&self.device, SHADER)?;
        Ok(self.extrude_pipeline.insert(pipeline).clone())
    }

    /// このフレームで描いた `clip_instance` の立体。
    pub(super) fn surface(&self, clip_instance: u64) -> Option<Surface<'d>> {
        let solid = self
            .solids
            .get(&clip_instance)
            .filter(|solid| solid.drawn)?;
        Some(Surface {
            mesh: solid.mesh.clone()?,
            depth: solid.depth.clone(),
        })
    }

    /// `from` の配置で描いた `texture` を、`to` の配置の立体にする。
    /// 描けた場合は `pool` の深度へ立体の深度を写し、`true` を返す。
    pub(super) fn extrude(
        &mut self,
        clip_instance: u64,
        pool: usize,
        texture: &Texture<'d>,
        from: &[f32; 16],
        to: &[f32; 16],
        extrusion: &Extrusion,
    ) -> bool {
        let result = self.try_extrude(clip_instance, pool, texture, from, to, extrusion);
        if let Err(err) = &result {
            eprintln!("{}", t!("[Zexium] ephekta実行失敗: %{arg0}", arg0 = err));
        }
        result.is_ok()
    }

    fn try_extrude(
        &mut self,
        clip_instance: u64,
        pool: usize,
        texture: &Texture<'d>,
        from: &[f32; 16],
        to: &[f32; 16],
        extrusion: &Extrusion,
    ) -> Result<(), String> {
        const IDENTITY: [f32; 16] = zexium_effect_api::placement::IDENTITY;
        let [width, height] = [self.render_width, self.render_height];
        let mut solid = match self.solids.remove(&clip_instance) {
            Some(solid) if [solid.source.width(), solid.source.height()] == [width, height] => {
                solid
            }
            _ => Solid {
                source: create_texture(&self.device, "Extrude Source", width, height)?,
                depth: self
                    .device
                    .create_texture(
                        SlotPolicy::Wait,
                        &TextureDesc {
                            label: Some("Extrude Depth"),
                            extent: Extent2D::new(
                                std::num::NonZeroU32::new(width.max(1))
                                    .unwrap_or(std::num::NonZeroU32::MIN),
                                std::num::NonZeroU32::new(height.max(1))
                                    .unwrap_or(std::num::NonZeroU32::MIN),
                            ),
                            kind: DirectInterpolatedKind {
                                format: StorageFormat::R32Float,
                            },
                            flags: TextureFlags::COPY_DST,
                            mip_levels: MipLevels::ONE,
                        },
                    )
                    .map(ngpu::api::resource::Texture::erase_kind)
                    .map_err(|e| e.to_string())?,
                mesh: None,
                drawn: false,
            },
        };
        self.copy_texture(texture, &solid.source, width, height);
        let opacity = extrusion.opacity.clamp(0.0, 1.0);
        let spec = Spec {
            image: solid.source.clone(),
            // 面が潰れる配置は何も見えない。
            rows: homography(&IDENTITY, from).unwrap_or_default(),
            mvp: *to,
            // 行列の z の 1 単位は `UNIT_SIZE_PX` 画素。
            half_depth: extrusion.depth.max(0.0) * 0.5 / UNIT_SIZE_PX,
            threshold: (opacity * 0.5).max(1.0 / 255.0),
            shade: extrusion.shade,
            opacity,
        };
        let mesh = self.compositor()?.extrude(&spec, solid.mesh.take())?;
        let pixels = self
            .effect_object_pool
            .get(pool)
            .ok_or("描き先がありません")?
            .depth
            .clone();
        self.draw_mesh(&mesh, to, texture, &solid.depth, &pixels)?;
        solid.mesh = Some(mesh);
        solid.drawn = true;
        self.solids.insert(clip_instance, solid);
        Ok(())
    }

    /// 描き先。寸法が同じ間は使い回す。
    fn extrude_target(&mut self, width: u32, height: u32) -> Result<Target2<'d>, String> {
        let size = [width, height].map(|side| side.max(1));
        if let Some(target) = self
            .extrude_target
            .as_ref()
            .filter(|target| [target.width(), target.height()] == size)
        {
            return Ok(target.clone());
        }
        let nonzero =
            |value: u32| std::num::NonZeroU32::new(value).unwrap_or(std::num::NonZeroU32::MIN);
        let target = self
            .device
            .create_render_target(
                SlotPolicy::Wait,
                &RenderTargetDesc {
                    label: Some("Extrude Target"),
                    extent: Extent2D::new(nonzero(size[0]), nonzero(size[1])),
                    color_formats: [RenderFormat::Rgba16Float, RenderFormat::R32Float],
                    depth: Some(DepthFormat::Depth32Float),
                    sample_count: SampleCount::X1,
                },
            )
            .map_err(|e| e.to_string())?;
        Ok(self.extrude_target.insert(target).clone())
    }

    /// `mesh` を描き、色を `color` へ、奥行きを `depth` へ、画面の深度を `pixels` へ写す。
    fn draw_mesh(
        &mut self,
        mesh: &Mesh<'d>,
        mvp: &[f32; 16],
        color: &Texture<'d>,
        depth: &Texture<'d>,
        pixels: &Buffer<'d>,
    ) -> Result<(), String> {
        let target = self.extrude_target(color.width(), color.height())?;
        let drawn_depth = target.texture(1).map_err(|e| e.to_string())?.erase_kind();
        let size = [color.width(), color.height()]
            .map(|side| real(usize::try_from(side).unwrap_or(usize::MAX)));
        let [scale, offset] = clip_depth(mvp);
        let uniforms: Vec<u8> = [size[0], size[1], scale, offset]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let pipeline = self.extrude_pipeline()?;
        let buffer = create_scattered_buffer(&self.device, "Extrude Uniforms", 16, 16)?;
        self.queue
            .write_buffer_sync(&buffer, 0, &uniforms)
            .map_err(|e| e.to_string())?;
        let missing = || "bindless ID がありません".to_owned();
        let ids = [
            mesh.image()
                .bindless_id(ResourceAccess::Read, 0)
                .ok_or_else(missing)?,
            mesh.geometry()
                .bindless_id(ResourceAccess::Read)
                .ok_or_else(missing)?,
            buffer
                .bindless_id(ResourceAccess::Read)
                .ok_or_else(missing)?,
        ];
        let clear = |index| ColorAttachment {
            target: &target,
            index,
            load: LoadOp::Clear(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }),
            store: StoreOp::Store,
        };
        let mut encoder = encoder(&self.device, "Extrude Encoder");
        {
            let mut pass = encoder
                .begin_render_pass(&RenderPassDesc {
                    label: Some("Extrude Pass"),
                    colors: &[clear(0), clear(1)],
                    depth_clear: Some(1.0),
                    proof: None,
                })
                .set_pipeline(&pipeline);
            pass.declare_uses(&[
                ResourceUse::texture(mesh.image(), TextureUse::FRAGMENT_SAMPLED_READ),
                ResourceUse::buffer(mesh.geometry(), BufferUse::VERTEX_STORAGE_READ),
                ResourceUse::buffer(&buffer, BufferUse::FRAGMENT_UNIFORM_READ),
            ]);
            pass.set_bindings(&ids, PushWords::new([0]));
            pass.draw(DrawRange::count(Mesh::VERTEX_COUNT), DrawRange::ONE);
        }
        encoder.copy_render_target_to_texture(&target, color);
        encoder.copy_render_target_depth_to_buffer(&target, &BufferSlice::whole(pixels));
        self.submit(encoder);
        self.copy_texture(&drawn_depth, depth, color.width(), color.height());
        Ok(())
    }
}

/// 投影の `clip_z = scale * clip_w + offset` の係数。画面の合成と同じ深度を立体に書く。
fn clip_depth(mvp: &[f32; 16]) -> [f32; 2] {
    let [_, _, z0, w0, _, _, z1, w1, _, _, z2, w2, _, _, z3, w3] = *mvp;
    let length = f32::mul_add(w2, w2, f32::mul_add(w1, w1, w0 * w0));
    if length <= f32::EPSILON {
        return [1.0, -1.0];
    }
    let scale = f32::mul_add(z2, w2, f32::mul_add(z1, w1, z0 * w0)) / length;
    [scale, f32::mul_add(scale, -w3, z3)]
}
