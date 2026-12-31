//! ngpuテクスチャ生成（段5 sliceB）。
//!
//! wgpu版は削除した。描画先は `RenderTarget`（色＋深度）、
//! サンプル／コピー対象は `Texture` として保持する。

use super::by_kind_id;
use ngpu::api::{
    DepthFormat, RenderTarget, RenderTargetDesc, SampleCount, Texture, TextureDesc, TextureFlags,
    TextureFormat, TextureKind,
};

pub(super) fn create_render_target(
    device: &ngpu::api::Device,
    width: u32,
    height: u32,
) -> Result<RenderTarget, String> {
    device
        .create_render_target(&RenderTargetDesc {
            width: width.max(1),
            height: height.max(1),
            color_formats: vec![TextureFormat::Rgba16Float],
            depth: Some(DepthFormat::Depth32Float),
            sample_count: SampleCount::X1,
        })
        .map_err(|error| format!("{}: {error}", t!("レンダーターゲット生成失敗")))
}

pub(super) fn create_texture(
    device: &ngpu::api::Device,
    label: &'static str,
    width: u32,
    height: u32,
) -> Result<Texture, String> {
    device
        .create_texture(&TextureDesc {
            label: Some(label),
            width: width.max(1),
            height: height.max(1),
            format: TextureFormat::Rgba16Float,
            kind: TextureKind::DirectInterpolated,
            flags: TextureFlags::RENDER_TARGET | TextureFlags::COPY_SRC | TextureFlags::COPY_DST,
            mip_levels: 1,
        })
        .map_err(|error| format!("{}: {error}", t!("テクスチャ生成失敗")))
}

pub(super) fn create_effect_texture(
    device: &ngpu::api::Device,
    width: u32,
    height: u32,
) -> Result<Texture, String> {
    create_texture(device, "Effect Ping-Pong Target", width, height)
}

pub(super) fn create_dummy_map_texture(
    device: &ngpu::api::Device,
    queue: &ngpu::api::Queue,
) -> Result<Texture, String> {
    let texture = device
        .create_texture(&TextureDesc {
            label: Some("Displacement Map Dummy Texture"),
            width: 1,
            height: 1,
            format: TextureFormat::Rgba16Float,
            kind: TextureKind::Interpolated,
            flags: TextureFlags::COPY_DST,
            mip_levels: 1,
        })
        .map_err(|error| format!("{}: {error}", t!("ダミーマップテクスチャ生成失敗")))?;
    let _ = queue.write_texture(
        &texture,
        &[0u8; 8],
        &ngpu::api::TextureDataLayout {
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
