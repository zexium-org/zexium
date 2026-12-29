//! HWデコード面の外部ハンドルexport（段6）。
//!
//! 対応: Linux VAAPI/DRM（`av_hwframe_map`→DRM PRIME dma-buf）、
//! Windows D3D11VA（`IDXGIResource::GetSharedHandle`、slice 0のみ）、
//! macOS VideoToolbox（CVPixelBuffer→IOSurface）。
//! 非対応backend（CUDA/QSV/D3D12VA等）・export失敗時は `None` を返し、
//! 呼び出し側が `av_hwframe_transfer_data` のCPU転送へフォールバックする。
//! 実機でのゼロコピー成功は未検証（ephekta import自体が実機未検証）。

use std::ptr;

use ffmpeg_sys_next as sys;

use crate::frame::HwSurface;

use super::pixfmt::{av_color_meta_to_uniform, av_pix_fmt_nv12, av_pix_fmt_p010le};

/// AVFrame参照の所有。Dropで解放し、HW面をimport完了まで生かす。
struct OwnedAvFrame(*mut sys::AVFrame);

// SAFETY: AVFrame参照はスレッド間で移動のみし、同時アクセスしない。
unsafe impl Send for OwnedAvFrame {}

impl Drop for OwnedAvFrame {
    fn drop(&mut self) {
        unsafe {
            sys::av_frame_free(&mut self.0);
        }
    }
}

fn clone_frame(av_frame: *mut sys::AVFrame) -> Option<OwnedAvFrame> {
    let cloned = unsafe { sys::av_frame_clone(av_frame) };
    (!cloned.is_null()).then_some(OwnedAvFrame(cloned))
}

/// `AVHWFramesContext` 先頭レイアウト（libavutil/hwcontext.h）。
/// sw_format取得のみに使う。
#[repr(C)]
struct HwFramesContextPrefix {
    av_class: *const std::ffi::c_void,
    device_ref: *mut sys::AVBufferRef,
    device_ctx: *mut std::ffi::c_void,
    format: i32,
    sw_format: i32,
}

fn sw_format_of(av_frame: *mut sys::AVFrame) -> Option<i32> {
    unsafe {
        let ctx_ref = (*av_frame).hw_frames_ctx;
        if ctx_ref.is_null() || (*ctx_ref).data.is_null() {
            return None;
        }
        Some((*((*ctx_ref).data as *const HwFramesContextPrefix)).sw_format)
    }
}

fn video_format_of_sw(sw_format: i32) -> Option<zexium_ephekta::VideoFormat> {
    if sw_format == av_pix_fmt_nv12() {
        Some(zexium_ephekta::VideoFormat::Nv12)
    } else if sw_format == av_pix_fmt_p010le() {
        Some(zexium_ephekta::VideoFormat::P010)
    } else {
        None
    }
}

fn color_meta_of(av_frame: *mut sys::AVFrame) -> zexium_media_api::ColorMeta {
    let (color_matrix, color_range) =
        unsafe { av_color_meta_to_uniform((*av_frame).colorspace, (*av_frame).color_range) };
    zexium_media_api::ColorMeta {
        color_matrix,
        color_range,
    }
}

/// HWフレームを外部ハンドルへexportする。非対応・失敗は `None`。
pub(crate) fn export_hw_surface(av_frame: *mut sys::AVFrame) -> Option<HwSurface> {
    let width = unsafe { (*av_frame).width.max(0) as u32 };
    let height = unsafe { (*av_frame).height.max(0) as u32 };
    if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        export_drm_prime(av_frame, width, height)
    }
    #[cfg(target_os = "windows")]
    {
        export_d3d11(av_frame, width, height)
    }
    #[cfg(target_os = "macos")]
    {
        export_videotoolbox(av_frame, width, height)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (av_frame, width, height);
        None
    }
}

// ── Linux: VAAPI/DRM → DRM PRIME dma-buf ─────────────────────────

