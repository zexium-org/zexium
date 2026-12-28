use super::config;

pub const GRID_MODE_AUTO: i32 = 0;

pub fn default_total_frames() -> i32 {
    config::DEFAULT_TOTAL_FRAMES
}

pub fn default_layer_states() -> Vec<(bool, bool)> {
    vec![(true, false); config::DEFAULT_LAYER_COUNT]
}

#[derive(Clone, Debug)]
pub struct SceneMeta {
    pub id: i32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub total_frames: i32,
    pub layer_states: Vec<(bool, bool)>,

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
            width: config::PROJECT_DEFAULT_WIDTH,
            height: config::PROJECT_DEFAULT_HEIGHT,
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
        let fps = u32_to_f32(self.fps.max(1));
        let interval = match self.grid_mode {
            1 => {
                let beats_per_minute = self.grid_bpm.max(1.0);
                let beat_frames = (fps * 60.0 / beats_per_minute).max(1.0);
                let subdivision = i32_to_f32(self.grid_subdivision.max(1));
                f32_to_i32((beat_frames / subdivision).round().max(1.0))
            }
            2 => self.grid_interval.max(1),
            _ => f32_to_i32(fps.round().max(1.0)),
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
        let offset_frames = f32_to_i32(self.grid_offset * u32_to_f32(self.fps.max(1)));
        let relative = frame.saturating_sub(offset_frames);
        let nearest = f32_to_i32((i32_to_f32(relative) / i32_to_f32(interval)).round())
            .saturating_mul(interval)
            .saturating_add(offset_frames);
        if nearest.saturating_sub(frame).abs() <= self.magnetic_snap_range {
            nearest
        } else {
            frame
        }
    }
}

pub fn usize_to_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

pub fn u32_to_f32(value: u32) -> f32 {
    value.to_string().parse().unwrap_or(f32::MAX)
}

pub fn i32_to_f32(value: i32) -> f32 {
    value.to_string().parse().unwrap_or_else(|_| {
        if value.is_negative() {
            f32::MIN
        } else {
            f32::MAX
        }
    })
}

pub fn f32_to_i32(value: f32) -> i32 {
    if !value.is_finite() {
        return if value.is_sign_negative() {
            i32::MIN
        } else {
            i32::MAX
        };
    }
    value.round().to_string().parse().unwrap_or_else(|_| {
        if value.is_sign_negative() {
            i32::MIN
        } else {
            i32::MAX
        }
    })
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

