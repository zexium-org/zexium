#![recursion_limit = "256"]
rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
macro_rules! t {
    ($($args:tt)*) => {
        rust_i18n::t!($($args)*).to_string()
    };
}

pub mod cache;
pub mod loader;
pub mod runtime;
pub mod text;
pub mod waveform;
pub mod worker;

pub use zexium_media_api::MediaKind;

/// 共有ngpuデバイスをmedia側（FFmpegデコーダ／プール／ephekta合成）へ
/// 登録する。合成ルートが描画デバイス確定時に呼ぶ。
pub fn set_shared_ngpu_device(device: zexium_media_api::Device, queue: zexium_media_api::Queue) {
    zexium_media_ffmpeg::set_shared_ngpu_device(device, queue);
}

pub fn detect_kind(path: &std::path::Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    loader::find_by_extension(&ext).map(|p| p.kind)
}