/// `AVDRMFrameDescriptor`（libavutil/hwcontext_drm.h、安定ABI）。
#[cfg(target_os = "linux")]
#[repr(C)]
struct DrmObjectDescriptor {
    fd: i32,
    size: usize,
    format_modifier: u64,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct DrmPlaneDescriptor {
    object_index: i32,
    offset: isize,
    pitch: isize,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct DrmLayerDescriptor {
    format: u32,
    nb_planes: i32,
    planes: [DrmPlaneDescriptor; 4],
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct DrmFrameDescriptor {
    nb_objects: i32,
    objects: [DrmObjectDescriptor; 4],
    nb_layers: i32,
    layers: [DrmLayerDescriptor; 4],
}

#[cfg(target_os = "linux")]
fn export_drm_prime(av_frame: *mut sys::AVFrame, width: u32, height: u32) -> Option<HwSurface> {
    use std::os::fd::{BorrowedFd, OwnedFd};

    use ngpu::api::{DmaBufPlane, ExternalHandle};

    const AV_HWFRAME_MAP_READ: i32 = 1;

    let format = video_format_of_sw(sw_format_of(av_frame)?)?;
    let mapped = unsafe {
        let dst = sys::av_frame_alloc();
        if dst.is_null() {
            return None;
        }
        (*dst).format = sys::AVPixelFormat::AV_PIX_FMT_DRM_PRIME as i32;
        if sys::av_hwframe_map(dst, av_frame, AV_HWFRAME_MAP_READ) < 0 {
            sys::av_frame_free(&mut { dst });
            return None;
        }
        OwnedAvFrame(dst)
    };
    let keepalive = clone_frame(av_frame)?;
    let desc = unsafe { &*((*mapped.0).data[0] as *const DrmFrameDescriptor) };
    if desc.nb_objects <= 0 || desc.nb_objects > 4 || desc.nb_layers <= 0 || desc.nb_layers > 4 {
        return None;
    }
    let modifier = desc.objects[0].format_modifier;
    let mut fds: Vec<OwnedFd> = Vec::new();
    for object in &desc.objects[..desc.nb_objects as usize] {
        if object.fd < 0 || object.format_modifier != modifier {
            return None;
        }
        // ngpuはimport時にdupするが、descriptor側fdの寿命はmapped
        // フレーム依存のため、こちらでもdupして所有する。
        let dup = unsafe { BorrowedFd::borrow_raw(object.fd) }
            .try_clone_to_owned()
            .ok()?;
        fds.push(dup);
    }
    let mut planes: Vec<DmaBufPlane> = Vec::new();
    for layer in &desc.layers[..desc.nb_layers as usize] {
        if layer.nb_planes <= 0 || layer.nb_planes > 4 {
            return None;
        }
        for plane in &layer.planes[..layer.nb_planes as usize] {
            if plane.object_index < 0
                || plane.object_index >= desc.nb_objects
                || plane.offset < 0
                || plane.pitch <= 0
            {
                return None;
            }
            planes.push(DmaBufPlane {
                fd_index: plane.object_index as usize,
                offset: plane.offset as u64,
                row_pitch: plane.pitch as u64,
            });
        }
    }
    if planes.len() != format.plane_count() {
        return None;
    }
    Some(HwSurface {
        handle: ExternalHandle::DmaBuf {
            fds,
            modifier,
            planes,
        },
        format,
        width,
        height,
        color_meta: color_meta_of(av_frame),
        keepalive: Box::new((keepalive, mapped)),
    })
}

// ── Windows: D3D11VA → DXGI shared handle ────────────────────────

#[cfg(target_os = "windows")]
fn export_d3d11(av_frame: *mut sys::AVFrame, width: u32, height: u32) -> Option<HwSurface> {
    use ngpu::api::{ExternalHandle, NativeHandle};

    // data[0]=ID3D11Texture2D*, data[1]=array slice index。
    // shared handleはテクスチャ全体を指すためslice 0のみ対応。
    let (texture, slice) = unsafe {
        (
            (*av_frame).data[0] as *mut std::ffi::c_void,
            (*av_frame).data[1] as usize,
        )
    };
    if texture.is_null() || slice != 0 {
        return None;
    }
    let format = video_format_of_sw(sw_format_of(av_frame)?)?;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }
    // IID_IDXGIResource
    const IID_IDXGI_RESOURCE: Guid = Guid {
        data1: 0x035f_3ab4,
        data2: 0x482e,
        data3: 0x4e50,
        data4: [0xb4, 0x1f, 0x8a, 0x7f, 0x8b, 0xd8, 0x96, 0x0b],
    };
    type QueryInterfaceFn = unsafe extern "system" fn(
        *mut std::ffi::c_void,
        *const Guid,
        *mut *mut std::ffi::c_void,
    ) -> i32;
    type ReleaseFn = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
    type GetSharedHandleFn =
        unsafe extern "system" fn(*mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> i32;

    unsafe {
        let vtable = *(texture as *const *const usize);
        let query_interface: QueryInterfaceFn = std::mem::transmute(*vtable);
        let mut resource: *mut std::ffi::c_void = ptr::null_mut();
        if query_interface(texture, &IID_IDXGI_RESOURCE, &mut resource) < 0 || resource.is_null() {
            return None;
        }
        let res_vtable = *(resource as *const *const usize);
        // IDXGIResource::GetSharedHandle はvtable index 8
        // (IUnknown 0-2, IDXGIObject 3-6, IDXGIDeviceSubObject 7)。
        let get_shared_handle: GetSharedHandleFn = std::mem::transmute(*res_vtable.add(8));
        let release: ReleaseFn = std::mem::transmute(*res_vtable.add(2));
        let mut handle: *mut std::ffi::c_void = ptr::null_mut();
        let hr = get_shared_handle(resource, &mut handle);
        release(resource);
        if hr < 0 || handle.is_null() {
            return None;
        }
        let native = NativeHandle::new(handle as usize)?;
        let keepalive = clone_frame(av_frame)?;
        Some(HwSurface {
            handle: ExternalHandle::Win32Shared(native),
            format,
            width,
            height,
            color_meta: color_meta_of(av_frame),
            keepalive: Box::new(keepalive),
        })
    }
}

// ── macOS: VideoToolbox → IOSurface ──────────────────────────────

#[cfg(target_os = "macos")]
fn export_videotoolbox(av_frame: *mut sys::AVFrame, width: u32, height: u32) -> Option<HwSurface> {
    use ngpu::api::{ExternalHandle, NativeHandle};

    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {
        fn CVPixelBufferGetIOSurface(pixel_buffer: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
        fn CVPixelBufferGetPixelFormatType(pixel_buffer: *mut std::ffi::c_void) -> u32;
    }

    // data[3]=CVPixelBufferRef。
    let pixel_buffer = unsafe { (*av_frame).data[3] as *mut std::ffi::c_void };
    if pixel_buffer.is_null() {
        return None;
    }
    let format = unsafe {
        match CVPixelBufferGetPixelFormatType(pixel_buffer) {
            // '420v' / '420f': NV12（video/full range）
            0x3432_3076 | 0x3432_3066 => zexium_ephekta::VideoFormat::Nv12,
            // 'x420': P010
            0x7834_3230 => zexium_ephekta::VideoFormat::P010,
            _ => return None,
        }
    };
    let surface = unsafe { CVPixelBufferGetIOSurface(pixel_buffer) };
    let native = NativeHandle::new(surface as usize)?;
    let keepalive = clone_frame(av_frame)?;
    Some(HwSurface {
        handle: ExternalHandle::IoSurface(native),
        format,
        width,
        height,
        color_meta: color_meta_of(av_frame),
        keepalive: Box::new(keepalive),
    })
}
