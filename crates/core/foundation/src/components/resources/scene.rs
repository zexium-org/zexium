//! シーンと、その保存形式との変換。

use crate::config;
use zexium_plugin_host::{PluginCatalogEntry, PluginFormat};
use zexium_media_ffmpeg::default_hw_device_type_priority;
use shipyard::Unique;
use super::{LayerState, ProjectResource, default_layer_states, default_total_frames};

pub const GRID_MODE_AUTO: i32 = 0;

#[derive(Clone, Debug)]
pub struct SceneMeta {
    pub id: i32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub total_frames: i32,
    pub layer_states: Vec<LayerState>,

    pub grid_mode: i32,
    pub grid_bpm: f32,
    pub grid_offset: f32,
    pub grid_interval: i32,
    pub grid_subdivision: i32,
    pub enable_snap: bool,
    pub magnetic_snap_range: i32,
}

impl SceneMeta {
    pub fn new(id: i32, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            width: ProjectResource::DEFAULT_WIDTH,
            height: ProjectResource::DEFAULT_HEIGHT,
            fps: config::PROJECT_DEFAULT_FPS,
            total_frames: default_total_frames(),
            layer_states: default_layer_states(),
            grid_mode: GRID_MODE_AUTO,
            grid_bpm: config::SCENE_DEFAULT_GRID_BPM,
            grid_offset: config::SCENE_DEFAULT_GRID_OFFSET,
            grid_interval: config::SCENE_DEFAULT_GRID_INTERVAL,
            grid_subdivision: config::SCENE_DEFAULT_GRID_SUBDIVISION,
            enable_snap: config::SCENE_DEFAULT_ENABLE_SNAP,
            magnetic_snap_range: config::SCENE_DEFAULT_MAGNETIC_SNAP_RANGE,
        }
    }

    pub fn new_with_defaults(
        id: i32,
        name: impl Into<String>,
        default_snap: bool,
        magnetic_snap_range: i32,
    ) -> Self {
        let mut meta = Self::new(id, name);
        meta.enable_snap = default_snap;
        meta.magnetic_snap_range = magnetic_snap_range;
        meta
    }

    pub fn effective_grid_interval(&self) -> i32 {
        let fps = self.fps.max(1) as f32;
        let interval = match self.grid_mode {
            1 => {
                let beats_per_minute = self.grid_bpm.max(1.0);
                let beat_frames = (fps * 60.0 / beats_per_minute).max(1.0);
                let subdivision = self.grid_subdivision.max(1) as f32;
                (beat_frames / subdivision).round().max(1.0) as i32
            }
            2 => self.grid_interval.max(1),
            _ => fps.round().max(1.0) as i32,
        };
        interval.max(1)
    }

    pub fn snap_frame(&self, frame: i32) -> i32 {
        if !self.enable_snap {
            return frame;
        }
        let interval = self.effective_grid_interval();
        if interval <= 0 {
            return frame;
        }
        let offset_frames = (self.grid_offset * self.fps.max(1) as f32).round() as i32;
        let relative = frame - offset_frames;
        let nearest =
            ((relative as f32 / interval as f32).round() as i32) * interval + offset_frames;
        if (nearest - frame).abs() <= self.magnetic_snap_range {
            nearest
        } else {
            frame
        }
    }
}

#[derive(Unique)]
pub struct SceneResource {
    pub scenes: Vec<SceneMeta>,
    pub active_scene: i32,
    pub next_scene_id: i32,
}

impl SceneResource {
    pub fn new() -> Self {
        Self {
            scenes: vec![SceneMeta::new(0, "Scene 1")],
            active_scene: 0,
            next_scene_id: 1,
        }
    }

    pub fn find(&self, id: i32) -> Option<&SceneMeta> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn find_mut(&mut self, id: i32) -> Option<&mut SceneMeta> {
        self.scenes.iter_mut().find(|s| s.id == id)
    }
}

impl From<&SceneMeta> for zexium_schema::SceneMeta {
    fn from(value: &SceneMeta) -> Self {
        Self {
            id: value.id,
            name: value.name.clone(),
            width: value.width,
            height: value.height,
            fps: value.fps,
            grid_mode: value.grid_mode,
            grid_bpm: value.grid_bpm,
            grid_offset: value.grid_offset,
            grid_interval: value.grid_interval,
            grid_subdivision: value.grid_subdivision,
            enable_snap: value.enable_snap,
            magnetic_snap_range: value.magnetic_snap_range,
        }
    }
}

impl TryFrom<&zexium_schema::SceneMeta> for SceneMeta {
    type Error = String;

    fn try_from(value: &zexium_schema::SceneMeta) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id,
            name: value.name.clone(),
            width: value.width,
            height: value.height,
            fps: value.fps,
            total_frames: default_total_frames(),
            layer_states: default_layer_states(),
            grid_mode: value.grid_mode,
            grid_bpm: value.grid_bpm,
            grid_offset: value.grid_offset,
            grid_interval: value.grid_interval,
            grid_subdivision: value.grid_subdivision,
            enable_snap: value.enable_snap,
            magnetic_snap_range: value.magnetic_snap_range,
        })
    }
}
