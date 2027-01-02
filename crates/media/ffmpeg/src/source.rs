//! `VideoDecoder` / `FrameUploader` の実装。
//!
//! 復号（[`FfmpegDecoder`]）はブランド無しで別スレッドに置く。HW 面は
//! 共有ハンドルでゼロコピー、それ以外は NV12 / P010 の平面画素を返す。
//! 転送（[`FfmpegUploader`]）はブランド `'d` の内側で ephekta により
//! RGBA テクスチャ化する。
//!
//! HW 面は次の復号まで C++ が保持し再利用しうるため、外部ハンドルの
//! フレームは解放通知付きで返し、転送完了まで次の復号を止める
//! （[`VideoDecoder::wait_released`]）。

use std::path::Path;
use std::sync::mpsc;

use ngpu::api::device::{Device, Queue};
#[cfg(target_os = "linux")]
use ngpu::api::resource::DmaBufPlane;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use ngpu::api::resource::NativeHandle;
use ngpu::api::video::{PlanarVideoFrame, VideoFormat};
use zexium_ephekta::{Compositor, ExternalHandle, Texture};
use zexium_media_api::{
    DecodedFrame, DecodedPayload, FrameUploader, MediaKind, MediaMeta, MediaVTable, UploadError,
    VideoDecoder, VideoParts,
};

use crate::bridge::ffi;
use crate::owned::Owned;

/// 共有ハンドルと、それが指す面全体の寸法。
type Surface = (ExternalHandle, [u32; 2]);

/// ブランド無しの復号側。GPU 資源を持たないため別スレッドへ渡せる。
struct FfmpegDecoder {
    decoder: Owned<ffi::VideoDecoder>,
    /// ハンドル取得に失敗した後は CPU 経由にする。import 失敗による
    /// 切り替えは呼び出し側が `allow_zero_copy` で伝える。
    zero_copy: bool,
    /// 前回返した外部ハンドルフレームの解放通知。
    pending_release: Option<mpsc::Receiver<()>>,
}

impl FfmpegDecoder {
    fn open(path: &Path) -> Result<Self, String> {
        let decoder = ffi::open_decoder(&path.to_string_lossy()).map_err(|e| e.to_string())?;
        Ok(Self {
            decoder: Owned::new(decoder)?,
            zero_copy: true,
            pending_release: None,
        })
    }

    #[cfg(target_os = "linux")]
    fn surface(&mut self, size: [u32; 2]) -> Result<Surface, String> {
        use std::os::fd::{FromRawFd, OwnedFd};

        let buffer = self.decoder.get().dma_buf().map_err(|e| e.to_string())?;
        let handle = ExternalHandle::DmaBuf {
            fds: buffer
                .fds
                .into_iter()
                // SAFETY: C++ が複製した fd で、所有者はここで作る `OwnedFd` だけ。
                .map(|fd| unsafe { OwnedFd::from_raw_fd(fd) })
                .collect(),
            modifier: buffer.modifier,
            planes: buffer
                .planes
                .into_iter()
                .map(|p| DmaBufPlane {
                    fd_index: p.fd_index,
                    offset: p.offset,
                    row_pitch: p.row_pitch,
                })
                .collect(),
        };
        Ok((handle, size))
    }

    #[cfg(target_os = "macos")]
    fn surface(&mut self, size: [u32; 2]) -> Result<Surface, String> {
        let surface = self.decoder.get().io_surface().map_err(|e| e.to_string())?;
        NativeHandle::new(surface)
            .map(|handle| (ExternalHandle::IoSurface(handle), size))
            .ok_or_else(|| "IOSurface が null".to_owned())
    }

    #[cfg(target_os = "windows")]
    fn surface(&mut self, _size: [u32; 2]) -> Result<Surface, String> {
        let surface = self
            .decoder
            .pin_mut()
            .shared_surface()
            .map_err(|e| e.to_string())?;
        NativeHandle::new(surface.handle)
            .map(|handle| {
                let size = [surface.width, surface.height];
                (ExternalHandle::Win32Shared(handle), size)
            })
            .ok_or_else(|| "共有ハンドルが null".to_owned())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    fn surface(&mut self, _size: [u32; 2]) -> Result<Surface, String> {
        Err("この OS はゼロコピー非対応".to_owned())
    }
}

impl VideoDecoder for FfmpegDecoder {
    fn width(&self) -> u32 {
        self.decoder.get().width()
    }

