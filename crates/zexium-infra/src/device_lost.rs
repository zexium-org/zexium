//! GPUデバイスロスト検知（段5: wgpuコールバック → ngpuポーリング）。
//!
//! ngpu には device-lost コールバックが無く、喪失は
//! `Runtime::is_device_lost()` のポーリングと、submit/wait の
//! `NgpuError::DeviceLost` で観測する。ここでは監視対象デバイスを
//! 保持し、`is_device_lost()` の呼び出し時点でポーリングして
//! ラッチする。既存の呼び出し側（フレーム毎の確認等）はそのまま
//! ポーリングとして機能する。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use ngpu::api::{Device, NgpuError};

static DEVICE_LOST: AtomicBool = AtomicBool::new(false);

fn watched_device() -> &'static Mutex<Option<Device>> {
    static WATCHED: OnceLock<Mutex<Option<Device>>> = OnceLock::new();
    WATCHED.get_or_init(|| Mutex::new(None))
}

/// 監視対象デバイスを差し替える（初期化・再構成時に呼ぶ）。
/// 旧デバイスの喪失ラッチは引き継がない。
pub fn install_device_lost_watcher(device: &Device) {
    *watched_device()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(device.clone());
    DEVICE_LOST.store(device.runtime().is_device_lost(), Ordering::Relaxed);
}

/// 明示ポーリング。喪失していればラッチして `true` を返す。
pub fn poll_device_lost(device: &Device) -> bool {
    if device.runtime().is_device_lost() {
        mark_device_lost("ngpu Runtime::is_device_lost");
        true
    } else {
        DEVICE_LOST.load(Ordering::Relaxed)
    }
}

/// submit/wait 等のエラーから喪失を観測する。
/// `DeviceLost` だった場合のみラッチして `true` を返す。
pub fn observe_ngpu_error(error: &NgpuError) -> bool {
    if matches!(error, NgpuError::DeviceLost(_)) {
        mark_device_lost(&error.to_string());
        true
    } else {
        false
    }
}

/// ラッチ済みか、監視対象デバイスが喪失していれば `true`。
/// 呼び出しのたびに監視対象をポーリングする。
#[must_use]
pub fn is_device_lost() -> bool {
    if DEVICE_LOST.load(Ordering::Relaxed) {
        return true;
    }
    let device = watched_device()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    device.is_some_and(|device| poll_device_lost(&device))
}

fn mark_device_lost(reason: &str) {
    if !DEVICE_LOST.swap(true, Ordering::Relaxed) {
        eprintln!(
            "{}",
            t!(
                "[Zexium] GPUデバイスロスト検知: %{arg0}",
                arg0 = reason.to_string()
            )
        );
    }
}

#[allow(dead_code)]
pub fn reset_device_lost() {
    DEVICE_LOST.store(false, Ordering::Relaxed);
}
