use super::audio_plugins::PluginInstanceRef;
use super::components::{AudioParams, MediaSource};
use super::types::Value;
use std::collections::HashMap;

/// ECSの音声クエリ結果。ecs（生成）とaudio（消費）の両方が依存する基盤型。
pub struct ActiveAudioEntity {
    pub id: usize,
    pub audio: AudioParams,
    pub media_source: Option<MediaSource>,
    pub source_frame: i64,
    /// クリップ先頭からのフレーム。
    pub clip_frame: i64,
    /// クリップの長さ。
    pub clip_frames: i64,
    pub timeline_frame: i64,
    pub fps: f64,
    pub plugin_chain: Vec<PluginInstanceRef>,
    pub effects: Vec<(String, HashMap<String, Value>)>,
}
