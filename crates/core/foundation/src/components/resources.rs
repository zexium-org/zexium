use crate::config;
use zexium_plugin_host::{PluginCatalogEntry, PluginFormat};
use zexium_media_ffmpeg::default_hw_device_type_priority;
use shipyard::Unique;

mod scene;
mod settings;
#[cfg(test)]
mod tests;

pub use scene::{GRID_MODE_AUTO, SceneMeta, SceneResource};
pub use settings::{AudioPluginSettingsResource, SystemSettingsResource};


#[derive(Clone, Debug, Unique)]
pub struct ProjectResource {
    pub name: String,
    pub dir: Option<std::path::PathBuf>,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
}

impl ProjectResource {
    pub const DEFAULT_WIDTH: u32 = config::PROJECT_DEFAULT_WIDTH;
    pub const DEFAULT_HEIGHT: u32 = config::PROJECT_DEFAULT_HEIGHT;

    pub fn new() -> Self {
        Self {
            name: String::new(),
            dir: None,
            fps: config::PROJECT_DEFAULT_FPS,
            width: Self::DEFAULT_WIDTH,
            height: Self::DEFAULT_HEIGHT,
            audio_sample_rate: config::PROJECT_DEFAULT_AUDIO_SAMPLE_RATE,
            audio_channels: config::PROJECT_DEFAULT_AUDIO_CHANNELS,
        }
    }
}

pub const DEFAULT_LAYER_COUNT: usize = config::DEFAULT_LAYER_COUNT;

fn default_total_frames() -> i32 {
    config::DEFAULT_TOTAL_FRAMES
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerState {
    pub visible: bool,
    pub locked: bool,
    pub solo: bool,
    pub shy: bool,
    pub video_enabled: bool,
    pub audio_enabled: bool,
}

impl Default for LayerState {
    fn default() -> Self {
        Self {
            visible: true,
            locked: false,
            solo: false,
            shy: false,
            video_enabled: true,
            audio_enabled: true,
        }
    }
}

fn default_layer_states() -> Vec<LayerState> {
    vec![LayerState::default(); DEFAULT_LAYER_COUNT]
}

#[derive(Unique)]
pub struct TimelineResource {
    pub current_frame: i32,
    pub total_frames: i32,
    pub next_id: usize,
    pub zoom_scale: f32,
    pub layer_count: i32,
}

impl TimelineResource {
    pub fn new() -> Self {
        Self {
            current_frame: 0,
            total_frames: config::DEFAULT_TOTAL_FRAMES,
            next_id: 1,
            zoom_scale: 1.0,
            layer_count: DEFAULT_LAYER_COUNT as i32,
        }
    }
}

#[derive(Unique)]
pub struct LayerStates(pub Vec<LayerState>);

impl LayerStates {
    pub fn new(count: usize) -> Self {
        Self(vec![LayerState::default(); count])
    }

    pub fn set_visible(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.visible = v;
        }
    }

    pub fn set_locked(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.locked = v;
        }
    }

    pub fn set_solo(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.solo = v;
        }
    }

    pub fn set_shy(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.shy = v;
        }
    }

    pub fn set_video_enabled(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.video_enabled = v;
        }
    }

    pub fn set_audio_enabled(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.audio_enabled = v;
        }
    }

            pub fn is_effectively_visible(&self, layer: usize) -> bool {
        let any_solo = self.0.iter().any(|s| s.solo);
        match self.0.get(layer) {
            None => false,
            Some(s) => {
                if s.shy {
                    return false;
                }
                if any_solo {
                    s.solo
                } else {
                    s.visible
                }
            }
        }
    }
}
