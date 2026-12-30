//! `VideoSource` の実装。C++ の復号フレームを ephekta で RGBA テクスチャにする。
//! HW 面は共有ハンドルでゼロコピー、それ以外は NV12 / P010 をアップロードする。

use std::path::Path;

use cxx::UniquePtr;
use ngpu::api::video::{PlanarVideoFrame, VideoFormat};
use ngpu::api::{Device, Queue, Texture};
use zexium_ephekta::{Compositor, ExternalHandle};
use zexium_media_api::{MediaKind, MediaMeta, MediaVTable, VideoSource};

use crate::bridge::ffi;

/// 共有ハンドルと、それが指す面全体の寸法。
type Surface = (ExternalHandle, [u32; 2]);

struct FfmpegVideoSource {
    decoder: UniquePtr<ffi::VideoDecoder>,
    compositor: Option<Compositor>,
    last: Option<(i64, Texture)>,
    /// import に失敗した後は CPU 経由にする。
    zero_copy: bool,
    pixels: Vec<u8>,
}

// SAFETY: `VideoDecoder` はスレッド固有の状態を持たない。`UniquePtr` が単独所有し、
// 全ての操作は `&mut self` 経由なので、同時アクセスは発生しない。
unsafe impl Send for FfmpegVideoSource {}

impl FfmpegVideoSource {
    fn open(path: &Path) -> Result<Self, String> {
        let decoder = ffi::open_decoder(&path.to_string_lossy()).map_err(|e| e.to_string())?;
        Ok(Self {
            decoder,
            compositor: None,
            last: None,
            zero_copy: true,
            pixels: Vec::new(),
        })
    }

    #[cfg(target_os = "linux")]
    fn surface(&mut self, size: [u32; 2]) -> Result<Surface, String> {
        use std::os::fd::{FromRawFd, OwnedFd};

        let buffer = self.decoder.dma_buf().map_err(|e| e.to_string())?;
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
                .map(|p| ngpu::api::DmaBufPlane {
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
        let surface = self.decoder.io_surface().map_err(|e| e.to_string())?;
        ngpu::api::NativeHandle::new(surface)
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
        ngpu::api::NativeHandle::new(surface.handle)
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

    fn compositor(&mut self, device: &Device, queue: &Queue) -> Result<&mut Compositor, String> {
        Ok(match &mut self.compositor {
            Some(compositor) => compositor,
            empty => empty.insert(Compositor::new(device.clone(), queue.clone())?),
        })
    }

    fn render(&mut self, index: i64, device: &Device, queue: &Queue) -> Result<Texture, String> {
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
        let meta = zexium_ephekta::video_color_meta(info.color_matrix, info.full_range);

        if info.shareable && self.zero_copy {
            // 面は次の decode まで C++ が保持する。合成は GPU の完了を待って返る。
            let imported = self.surface(size).and_then(|(handle, surface)| {
                self.compositor(device, queue)?
                    .composite_imported(format, surface, size, meta, &handle)
            });
            match imported {
                Ok(texture) => return Ok(texture),
                Err(err) => {
                    eprintln!("[ffmpeg] ゼロコピー不可、CPU 経由に切り替える: {err}");
                    self.zero_copy = false;
                    return self.render(index, device, queue);
                }
            }
        }

        let row = info.width as usize * if info.ten_bit { 2 } else { 1 };
        let luma = row * info.height as usize;
        self.pixels.resize(luma * 3 / 2, 0);
        self.decoder
            .pin_mut()
            .copy_pixels(&mut self.pixels)
            .map_err(|e| e.to_string())?;
        let frame = PlanarVideoFrame::new(device, format, info.width, info.height)
            .map_err(|e| e.to_string())?;
        let (y, uv) = self.pixels.split_at(luma);
        frame.upload(queue, &[y, uv]).map_err(|e| e.to_string())?;
        self.compositor(device, queue)?
            .composite_planar(&frame, meta)
    }
}

impl VideoSource for FfmpegVideoSource {
    fn width(&self) -> u32 {
        self.decoder.width()
    }

    fn height(&self) -> u32 {
        self.decoder.height()
    }

    fn fps(&self) -> f64 {
        self.decoder.fps()
    }

    fn total_frames(&self) -> i64 {
        self.decoder.frame_count()
    }

    fn frame(&mut self, index: i64, device: &Device, queue: &Queue) -> Result<Texture, String> {
        if let Some((last, texture)) = &self.last
            && *last == index
        {
            return Ok(texture.clone());
        }
        let texture = self.render(index, device, queue)?;
        self.last = Some((index, texture.clone()));
        Ok(texture)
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

fn open_video(path: &Path) -> Result<Box<dyn VideoSource>, String> {
    FfmpegVideoSource::open(path).map(|s| Box::new(s) as Box<dyn VideoSource>)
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
    use crate::{EncoderBackend, EncoderCodec, EncoderConfig, VideoEncoder};

    #[test]
    #[ignore = "HW デコーダと dma-buf を取り込める GPU を持つ実機が必要"]
    fn hardware_frames_are_imported_without_copy() {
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

            let instance = ngpu::api::Instance::new().expect("instance");
            let runtime = instance
                .request_adapter(&ngpu::api::RequestAdapterOptions::default())
                .expect("adapter")
                .request_runtime(&ngpu::api::RuntimeDescriptor::default())
                .expect("runtime");
            let (device, queue) = Device::new(runtime).expect("device");
            let mut source = FfmpegVideoSource::open(&path).expect("open");
            for index in [0, 5, 2] {
                let texture = source.frame(index, &device, &queue).expect("frame");
                assert_eq!((texture.width(), texture.height()), (width, height));
            }
            assert!(source.zero_copy, "CPU 経由に落ちた: {width}x{height}");
        }
        std::fs::remove_file(path).expect("remove");
    }
}
