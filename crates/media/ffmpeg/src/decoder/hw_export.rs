//! HWデコード面の外部ハンドルexport（段6）。
//!
//! FFmpeg 直叩きは C++23 側 `cpp/ffmpeg_core.cc` が担う。対応:
//! Linux VAAPI/DRM（`av_hwframe_map`→DRM PRIME dma-buf）、
//! Windows D3D11VA（`IDXGIResource::GetSharedHandle`、slice 0のみ）、
//! macOS VideoToolbox（CVPixelBuffer→IOSurface）。
//! 非対応backend（CUDA/QSV/D3D12VA等）・export失敗時は `None` を返し、
//! 呼び出し側が `av_hwframe_transfer_data` のCPU転送へフォールバックする。
//! 実機でのゼロコピー成功は未検証（ephekta import自体が実機未検証）。

use crate::bridge::ffi::{self, FrameCore};
use crate::frame::HwSurface;

use super::pixfmt::{av_color_meta_to_uniform, av_pix_fmt_nv12, av_pix_fmt_p010le};

fn video_format_of_sw(sw_format: i32) -> Option<zexium_ephekta::VideoFormat> {
    if sw_format == av_pix_fmt_nv12() {
        Some(zexium_ephekta::VideoFormat::Nv12)
    } else if sw_format == av_pix_fmt_p010le() {
        Some(zexium_ephekta::VideoFormat::P010)
    } else {
        None
    }
}

/// HWフレームを外部ハンドルへexportする。非対応・失敗は `None`。
pub(crate) fn export_hw_surface(frame: &FrameCore) -> Option<HwSurface> {
    let export = ffi::export_hw_surface(frame);
    // kind: 0=なし 1=dma-buf 2=Win32 shared 3=IOSurface。
    let kind = ffi::hw_export_kind(&export);
    if kind == 0 {
        return None;
    }
    let format = video_format_of_sw(ffi::hw_export_sw_format(&export))?;
    let width = ffi::hw_export_width(&export);
    let height = ffi::hw_export_height(&export);
    let (color_matrix, color_range) = av_color_meta_to_uniform(
        ffi::hw_export_colorspace(&export),
        ffi::hw_export_color_range(&export),
    );
    let color_meta = zexium_media_api::ColorMeta {
        color_matrix,
        color_range,
    };

    // fd を引き取るのは Linux だけなので、可変化はその分岐で行う。
    let (handle, export) = match kind {
        1 => {
            #[cfg(target_os = "linux")]
            {
                use std::os::fd::{FromRawFd, OwnedFd};

                use ngpu::api::{DmaBufPlane, ExternalHandle};

                let mut export = export;

                let planes: Vec<DmaBufPlane> = ffi::hw_export_planes(&export)
                    .into_iter()
                    .map(|p| DmaBufPlane {
                        fd_index: p.fd_index,
                        offset: p.offset,
                        row_pitch: p.row_pitch,
                    })
                    .collect();
                if planes.len() != format.plane_count() {
                    return None;
                }
                let fds: Vec<OwnedFd> = ffi::hw_export_take_fds(export.pin_mut())
                    .into_iter()
                    .map(|fd| unsafe { OwnedFd::from_raw_fd(fd) })
                    .collect();
                let modifier = ffi::hw_export_modifier(&export);
                (
                    ExternalHandle::DmaBuf {
                        fds,
                        modifier,
                        planes,
                    },
                    export,
                )
            }
            #[cfg(not(target_os = "linux"))]
            {
                return None;
            }
        }
        2 => {
            #[cfg(target_os = "windows")]
            {
                use ngpu::api::{ExternalHandle, NativeHandle};

                let native = NativeHandle::new(ffi::hw_export_native_handle(&export))?;
                (ExternalHandle::Win32Shared(native), export)
            }
            #[cfg(not(target_os = "windows"))]
            {
                return None;
            }
        }
        3 => {
            #[cfg(target_os = "macos")]
            {
                use ngpu::api::{ExternalHandle, NativeHandle};

                let native = NativeHandle::new(ffi::hw_export_native_handle(&export))?;
                (ExternalHandle::IoSurface(native), export)
            }
            #[cfg(not(target_os = "macos"))]
            {
                return None;
            }
        }
        _ => return None,
    };

    Some(HwSurface {
        handle,
        format,
        width,
        height,
        color_meta,
        keepalive: Box::new(export),
    })
}
