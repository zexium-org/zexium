//! 専用の描き先を持つオブジェクトを、深度と共に画面へ合成する。

use super::draw::variant;
use super::warp::homography;
use super::{
    Buffer, BufferUse, Color, NGPU_CLIP_COMPOSITE_BINDINGS, NGPU_COMPOSITE_BINDINGS, PushWords,
    RenderEngine, ResourceAccess, ResourceUse, Target, Texture, TextureUse, create_render_target,
    create_scattered_buffer, create_texture, encoder,
};
use ngpu::api::device::Device;
use ngpu::api::encoder::DrawRange;
use ngpu::api::resource::FrameBindlessId;
use zexium_ecs::systems::ClipTargetInfo;
use zexium_foundation::components::BlendMode;

/// オブジェクト 1 つ分の描き先。
pub(super) struct ObjectTarget<'d> {
    pub(super) target: Target<'d>,
    pub(super) texture: Texture<'d>,
    /// 画素ごとの深度。行は `RenderTarget::depth_row_bytes` バイト。
    pub(super) depth: Buffer<'d>,
}

impl<'d> ObjectTarget<'d> {
    pub(super) fn new(device: &Device<'d>, width: u32, height: u32) -> Result<Self, String> {
        let target = create_render_target(device, width, height)?;
        let depth = create_scattered_buffer(
            device,
            "Effect Object Depth",
            u64::from(target.depth_row_bytes()).saturating_mul(u64::from(height.max(1))),
            4,
        )?;
        Ok(Self {
            texture: create_texture(device, "Effect Object Texture", width, height)?,
            target,
            depth,
        })
    }
}

/// 合成する画像の深度。
#[derive(Clone, Copy)]
pub(super) struct Depth<'d, 'a> {
    pixels: &'a Buffer<'d>,
    /// `pixels` の 1 行の要素数。0 は画素ごとの深度がないことを表す。
    stride: u32,
    /// NDC の深度を `x * plane[0] + y * plane[1] + plane[2]` で表す面。
    plane: [f32; 3],
}

impl<'d, 'a> Depth<'d, 'a> {
    /// `mvp` で置いた面の深度。`per_pixel` は `target.depth` が描いた深度を持つこと。
    pub(super) fn new(target: &'a ObjectTarget<'d>, mvp: &[f32; 16], per_pixel: bool) -> Self {
        Self {
            pixels: &target.depth,
            stride: if per_pixel {
                target.target.depth_row_bytes() / 4
            } else {
                0
            },
            plane: depth_plane(mvp),
        }
    }

    fn words(&self) -> [u32; 4] {
        let [a, b, c] = self.plane.map(f32::to_bits);
        [self.stride, a, b, c]
    }
}

/// z = 0 の面の NDC 深度は、画面の NDC の 1 次式になる。面が潰れる配置は何も見えない。
fn depth_plane(mvp: &[f32; 16]) -> [f32; 3] {
    let mut z_as_x = [0.0; 16];
    let [.., m2, _, _, _, m6, _, _, _, _, _, _, _, m14, _] = *mvp;
    [z_as_x[0], z_as_x[4], z_as_x[12]] = [m2, m6, m14];
    homography(&z_as_x, mvp).map_or([0.0, 0.0, 1.0], |[plane, ..]| plane)
}

impl<'d> RenderEngine<'d> {
    pub(super) fn composite_effect_object(
        &self,
        pool_tex: &Texture<'d>,
        depth: Depth<'d, '_>,
        clear_color: Option<Color>,
        blend_mode: BlendMode,
    ) {
        let Some(pipeline) = variant(&self.composite_pipeline, blend_mode) else {
            return;
        };
        let mut encoder = encoder(&self.device, "Composite Encoder");
        {
            let mut pass = self
                .begin_main_pass(&mut encoder, "Composite Pass", clear_color)
                .set_pipeline(pipeline);
            if let (Some(src), Some(sampler), Some(pixels)) = (
                pool_tex.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id().map(FrameBindlessId::erase_kind),
                depth.pixels.bindless_id(ResourceAccess::Read),
            ) {
                pass.declare_uses(&[
                    ResourceUse::texture(pool_tex, TextureUse::FRAGMENT_SAMPLED_READ),
                    ResourceUse::buffer(depth.pixels, BufferUse::FRAGMENT_STORAGE_READ),
                ]);
                debug_assert_eq!(NGPU_COMPOSITE_BINDINGS.len(), 3);
                pass.set_bindings(&[src, sampler, pixels], PushWords::new(depth.words()));
                pass.draw(DrawRange::count(3), DrawRange::ONE);
            }
        }
        self.submit(encoder);
    }

    pub(super) fn composite_clipped_object(
        &self,
        content_pool_tex: &Texture<'d>,
        mold_pool_tex: &Texture<'d>,
        clip: &ClipTargetInfo,
        depth: Depth<'d, '_>,
        clear_color: Option<Color>,
        blend_mode: BlendMode,
    ) {
        let Some(pipeline) = variant(&self.clip_composite_pipeline, blend_mode) else {
            return;
        };
        let mut encoder = encoder(&self.device, "Clip Composite Encoder");
        {
            let mut pass = self
                .begin_main_pass(&mut encoder, "Clip Composite Pass", clear_color)
                .set_pipeline(pipeline);
            if let (Some(content), Some(mold), Some(sampler), Some(pixels)) = (
                content_pool_tex.bindless_id(ResourceAccess::Read, 0),
                mold_pool_tex.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id().map(FrameBindlessId::erase_kind),
                depth.pixels.bindless_id(ResourceAccess::Read),
            ) {
                pass.declare_uses(&[
                    ResourceUse::texture(content_pool_tex, TextureUse::FRAGMENT_SAMPLED_READ),
                    ResourceUse::texture(mold_pool_tex, TextureUse::FRAGMENT_SAMPLED_READ),
                    ResourceUse::buffer(depth.pixels, BufferUse::FRAGMENT_STORAGE_READ),
                ]);
                debug_assert_eq!(NGPU_CLIP_COMPOSITE_BINDINGS.len(), 4);
                let [stride, a, b, c] = depth.words();
                let words = [
                    u32::from(clip.mode as u8),
                    clip.chroma_hue.to_bits(),
                    clip.chroma_tolerance.to_bits(),
                    u32::from(clip.blend_edge),
                    stride,
                    a,
                    b,
                    c,
                ];
                pass.set_bindings(&[content, mold, sampler, pixels], PushWords::new(words));
                pass.draw(DrawRange::count(3), DrawRange::ONE);
            }
        }
        self.submit(encoder);
    }
}