    fn height(&self) -> u32 {
        self.decoder.get().height()
    }

    fn fps(&self) -> f64 {
        self.decoder.get().fps()
    }

    fn total_frames(&self) -> i64 {
        self.decoder.get().frame_count()
    }

    fn keyframes(&self) -> Vec<i64> {
        self.decoder.get().keyframes()
    }

    fn wait_released(&mut self) {
        // 面は転送側がフレームを破棄するまで再利用できない。破棄は
        // 転送完了後か、待ち行列ごと捨てられた場合に起きる。
        if let Some(release) = self.pending_release.take() {
            let _ = release.recv();
        }
    }

    fn decode(&mut self, index: i64, allow_zero_copy: bool) -> Result<DecodedFrame, String> {
        let info = self
            .decoder
            .pin_mut()
            .decode(index)
            .map_err(|e| e.to_string())?;
        let format = if info.ten_bit {
            VideoFormat::P010
        } else {
            VideoFormat::Nv12
        };
        let size = [info.width, info.height];

        if info.shareable && allow_zero_copy && self.zero_copy {
            match self.surface(size) {
                Ok((handle, surface)) => {
                    let (frame, release) = DecodedFrame::gated(DecodedPayload::Imported {
                        format,
                        surface,
                        size,
                        color_matrix: info.color_matrix,
                        full_range: info.full_range,
                        handle,
                    });
                    self.pending_release = Some(release);
                    return Ok(frame);
                }
                Err(err) => {
                    eprintln!("[ffmpeg] ゼロコピー不可、CPU 経由に切り替える: {err}");
                    self.zero_copy = false;
                    // 現在のコマはまだ C++ 側にあるため、そのまま画素を写す。
                }
            }
        }

        let row = info.width as usize * if info.ten_bit { 2 } else { 1 };
        let luma = row * info.height as usize;
        let mut pixels = vec![0; luma * 3 / 2];
        self.decoder
            .pin_mut()
            .copy_pixels(&mut pixels)
            .map_err(|e| e.to_string())?;
        Ok(DecodedFrame::new(DecodedPayload::Planar {
            format,
            width: info.width,
            height: info.height,
            color_matrix: info.color_matrix,
            full_range: info.full_range,
            pixels,
        }))
    }
}

/// ブランド `'d` の内側の転送側。復号は行わない。
struct FfmpegUploader<'d> {
    compositor: Option<Compositor<'d>>,
}

impl<'d> FfmpegUploader<'d> {
    fn compositor(
        &mut self,
        device: &Device<'d>,
        queue: &Queue<'d>,
    ) -> Result<&mut Compositor<'d>, String> {
        Ok(match &mut self.compositor {
            Some(compositor) => compositor,
            empty => empty.insert(Compositor::new(device.clone(), queue)?),
        })
    }
}

