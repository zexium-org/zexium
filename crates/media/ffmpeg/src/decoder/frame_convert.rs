//! デコードフレームの変換。FFmpeg 直叩き（HW転送・平面抽出）は
//! C++23 側 `cpp/ffmpeg_core.cc` が担い、ここでは抽出結果から
//! `RamFrame` を組み立て、GPUフレーム化する。

use std::sync::Arc;

use ngpu::api::video::{PlanarVideoFrame, VideoFormat};
use ngpu::api::{Device, Queue, TextureDataLayout};
use zexium_media_api::MediaFrame;
use zexium_media_cache::NeoMediaCache;
use zexium_media_core::PixelFormat;

use crate::bridge::ffi::{self, FrameCore, FrameExtract};
use crate::frame::{ChannelOrder, DecodedFrame, GpuFrame, PlaneBuffer, RamFrame, VideoFrame};

use super::hw_export::export_hw_surface;
use super::pixfmt::av_color_meta_to_uniform;

fn plane(extract: &FrameExtract, index: usize) -> PlaneBuffer {
    let offset = extract.plane_offsets[index];
    let length = extract.plane_lengths[index];
    PlaneBuffer {
        bytes: Arc::from(&extract.bytes[offset..offset + length]),
        stride: extract.plane_strides[index],
    }
}

pub(crate) fn convert_frame(hw_pix_fmt: Option<i32>, frame: &FrameCore) -> Option<DecodedFrame> {
    let is_hw_frame = hw_pix_fmt.is_some_and(|fmt| ffi::frame_format(frame) == fmt);

    // HW面は外部ハンドルexport→ephekta importのゼロコピー経路。
    // 非対応backend・export失敗時のみCPU転送へフォールバックする。
    if is_hw_frame && let Some(surface) = export_hw_surface(frame) {
        return Some(DecodedFrame::Hw(surface));
    }

    let extract = ffi::extract_frame(frame, is_hw_frame);
    // kind: 0=なし 1=P0xx 2=Yuv420p 3=Rgba 4=Bgra
    //       -1=HW転送失敗 -2=未対応pixel_format。
    match extract.kind {
        -1 => {
            eprintln!("[zexium-video-decoder] av_hwframe_transfer_data失敗、フレームを破棄");
            None
        }
        0 => None,
        _ => {
            let (color_matrix, color_range) =
                av_color_meta_to_uniform(extract.colorspace, extract.color_range);
            let (width, height) = (extract.width, extract.height);
            let ram = match extract.kind {
                1 => RamFrame::P0xx {
                    y: plane(&extract, 0),
                    uv: plane(&extract, 1),
                    width,
                    height,
                    bit_depth: extract.bit_depth,
                    color_matrix,
                    color_range,
                },
                2 => RamFrame::Yuv420p {
                    y: plane(&extract, 0),
                    u: plane(&extract, 1),
                    v: plane(&extract, 2),
                    width,
                    height,
                    color_matrix,
                    color_range,
                },
                3 | 4 => RamFrame::Rgba8 {
                    plane: plane(&extract, 0),
                    width,
                    height,
                    channel_order: if extract.kind == 3 {
                        ChannelOrder::Rgba
                    } else {
                        ChannelOrder::Bgra
                    },
                },
                _ => {
                    eprintln!(
                        "[zexium-video-decoder][診断] 未対応pixel_format={} CPUフォールバック廃止のため破棄",
                        extract.format
                    );
                    return None;
                }
            };
            Some(DecodedFrame::Ram(ram))
        }
    }
}

/// stride付き平面をtight-packedへ詰め直す（行末切り捨て／不足分ゼロ埋め）。
fn pack_plane(plane: &PlaneBuffer, row_bytes: u32, rows: u32) -> Vec<u8> {
    let row = row_bytes as usize;
    let stride = plane.stride.max(1) as usize;
    let mut out = vec![0u8; row * rows as usize];
    for r in 0..rows as usize {
        let start = (r * stride).min(plane.bytes.len());
        let src = &plane.bytes[start..];
        let n = row.min(src.len());
        out[r * row..r * row + n].copy_from_slice(&src[..n]);
    }
    out
}

fn gpu_frame(
    frame: MediaFrame,
    width: u32,
    height: u32,
    ram: &RamFrame,
    cache: Option<Arc<NeoMediaCache>>,
    format: PixelFormat,
    pooled_id: Option<u64>,
) -> VideoFrame {
    VideoFrame(Arc::new(GpuFrame::new(
        frame,
        width,
        height,
        ram.color_meta(),
        cache,
        format,
        pooled_id,
    )))
}

/// デコード結果をGPUフレーム化する。
/// HW面→ephekta合成、8bit平面→ngpu平面対（renderer直接サンプル）、
/// 10bit超→P010平面をephekta合成、RGBA→プールテクスチャ。
pub(crate) fn compose_output_frame(
    decoded: &DecodedFrame,
    device: &Device,
    queue: &Queue,
    cache: &Arc<NeoMediaCache>,
    chain: Option<&zexium_ephekta::EphektaChain>,
) -> Option<VideoFrame> {
    match decoded {
        DecodedFrame::Hw(surface) => {
            let Some(chain) = chain else {
                eprintln!("[zexium-video-decoder][診断] HW面合成失敗: ephekta未初期化");
                return None;
            };
            let meta = zexium_ephekta::video_color_meta(
                surface.color_meta.color_matrix,
                surface.color_meta.color_range,
            );
            match chain.composite_imported(
                surface.format,
                [surface.width, surface.height],
                meta,
                &surface.handle,
            ) {
                Ok(texture) => Some(VideoFrame(Arc::new(GpuFrame::new(
                    MediaFrame::Rgba(texture),
                    surface.width,
                    surface.height,
                    surface.color_meta,
                    None,
                    PixelFormat::Rgba16Float,
                    None,
                )))),
                Err(err) => {
                    eprintln!("[zexium-video-decoder][診断] HW面ephekta合成失敗 err={err}");
                    None
                }
            }
        }
        DecodedFrame::Ram(ram) => compose_ram_frame(ram, device, queue, cache, chain),
    }
}

