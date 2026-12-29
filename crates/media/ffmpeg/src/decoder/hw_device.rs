//! HW デコード設定ストア（優先順・SW 強制・poisoned 登録）。
//! FFmpeg 直叩き（デコーダ選択・HW 初期化・get_format）は C++23 側
//! `cpp/ffmpeg_core.cc` が担い、ここは設定の保持と open 時スナップショットのみ。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::bridge::ffi::{CodecPriority, OpenConfig};

use super::{effective_decode_thread_cap, hw_decode_extra_frames};

pub(crate) fn poisoned_hw_registry() -> &'static Mutex<HashMap<PathBuf, HashSet<i32>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<PathBuf, HashSet<i32>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn poisoned_hw_types_for(path: &Path) -> HashSet<i32> {
    poisoned_hw_registry()
        .lock()
        .unwrap()
        .get(path)
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn mark_hw_device_poisoned(path: &Path, device_type_i32: i32) {
    eprintln!(
        "[zexium-video-decoder][診断][hw_poisoned登録] path={} device_type={device_type_i32}",
        path.display()
    );
    poisoned_hw_registry()
        .lock()
        .unwrap()
        .entry(path.to_path_buf())
        .or_default()
        .insert(device_type_i32);
}

const HW_DEVICE_TYPE_PRIORITY_DEFAULT: &[&str] = &[
    "cuda",
    "qsv",
    "d3d11va",
    "d3d12va",
    "dxva2",
    "videotoolbox",
    "vulkan",
    "opencl",
    "vdpau",
    "amf",
    "mediacodec",
    "drm",
    "vaapi",
];

pub(crate) fn hw_device_type_priority_store() -> &'static Mutex<Vec<String>> {
    static STORE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(
            HW_DEVICE_TYPE_PRIORITY_DEFAULT
                .iter()
                .map(|s| s.to_string())
                .collect(),
        )
    })
}

pub fn default_hw_device_type_priority() -> Vec<String> {
    HW_DEVICE_TYPE_PRIORITY_DEFAULT
        .iter()
        .map(|s| s.to_string())
        .collect()
}

pub fn set_hw_device_type_priority(order: Vec<String>) {
    let valid: Vec<String> = order
        .into_iter()
        .filter(|name| HW_DEVICE_TYPE_PRIORITY_DEFAULT.contains(&name.as_str()))
        .collect();
    *hw_device_type_priority_store().lock().unwrap() = valid;
}

fn force_sw_codecs_store() -> &'static Mutex<HashSet<String>> {
    static STORE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashSet::new()))
}

/// キーの有無がコーデック単位の個別優先順「有効/無効」を表す。
/// キー不在 = グローバル設定を使用。キー存在 = 個別優先順を使用。
fn per_codec_hw_priority_store() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static STORE: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set_force_sw_decode(codec_kind: &str, forced: bool) {
    let mut store = force_sw_codecs_store().lock().unwrap();
    if forced {
        store.insert(codec_kind.to_owned());
    } else {
        store.remove(codec_kind);
    }
}

pub fn is_force_sw_decode(codec_kind: &str) -> bool {
    force_sw_codecs_store().lock().unwrap().contains(codec_kind)
}

pub fn set_hw_device_type_priority_for_codec(codec_kind: &str, order: Vec<String>) {
    let valid: Vec<String> = order
        .into_iter()
        .filter(|name| HW_DEVICE_TYPE_PRIORITY_DEFAULT.contains(&name.as_str()))
        .collect();
    per_codec_hw_priority_store()
        .lock()
        .unwrap()
        .insert(codec_kind.to_owned(), valid);
}

pub fn clear_hw_device_type_priority_for_codec(codec_kind: &str) {
    per_codec_hw_priority_store()
        .lock()
        .unwrap()
        .remove(codec_kind);
}

pub(crate) fn first_drm_render_node() -> Option<String> {
    let dir = std::fs::read_dir("/dev/dri").ok()?;
    let mut nodes: Vec<String> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("renderD"))
        .collect();
    nodes.sort();
    let name = nodes.into_iter().next()?;
    Some(format!("/dev/dri/{name}"))
}

/// open_decoder（C++）へ渡す設定スナップショット。
pub(crate) fn open_config_snapshot(path: &Path) -> OpenConfig {
    OpenConfig {
        priority_global: hw_device_type_priority_store().lock().unwrap().clone(),
        priority_per_codec: per_codec_hw_priority_store()
            .lock()
            .unwrap()
            .iter()
            .map(|(kind, order)| CodecPriority {
                kind: kind.clone(),
                order: order.clone(),
            })
            .collect(),
        force_sw_kinds: force_sw_codecs_store()
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect(),
        excluded_device_types: poisoned_hw_types_for(path).into_iter().collect(),
        vaapi_render_node: first_drm_render_node().unwrap_or_default(),
        thread_cap: effective_decode_thread_cap(),
        extra_hw_frames: hw_decode_extra_frames(),
    }
}
