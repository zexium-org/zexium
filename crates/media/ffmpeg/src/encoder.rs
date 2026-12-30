//! 動画エンコーダ。FFmpeg 直叩きは C++23 側 `cpp/ffmpeg_core.cc` が担い、
//! ここでは候補選択（HW→SW 縮退）と公開 API のみを持つ。

use std::path::Path;

use cxx::UniquePtr;

use crate::bridge::ffi::{self, EncoderCore, EncoderOpenConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderCodec {
    H264,
    H265,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderBackend {
    Auto,
    GpuVideo,
    Software,
}

#[derive(Clone, Copy, Debug)]
pub struct EncoderConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub average_bitrate: u32,
    pub max_bitrate: u32,
    pub codec: EncoderCodec,
    pub backend: EncoderBackend,
}

fn hw_candidates(codec: EncoderCodec) -> &'static [&'static str] {
    match codec {
        EncoderCodec::H264 => &["h264_nvenc", "h264_qsv", "h264_amf", "h264_vaapi"],
        EncoderCodec::H265 => &["hevc_nvenc", "hevc_qsv", "hevc_amf", "hevc_vaapi"],
    }
}

fn software_encoder(codec: EncoderCodec) -> &'static str {
    match codec {
        EncoderCodec::H264 => "libx264",
        EncoderCodec::H265 => "libx265",
    }
}

pub fn is_hw_encoder_name(name: &str) -> bool {
    name.ends_with("_nvenc")
        || name.ends_with("_qsv")
        || name.ends_with("_amf")
        || name.ends_with("_vaapi")
}

pub struct VideoEncoder {
    core: UniquePtr<EncoderCore>,
    width: u32,
    height: u32,
    pub encoder_name: String,
}

// SAFETY: EncoderCore はスレッド間で移動のみし、同時アクセスしない。
unsafe impl Send for VideoEncoder {}

impl VideoEncoder {
    pub fn open(output_path: &Path, config: EncoderConfig) -> Result<Self, String> {
        let mut candidates: Vec<&str> = match config.backend {
            EncoderBackend::Auto | EncoderBackend::GpuVideo => hw_candidates(config.codec).to_vec(),
            EncoderBackend::Software => Vec::new(),
        };
        if matches!(
            config.backend,
            EncoderBackend::Auto | EncoderBackend::Software
        ) {
            candidates.push(software_encoder(config.codec));
        }

        let mut last_error = String::from("エンコーダ候補が空です");
        for name in candidates {
            match Self::open_with_encoder(output_path, config, name) {
                Ok(encoder) => return Ok(encoder),
                Err(err) => {
                    eprintln!(
                        "[zexium-media-ffmpeg][encoder] {name} 初期化失敗: {err}、次候補へ縮退"
                    );
                    last_error = err;
                }
            }
        }
        Err(format!("全エンコーダ候補が失敗: {last_error}"))
    }

    fn open_with_encoder(
        output_path: &Path,
        config: EncoderConfig,
        encoder_name: &str,
    ) -> Result<Self, String> {
        let path_str = output_path.to_string_lossy().into_owned();
        let core = ffi::open_encoder(
            &path_str,
            encoder_name,
            &EncoderOpenConfig {
                width: config.width,
                height: config.height,
                fps: config.fps,
                average_bitrate: config.average_bitrate,
                max_bitrate: config.max_bitrate,
                hw_encoder: is_hw_encoder_name(encoder_name),
            },
        );
        let error = ffi::encoder_error(&core);
        if !error.is_empty() {
            return Err(error);
        }
        Ok(Self {
            core,
            width: config.width,
            height: config.height,
            encoder_name: encoder_name.to_owned(),
        })
    }

    pub fn encode_rgba8(&mut self, rgba: &[u8]) -> Result<(), String> {
        let expected = self.width as usize * self.height as usize * 4;
        if rgba.len() != expected {
            return Err(format!(
                "フレームサイズ不一致: 期待{expected}バイト、実際{}バイト",
                rgba.len()
            ));
        }
        let error = ffi::encoder_encode_rgba8(self.core.pin_mut(), rgba);
        if error.is_empty() { Ok(()) } else { Err(error) }
    }

    pub fn finish(mut self) -> Result<(), String> {
        let error = ffi::encoder_finish(self.core.pin_mut());
        if error.is_empty() { Ok(()) } else { Err(error) }
    }
}