fn compose_ram_frame(
    ram: &RamFrame,
    device: &Device,
    queue: &Queue,
    cache: &Arc<NeoMediaCache>,
    chain: Option<&zexium_ephekta::EphektaChain>,
) -> Option<VideoFrame> {
    match ram {
        RamFrame::P0xx {
            y,
            uv,
            width,
            height,
            bit_depth,
            color_matrix,
            color_range,
        } => {
            // PlanarVideoFrameは偶数寸法必須。奇数は右・下1px切り捨て。
            let (w, h) = (width & !1, height & !1);
            if w == 0 || h == 0 {
                return None;
            }
            if *bit_depth == 8 {
                let frame = PlanarVideoFrame::new(device, VideoFormat::Nv12, w, h).ok()?;
                let y_bytes = pack_plane(y, w, h);
                let uv_bytes = pack_plane(uv, w, h / 2);
                frame.upload(queue, &[&y_bytes, &uv_bytes]).ok()?;
                let planes = frame.planes();
                Some(gpu_frame(
                    MediaFrame::Planar {
                        y: planes[0].clone(),
                        uv: planes[1].clone(),
                    },
                    *width,
                    *height,
                    ram,
                    None,
                    PixelFormat::Nv12,
                    None,
                ))
            } else {
                // P010/P012/P016はいずれもMSB詰め16bitのため、
                // P010としてephekta合成できる（12/16bitは下位bit切り捨て）。
                let Some(chain) = chain else {
                    eprintln!("[zexium-video-decoder][診断] P0xx合成失敗: ephekta未初期化");
                    return None;
                };
                let frame = PlanarVideoFrame::new(device, VideoFormat::P010, w, h).ok()?;
                let y_bytes = pack_plane(y, w * 2, h);
                let uv_bytes = pack_plane(uv, w * 2, h / 2);
                frame.upload(queue, &[&y_bytes, &uv_bytes]).ok()?;
                let meta = zexium_ephekta::video_color_meta(*color_matrix, *color_range);
                match chain.composite_planar(&frame, meta) {
                    Ok(texture) => Some(gpu_frame(
                        MediaFrame::Rgba(texture),
                        *width,
                        *height,
                        ram,
                        None,
                        PixelFormat::Rgba16Float,
                        None,
                    )),
                    Err(err) => {
                        eprintln!("[zexium-video-decoder][診断] P0xx ephekta合成失敗 err={err}");
                        None
                    }
                }
            }
        }
        RamFrame::Yuv420p {
            y,
            u,
            v,
            width,
            height,
            ..
        } => {
            let (w, h) = (width & !1, height & !1);
            if w == 0 || h == 0 {
                return None;
            }
            let frame = PlanarVideoFrame::new(device, VideoFormat::Nv12, w, h).ok()?;
            let y_bytes = pack_plane(y, w, h);
            let u_bytes = pack_plane(u, w / 2, h / 2);
            let v_bytes = pack_plane(v, w / 2, h / 2);
            let mut uv_bytes = vec![0u8; (w * (h / 2)) as usize];
            for i in 0..(w / 2 * (h / 2)) as usize {
                uv_bytes[i * 2] = u_bytes[i];
                uv_bytes[i * 2 + 1] = v_bytes[i];
            }
            frame.upload(queue, &[&y_bytes, &uv_bytes]).ok()?;
            let planes = frame.planes();
            Some(gpu_frame(
                MediaFrame::Planar {
                    y: planes[0].clone(),
                    uv: planes[1].clone(),
                },
                *width,
                *height,
                ram,
                None,
                PixelFormat::Nv12,
                None,
            ))
        }
        RamFrame::Rgba8 {
            plane,
            width,
            height,
            channel_order,
        } => {
            let pooled = match cache.acquire_for_write_as(
                zexium_media_cache::KIND_PLAYBACK,
                PixelFormat::Rgba8,
                *width,
                *height,
            ) {
                Ok(pooled) => pooled,
                Err(err) => {
                    eprintln!("[zexium-video-decoder][診断] VRAM acquire失敗 err={err:?}");
                    return None;
                }
            };
            let mut bytes = pack_plane(plane, width * 4, *height);
            if *channel_order == ChannelOrder::Bgra {
                for px in bytes.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
            }
            if let Err(err) = queue.write_texture(
                &pooled.texture,
                &bytes,
                &TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width: *width,
                    height: *height,
                },
            ) {
                eprintln!("[zexium-video-decoder][診断] Rgba8アップロード失敗 err={err}");
                cache.release_free_as(PixelFormat::Rgba8, *width, *height, pooled.id);
                return None;
            }
            cache.mark_ready(PixelFormat::Rgba8, *width, *height, pooled.id, None);
            Some(gpu_frame(
                MediaFrame::Rgba(pooled.texture),
                *width,
                *height,
                ram,
                Some(cache.clone()),
                PixelFormat::Rgba8,
                Some(pooled.id),
            ))
        }
    }
}
