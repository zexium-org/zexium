//! media境界ブリッジ（段5 sliceB、段6で削除予定）。
//!
//! mediaキャッシュは現時点でwgpuテクスチャを返す（段6でngpu import化）。
//! ここでCPU読み戻し→ngpuテクスチャへアップロードし、
//! mod/draw/frame側はngpu型だけを見る。wgpuデバイスはブリッジが
//! 遅延生成して所有する。

use super::*;
use ngpu::api::{Texture, TextureDesc, TextureFlags, TextureFormat, TextureKind};
use std::sync::OnceLock;

pub(super) enum MediaTexture {
    Rgba(Texture),
    Planar { y: Texture, uv: Texture },
}

fn wgpu_device() -> Option<&'static (wgpu::Device, wgpu::Queue)> {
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

fn read_wgpu_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    aspect: wgpu::TextureAspect,
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
) -> Option<Vec<u8>> {
    let unpadded = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Media Bridge Readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Media Bridge Encoder"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect,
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
    let mut out = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        out.extend_from_slice(&mapped[start..start + unpadded as usize]);
    }
    drop(mapped);
    buffer.unmap();
    Some(out)
}

fn upload_ngpu(
    device: &ngpu::api::Device,
    queue: &ngpu::api::Queue,
    format: TextureFormat,
    width: u32,
    height: u32,
    bytes: &[u8],
) -> Option<Texture> {
    let texture = device
        .create_texture(&TextureDesc {
            label: Some("Media Bridge Texture"),
            width: width.max(1),
            height: height.max(1),
            format,
            kind: TextureKind::Interpolated,
            flags: TextureFlags::COPY_DST,
            mip_levels: 1,
        })
        .ok()?;
    queue
        .write_texture(
            &texture,
            bytes,
            &ngpu::api::TextureDataLayout {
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

/// mediaキャッシュからフレームを取得し、ngpuテクスチャへ変換する。
pub(super) fn fetch_media_texture(
    engine: &RenderEngine,
    path: &std::path::Path,
    clip_instance: u64,
    source_frame: i64,
) -> Result<MediaTexture, String> {
    let (wgpu_device, wgpu_queue) =
        wgpu_device().ok_or_else(|| t!("wgpuデバイス取得失敗（mediaブリッジ）"))?;
    let cache = zexium_media_runtime::cache::global();
    let texture = cache.frame_at(path, clip_instance, source_frame, wgpu_device, wgpu_queue)?;
    let (width, height) = (texture.width(), texture.height());
    if texture.format() == wgpu::TextureFormat::NV12 {
        let y_bytes = read_wgpu_texture(
            wgpu_device,
            wgpu_queue,
            &texture,
            wgpu::TextureAspect::Plane0,
            width,
            height,
            1,
        )
        .ok_or_else(|| t!("NV12 Y平面読み戻し失敗"))?;
        let (uv_w, uv_h) = (width.div_ceil(2), height.div_ceil(2));
        let uv_bytes = read_wgpu_texture(
            wgpu_device,
            wgpu_queue,
            &texture,
            wgpu::TextureAspect::Plane1,
            uv_w,
            uv_h,
            2,
        )
        .ok_or_else(|| t!("NV12 UV平面読み戻し失敗"))?;
        let y = upload_ngpu(
            &engine.device,
            &engine.queue,
            TextureFormat::R8Unorm,
            width,
            height,
            &y_bytes,
        )
        .ok_or_else(|| t!("NV12 Y平面アップロード失敗"))?;
        let uv = upload_ngpu(
            &engine.device,
            &engine.queue,
            TextureFormat::Rg8Unorm,
            uv_w,
            uv_h,
            &uv_bytes,
        )
        .ok_or_else(|| t!("NV12 UV平面アップロード失敗"))?;
        return Ok(MediaTexture::Planar { y, uv });
    }
    let (format, bpp) = match texture.format() {
        wgpu::TextureFormat::Rgba8Unorm => (TextureFormat::Rgba8Unorm, 4),
        wgpu::TextureFormat::Bgra8Unorm => (TextureFormat::Bgra8Unorm, 4),
        wgpu::TextureFormat::Rgba16Float => (TextureFormat::Rgba16Float, 8),
        wgpu::TextureFormat::R8Unorm => (TextureFormat::R8Unorm, 1),
        wgpu::TextureFormat::Rg8Unorm => (TextureFormat::Rg8Unorm, 2),
        other => return Err(format!("未対応mediaフォーマット: {other:?}")),
    };
    let bytes = read_wgpu_texture(
        wgpu_device,
        wgpu_queue,
        &texture,
        wgpu::TextureAspect::All,
        width,
        height,
        bpp,
    )
    .ok_or_else(|| t!("mediaフレーム読み戻し失敗"))?;
    upload_ngpu(&engine.device, &engine.queue, format, width, height, &bytes)
        .map(MediaTexture::Rgba)
        .ok_or_else(|| t!("mediaフレームアップロード失敗"))
}
