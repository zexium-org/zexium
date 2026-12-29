use std::ptr;
use std::sync::Arc;

use ffmpeg_sys_next as sys;

use neo_media_cache::NeoMediaCache;
use neo_media_core::PixelFormat;
use ngpu::api::video::{PlanarVideoFrame, VideoFormat};
use ngpu::api::{Device, Queue, TextureDataLayout};
use zexium_media_api::MediaFrame;

use crate::frame::{ChannelOrder, DecodedFrame, GpuFrame, PlaneBuffer, RamFrame, VideoFrame};

use super::hw_export::export_hw_surface;
use super::open::OpenContext;
use super::pixfmt::{
    av_color_meta_to_uniform, av_pix_fmt_bgr0, av_pix_fmt_nv12, av_pix_fmt_p010le,
    av_pix_fmt_p012le, av_pix_fmt_p016le, av_pix_fmt_rgb0, av_pix_fmt_rgba, av_pix_fmt_yuv420p,
    av_pix_fmt_yuvj420p,
};

pub(crate) fn copy_plane(data_ptr: *const u8, stride: i32, height: u32) -> PlaneBuffer {
    let stride = stride.max(0) as u32;
    let byte_len = (stride as usize) * (height as usize);
    let bytes: Arc<[u8]> = unsafe { Arc::from(std::slice::from_raw_parts(data_ptr, byte_len)) };
    PlaneBuffer { bytes, stride }
}

pub(crate) fn copy_plane_half_height(
    data_ptr: *const u8,
    stride: i32,
    luma_height: u32,
) -> PlaneBuffer {
    copy_plane(data_ptr, stride, luma_height.div_ceil(2))
}

pub(crate) fn convert_frame(
    ctx: &mut OpenContext,
    av_frame: *mut sys::AVFrame,
) -> Option<DecodedFrame> {
    unsafe {
        let hw_pix_fmt = ctx.hw_pix_fmt_box.as_ref().map(|b| b.pix_fmt);
        let is_hw_frame = hw_pix_fmt.is_some_and(|fmt| (*av_frame).format == fmt);

        // HW面は外部ハンドルexport→ephekta importのゼロコピー経路。
        // 非対応backend・export失敗時のみCPU転送へフォールバックする。
        if is_hw_frame && let Some(surface) = export_hw_surface(av_frame) {
            return Some(DecodedFrame::Hw(surface));
        }

        let mut owned_sw_frame: *mut sys::AVFrame = ptr::null_mut();
        let src_frame: *mut sys::AVFrame = if is_hw_frame {
            let sw = sys::av_frame_alloc();
            if sw.is_null() || sys::av_hwframe_transfer_data(sw, av_frame, 0) < 0 {
                if !sw.is_null() {
                    sys::av_frame_free(&mut { sw });
                }
                eprintln!("[zexium-video-decoder] av_hwframe_transfer_data失敗、フレームを破棄");
                return None;
            }
            owned_sw_frame = sw;
            sw
        } else {
            av_frame
        };

        let width = (*src_frame).width.max(0) as u32;
        let height = (*src_frame).height.max(0) as u32;
        if width == 0 || height == 0 {
            if !owned_sw_frame.is_null() {
                sys::av_frame_free(&mut owned_sw_frame);
            }
            return None;
        }
        let mut src_format = (*src_frame).format;
        if src_format == av_pix_fmt_yuvj420p() {
            src_format = av_pix_fmt_yuv420p();
        }

        let (color_matrix, color_range) =
            av_color_meta_to_uniform((*src_frame).colorspace, (*src_frame).color_range);

        let result = if src_format == av_pix_fmt_nv12() {
            let y = copy_plane((*src_frame).data[0], (*src_frame).linesize[0], height);
            let uv = copy_plane_half_height((*src_frame).data[1], (*src_frame).linesize[1], height);
            RamFrame::P0xx {
                y,
                uv,
                width,
                height,
                bit_depth: 8,
                color_matrix,
                color_range,
            }
        } else if src_format == av_pix_fmt_p010le()
            || src_format == av_pix_fmt_p012le()
            || src_format == av_pix_fmt_p016le()
        {
            let bit_depth: u32 = if src_format == av_pix_fmt_p010le() {
                10
            } else if src_format == av_pix_fmt_p012le() {
                12
            } else {
                16
            };
            let y = copy_plane((*src_frame).data[0], (*src_frame).linesize[0], height);
            let uv = copy_plane_half_height((*src_frame).data[1], (*src_frame).linesize[1], height);
            RamFrame::P0xx {
                y,
                uv,
                width,
                height,
                bit_depth,
                color_matrix,
                color_range,
            }
        } else if src_format == av_pix_fmt_yuv420p() {
            let chroma_height = height.div_ceil(2);
            let y = copy_plane((*src_frame).data[0], (*src_frame).linesize[0], height);
            let u = copy_plane(
                (*src_frame).data[1],
                (*src_frame).linesize[1],
                chroma_height,
            );
            let v = copy_plane(
                (*src_frame).data[2],
                (*src_frame).linesize[2],
                chroma_height,
            );
            RamFrame::Yuv420p {
                y,
                u,
                v,
                width,
                height,
                color_matrix,
                color_range,
            }
        } else if src_format == av_pix_fmt_rgba() || src_format == av_pix_fmt_rgb0() {
            let plane = copy_plane((*src_frame).data[0], (*src_frame).linesize[0], height);
            RamFrame::Rgba8 {
                plane,
                width,
                height,
                channel_order: ChannelOrder::Rgba,
            }
        } else if src_format == av_pix_fmt_bgr0() {
            let plane = copy_plane((*src_frame).data[0], (*src_frame).linesize[0], height);
            RamFrame::Rgba8 {
                plane,
                width,
                height,
                channel_order: ChannelOrder::Bgra,
            }
        } else {
            eprintln!(
                "[zexium-video-decoder][診断] 未対応pixel_format={src_format} CPUフォールバック廃止のため破棄"
            );
            if !owned_sw_frame.is_null() {
                sys::av_frame_free(&mut owned_sw_frame);
            }
            return None;
        };

        if !owned_sw_frame.is_null() {
            sys::av_frame_free(&mut owned_sw_frame);
        }

        Some(DecodedFrame::Ram(result))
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
                neo_media_cache::KIND_PLAYBACK,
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