impl<'d> FrameUploader<'d> for FfmpegUploader<'d> {
    fn upload(
        &mut self,
        frame: &DecodedFrame,
        device: &Device<'d>,
        queue: &Queue<'d>,
    ) -> Result<Texture<'d>, UploadError> {
        // `frame` は呼び出し側が保持し、合成は GPU の完了を待って
        // 返るため、戻った時点で面を解放してよい。
        match &frame.payload {
            DecodedPayload::Imported {
                format,
                surface,
                size,
                color_matrix,
                full_range,
                handle,
            } => {
                let meta = zexium_ephekta::video_color_meta(*color_matrix, *full_range);
                self.compositor(device, queue)
                    .map_err(UploadError::Failed)?
                    .composite_imported(*format, *surface, *size, meta, handle)
                    .map_err(UploadError::ImportFailed)
            }
            DecodedPayload::Planar {
                format,
                width,
                height,
                color_matrix,
                full_range,
                pixels,
            } => {
                let meta = zexium_ephekta::video_color_meta(*color_matrix, *full_range);
                let planar = match format {
                    VideoFormat::P010 => PlanarVideoFrame::new_p010(device, *width, *height),
                    _ => PlanarVideoFrame::new_nv12(device, *width, *height),
                }
                .map_err(|e| UploadError::Failed(e.to_string()))?;
                let row = *width as usize
                    * if matches!(format, VideoFormat::P010) {
                        2
                    } else {
                        1
                    };
                let luma = row * *height as usize;
                let planes: [&[u8]; 2] = pixels
                    .split_at_checked(luma)
                    .ok_or_else(|| UploadError::Failed("平面画素が不足".to_owned()))?
                    .into();
                planar
                    .upload_sync(queue, &planes)
                    .map_err(|e| UploadError::Failed(e.to_string()))?;
                self.compositor(device, queue)
                    .map_err(UploadError::Failed)?
                    .composite_planar(&planar, meta)
                    .map_err(UploadError::Failed)
            }
        }
    }
}

static EXTENSIONS: &[&str] = &["mp4", "mov", "mkv", "avi", "webm", "m4v"];

static META: MediaMeta = MediaMeta {
    id: "zexium.media.ffmpeg",
    name: "FFmpeg Video Decoder",
    kind: MediaKind::Video,
    extensions_ptr: EXTENSIONS.as_ptr(),
    extensions_len: EXTENSIONS.len(),
};

fn open_video<'d>(
    path: &Path,
    _brand: std::marker::PhantomData<&'d ()>,
) -> Result<VideoParts<'d>, String> {
    Ok(VideoParts {
        decoder: Box::new(FfmpegDecoder::open(path)?),
        uploader: Box::new(FfmpegUploader { compositor: None }),
    })
}

#[must_use]
pub fn native_vtable() -> MediaVTable {
    MediaVTable {
        meta: || &META,
        open_video: Some(open_video),
        open_image: None,
        decode_audio: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "HW デコーダと dma-buf を取り込める GPU を持つ実機が必要"]
    fn hardware_frames_are_imported_without_copy() {
        use crate::{EncoderBackend, EncoderCodec, EncoderConfig, VideoEncoder};

        let path = std::env::temp_dir().join(format!("zexium-zerocopy-{}.mp4", std::process::id()));
        for (width, height) in [(640, 360), (1920, 1080)] {
            let config = EncoderConfig {
                width,
                height,
                fps: 30,
                average_bitrate: 4_000_000,
                max_bitrate: 8_000_000,
                codec: EncoderCodec::H264,
                backend: EncoderBackend::Hardware,
            };
            let mut encoder = VideoEncoder::open(&path, config).expect("encoder");
            for _ in 0..8 {
                let frame = [200, 80, 40, 255].repeat((width * height) as usize);
                encoder.encode_rgba8(&frame).expect("encode");
            }
            encoder.finish().expect("finish");

            use ngpu::api::device::{AdapterRequestDesc, Instance, RuntimeDesc};
            let instance = Instance::new().expect("instance");
            let runtime = instance
                .request_adapter(&AdapterRequestDesc::default())
                .expect("adapter")
                .request_runtime(&RuntimeDesc::default())
                .expect("runtime");
            Device::with(runtime, |device, queue| {
                let mut decoder = FfmpegDecoder::open(&path).expect("open");
                let mut uploader = FfmpegUploader { compositor: None };
                for index in [0, 5, 2] {
                    decoder.wait_released();
                    let frame = decoder.decode(index, true).expect("decode");
                    assert!(
                        matches!(frame.payload, DecodedPayload::Imported { .. }),
                        "ゼロコピーでない: {width}x{height} frame={index}"
                    );
                    let texture = uploader.upload(&frame, &device, &queue).expect("upload");
                    assert_eq!((texture.width(), texture.height()), (width, height));
                    drop(frame);
                }
                assert!(decoder.zero_copy, "CPU 経由に落ちた: {width}x{height}");
            })
            .expect("device");
        }
        std::fs::remove_file(path).expect("remove");
    }
}
