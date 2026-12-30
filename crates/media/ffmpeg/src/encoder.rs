//! 動画エンコーダ。候補の選択と FFmpeg の呼び出しは C++ 側（`cpp/encoder.cc`）にある。

use std::path::Path;

use cxx::UniquePtr;

use crate::bridge::ffi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderCodec {
    H264,
    H265,
}

/// `Auto` は HW を試し、使えなければ SW。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderBackend {
    Auto,
    Hardware,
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

pub struct VideoEncoder(UniquePtr<ffi::VideoEncoder>);

// SAFETY: C++ の `VideoEncoder` はスレッド固有の状態を持たない。単独所有し、
// 変更は `&mut self` 経由なので、同時アクセスは発生しない。
unsafe impl Send for VideoEncoder {}

impl VideoEncoder {
    /// # Errors
    /// 使えるエンコーダがない、または出力を作れない場合。
    pub fn open(path: &Path, config: EncoderConfig) -> Result<Self, String> {
        let settings = ffi::EncoderSettings {
            width: config.width,
            height: config.height,
            fps: config.fps,
            average_bitrate: config.average_bitrate,
            max_bitrate: config.max_bitrate,
            hevc: config.codec == EncoderCodec::H265,
            hardware: config.backend != EncoderBackend::Software,
            software: config.backend != EncoderBackend::Hardware,
        };
        ffi::open_encoder(&path.to_string_lossy(), &settings)
            .map(Self)
            .map_err(|e| e.to_string())
    }

    #[must_use]
    pub fn name(&self) -> String {
        self.0.name()
    }

    #[must_use]
    pub fn is_hardware(&self) -> bool {
        self.0.is_hardware()
    }

    /// # Errors
    /// 寸法の不一致、エンコードや書き込みの失敗。
    pub fn encode_rgba8(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.0.pin_mut().encode(rgba).map_err(|e| e.to_string())
    }

    /// # Errors
    /// 残りのフレームや終端を書けない場合。
    pub fn finish(mut self) -> Result<(), String> {
        self.0.pin_mut().finish().map_err(|e| e.to_string())
    }
}
