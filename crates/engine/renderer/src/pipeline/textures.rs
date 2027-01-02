//! ngpuテクスチャ生成（段5 sliceB）。
//!
//! wgpu版は削除した。描画先は `RenderTarget`（色＋深度）、
//! サンプル／コピー対象は `Texture` として保持する。

use super::{Target, Texture, by_kind_id};
use ngpu::api::device::{Device, Queue, SlotPolicy};
use ngpu::api::pipeline::{RenderTargetDesc, SampleCount};
use ngpu::api::resource::{
    DepthFormat, DirectInterpolatedKind, Extent2D, InterpolatedKind, MipLevels, RenderFormat,
    SampledFormat, StorageFormat, TextureDataLayout, TextureDesc, TextureFlags,
};

fn extent(width: u32, height: u32) -> Extent2D {
    let side =
        |value: u32| std::num::NonZeroU32::new(value.max(1)).unwrap_or(std::num::NonZeroU32::MIN);
    Extent2D::new(side(width), side(height))
}

pub(super) fn create_render_target<'d>(
    device: &Device<'d>,
    width: u32,
    height: u32,
) -> Result<Target<'d>, String> {
    device
        .create_render_target(
            SlotPolicy::Wait,
            &RenderTargetDesc {
                label: Some("Render Target"),
                extent: extent(width, height),
                color_formats: [RenderFormat::Rgba16Float],
                depth: Some(DepthFormat::Depth32Float),
                sample_count: SampleCount::X1,
            },
        )
        .map_err(|error| format!("{}: {error}", t!("レンダーターゲット生成失敗")))
}

pub(super) fn create_texture<'d>(
    device: &Device<'d>,
    label: &'static str,
    width: u32,
    height: u32,
) -> Result<Texture<'d>, String> {
    device
        .create_texture(
            SlotPolicy::Wait,
            &TextureDesc {
                label: Some(label),
                extent: extent(width, height),
                kind: DirectInterpolatedKind {
                    format: StorageFormat::Rgba16Float,
                },
                flags: TextureFlags::RENDER_TARGET
                    | TextureFlags::COPY_SRC
                    | TextureFlags::COPY_DST,
                mip_levels: MipLevels::ONE,
            },
        )
        .map(ngpu::api::resource::Texture::erase_kind)
        .map_err(|error| format!("{}: {error}", t!("テクスチャ生成失敗")))
}

pub(super) fn create_effect_texture<'d>(
    device: &Device<'d>,
    width: u32,
    height: u32,
) -> Result<Texture<'d>, String> {
    create_texture(device, "Effect Ping-Pong Target", width, height)
}

pub(super) fn create_dummy_map_texture<'d>(
    device: &Device<'d>,
    queue: &Queue<'d>,
) -> Result<Texture<'d>, String> {
    let texture = device
        .create_texture(
            SlotPolicy::Wait,
            &TextureDesc {
                label: Some("Displacement Map Dummy Texture"),
                extent: extent(1, 1),
                kind: InterpolatedKind {
                    format: SampledFormat::Rgba16Float,
                },
                flags: TextureFlags::COPY_DST,
                mip_levels: MipLevels::ONE,
            },
        )
        .map(ngpu::api::resource::Texture::erase_kind)
        .map_err(|error| format!("{}: {error}", t!("ダミーマップテクスチャ生成失敗")))?;
    let _ = queue.write_texture_sync(
        &texture,
        &[0u8; 8],
        &TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
    );
    Ok(texture)
}

pub(super) fn stable_id_of(kind_id: u32) -> Option<&'static str> {
    by_kind_id(kind_id).and_then(|p| {
        let meta = unsafe { &*((p.vtable.meta)()) };
        unsafe { meta.stable_id.try_as_str() }
    })
}
