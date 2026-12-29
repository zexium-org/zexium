//! 動画ファイルの対応可否 probe（旧 neo-media-support）。
//! FFmpeg 直叩きは C++23 側 `cpp/ffmpeg_core.cc` が担う。

use std::path::Path;

use crate::bridge::ffi;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeFailure {
    ContainerOpenFailed,
    NoVideoTrack,
    CodecUnsupported,
    DeviceUnavailable,
    HwFramesCtxUnsupported,
    NeoFrameConversionUnsupported,
}

impl ProbeFailure {
    pub fn message(self) -> &'static str {
        match self {
            Self::ContainerOpenFailed => "ファイルを開けません(コンテナ形式非対応または破損)",
            Self::NoVideoTrack => "映像トラックが見つかりません",
            Self::CodecUnsupported => "非対応のコーデックです",
            Self::DeviceUnavailable => "GPUデコードデバイスが利用できません",
            Self::HwFramesCtxUnsupported => {
                "この映像形式はGPUデコード非対応です(色形式/ビット深度)"
            }
            Self::NeoFrameConversionUnsupported => "GPUフレーム変換が非対応の形式です",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProbeReport {
    pub width: u32,
    pub height: u32,
    pub codec_name: String,
    pub sw_format_i32: i32,
}

pub fn probe(path: &Path) -> Result<ProbeReport, ProbeFailure> {
    let result = ffi::probe_media(&path.to_string_lossy());
    match result.kind {
        0 => Ok(ProbeReport {
            width: result.width,
            height: result.height,
            codec_name: result.codec_name,
            sw_format_i32: result.sw_format,
        }),
        2 => Err(ProbeFailure::NoVideoTrack),
        3 => Err(ProbeFailure::CodecUnsupported),
        4 => Err(ProbeFailure::DeviceUnavailable),
        5 => Err(ProbeFailure::HwFramesCtxUnsupported),
        _ => Err(ProbeFailure::ContainerOpenFailed),
    }
}
