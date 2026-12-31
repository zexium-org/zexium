use shipyard::Unique;
use zexium_foundation::config;
use zexium_foundation::scene::usize_to_i32;
pub use zexium_foundation::scene::{GRID_MODE_AUTO, SceneMeta};
use zexium_plugin_host::{PluginCatalogEntry, PluginFormat};

pub mod source_size_cache;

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

impl Default for ProjectResource {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectResource {
    pub const DEFAULT_WIDTH: u32 = config::PROJECT_DEFAULT_WIDTH;
    pub const DEFAULT_HEIGHT: u32 = config::PROJECT_DEFAULT_HEIGHT;

    #[must_use]
    pub const fn new() -> Self {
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

#[derive(Unique)]
pub struct TimelineResource {
    pub current_frame: i32,
    pub total_frames: i32,
    pub next_id: usize,
    pub zoom_scale: f32,
    pub layer_count: i32,
}

impl Default for TimelineResource {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineResource {
    #[must_use]
    pub fn new() -> Self {
        Self {
            current_frame: 0,
            total_frames: config::DEFAULT_TOTAL_FRAMES,
            next_id: 1,
            zoom_scale: 1.0,
            layer_count: usize_to_i32(DEFAULT_LAYER_COUNT),
        }
    }
}

#[derive(Unique)]
pub struct LayerStates(pub Vec<(bool, bool)>);

impl LayerStates {
    #[must_use]
    pub fn new(count: usize) -> Self {
        Self(vec![(true, false); count])
    }

    pub fn set_visible(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.0 = v;
        }
    }

    pub fn set_locked(&mut self, layer: usize, v: bool) {
        if let Some(s) = self.0.get_mut(layer) {
            s.1 = v;
        }
    }
}

#[derive(Unique)]
pub struct SceneResource {
    pub scenes: Vec<SceneMeta>,
    pub active_scene: i32,
    pub next_scene_id: i32,
}

impl Default for SceneResource {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneResource {
    #[must_use]
    pub fn new() -> Self {
        Self {
            scenes: vec![SceneMeta::new(0, "Scene 1")],
            active_scene: 0,
            next_scene_id: 1,
        }
    }

    #[must_use]
    pub fn find(&self, id: i32) -> Option<&SceneMeta> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn find_mut(&mut self, id: i32) -> Option<&mut SceneMeta> {
        self.scenes.iter_mut().find(|s| s.id == id)
    }
}

/// 起動時の通信への同意。
#[derive(Clone, Copy, Debug)]
pub struct NetworkConsent {
    pub check_update_on_startup: bool,
    pub crash_reporting_enabled: bool,
}

#[derive(Clone, Debug, Unique)]
pub struct SystemSettingsResource {
    pub autosave_enabled: bool,
    pub autosave_interval_sec: i32,
    pub theme_dark: bool,
    pub theme_id: String,
    pub easing_engine_id: String,
    pub ui_scale_percent: i32,
    pub worker_threads: i32,
    pub audio_max_block_size: i32,
    pub default_snap: bool,
    pub magnetic_snap_range: i32,
    pub network: NetworkConsent,
    pub max_group_chain_depth: i32,
    pub menu_bar_place: i32,
    pub project_tabs_place: i32,
    pub scene_tabs_place: i32,
}

impl From<&SystemSettingsResource> for zexium_schema::SystemSettings {
    fn from(value: &SystemSettingsResource) -> Self {
        Self {
            autosave_enabled: value.autosave_enabled,
            autosave_interval_sec: value.autosave_interval_sec,
            theme_dark: value.theme_dark,
            theme_id: value.theme_id.clone(),
            easing_engine_id: value.easing_engine_id.clone(),
            ui_scale_percent: value.ui_scale_percent,
            worker_threads: value.worker_threads,
            audio_max_block_size: value.audio_max_block_size,
            default_snap: value.default_snap,
            magnetic_snap_range: value.magnetic_snap_range,
            check_update_on_startup: value.network.check_update_on_startup,
            crash_reporting_enabled: value.network.crash_reporting_enabled,
            max_group_chain_depth: value.max_group_chain_depth,
            menu_bar_place: value.menu_bar_place,
            project_tabs_place: value.project_tabs_place,
            scene_tabs_place: value.scene_tabs_place,
        }
    }
}

impl TryFrom<&zexium_schema::SystemSettings> for SystemSettingsResource {
    type Error = String;

    fn try_from(value: &zexium_schema::SystemSettings) -> Result<Self, Self::Error> {
        Ok(Self {
            autosave_enabled: value.autosave_enabled,
            autosave_interval_sec: value.autosave_interval_sec,
            theme_dark: value.theme_dark,
            theme_id: value.theme_id.clone(),
            easing_engine_id: value.easing_engine_id.clone(),
            ui_scale_percent: value.ui_scale_percent,
            worker_threads: value.worker_threads,
            audio_max_block_size: value.audio_max_block_size,
            default_snap: value.default_snap,
            magnetic_snap_range: value.magnetic_snap_range,
            network: NetworkConsent {
                check_update_on_startup: value.check_update_on_startup,
                crash_reporting_enabled: value.crash_reporting_enabled,
            },
            max_group_chain_depth: value.max_group_chain_depth,
            menu_bar_place: value.menu_bar_place,
            project_tabs_place: value.project_tabs_place,
            scene_tabs_place: value.scene_tabs_place,
        })
    }
}

impl zexium_foundation::schema::SchemaContract for crate::resources::SystemSettingsResource {
    type Schema = zexium_schema::SystemSettings;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::SystemSettings::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl zexium_foundation::schema::SchemaContract for crate::resources::AudioPluginSettingsResource {
    type Schema = zexium_schema::AudioPluginSettings;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::AudioPluginSettings::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl Default for SystemSettingsResource {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemSettingsResource {
    #[must_use]
    pub fn new() -> Self {
        Self {
            autosave_enabled: config::SYSTEM_DEFAULT_AUTOSAVE_ENABLED,
            autosave_interval_sec: config::SYSTEM_DEFAULT_AUTOSAVE_INTERVAL_SEC,
            theme_dark: config::SYSTEM_DEFAULT_THEME_DARK,
            theme_id: config::SYSTEM_DEFAULT_THEME_ID.to_string(),
            easing_engine_id: config::SYSTEM_DEFAULT_EASING_ENGINE_ID.to_string(),
            ui_scale_percent: config::SYSTEM_DEFAULT_UI_SCALE_PERCENT,
            worker_threads: config::SYSTEM_DEFAULT_WORKER_THREADS,
            audio_max_block_size: config::SYSTEM_DEFAULT_AUDIO_MAX_BLOCK_SIZE,
            default_snap: config::SYSTEM_DEFAULT_DEFAULT_SNAP,
            magnetic_snap_range: config::SYSTEM_DEFAULT_MAGNETIC_SNAP_RANGE,
            network: NetworkConsent {
                check_update_on_startup: config::SYSTEM_DEFAULT_CHECK_UPDATE_ON_STARTUP,
                crash_reporting_enabled: config::SYSTEM_DEFAULT_CRASH_REPORTING_ENABLED,
            },
            max_group_chain_depth: config::SYSTEM_DEFAULT_MAX_GROUP_CHAIN_DEPTH,
            menu_bar_place: 0,
            project_tabs_place: 0,
            scene_tabs_place: 0,
        }
    }
}

const fn plugin_format_to_i32(format: PluginFormat) -> i32 {
    match format {
        PluginFormat::Vst3 => 0,
        PluginFormat::Clap => 1,
        PluginFormat::Lv2 => 2,
        PluginFormat::Vst2 => 3,
        PluginFormat::Au => 4,
        PluginFormat::Sf2 => 5,
        PluginFormat::Sfz => 6,
        PluginFormat::Jsfx => 7,
        PluginFormat::Internal => 8,
    }
}

const fn plugin_format_from_i32(value: i32) -> PluginFormat {
    match value {
        0 => PluginFormat::Vst3,
        1 => PluginFormat::Clap,
        2 => PluginFormat::Lv2,
        3 => PluginFormat::Vst2,
        4 => PluginFormat::Au,
        5 => PluginFormat::Sf2,
        6 => PluginFormat::Sfz,
        7 => PluginFormat::Jsfx,
        _ => PluginFormat::Internal,
    }
}

#[derive(Clone, Debug, Unique)]
pub struct AudioPluginSettingsResource {
    pub scan_paths: Vec<String>,
    pub disabled_plugin_ids: Vec<String>,
    pub cached_catalog: Vec<PluginCatalogEntry>,
    pub auto_detect_system: bool,
}

impl Default for AudioPluginSettingsResource {
    fn default() -> Self {
        Self {
            scan_paths: Vec::new(),
            disabled_plugin_ids: Vec::new(),
            cached_catalog: Vec::new(),
            auto_detect_system: true,
        }
    }
}

impl AudioPluginSettingsResource {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

fn plugin_catalog_entry_to_schema(
    value: &PluginCatalogEntry,
) -> zexium_schema::AudioPluginCatalogEntry {
    zexium_schema::AudioPluginCatalogEntry {
        format: plugin_format_to_i32(value.format),
        name: value.name.clone(),
        vendor: value.vendor.clone(),
        plugin_id: value.plugin_id.clone(),
        path: value.path.to_string_lossy().to_string(),
    }
}

fn plugin_catalog_entry_from_schema(
    value: &zexium_schema::AudioPluginCatalogEntry,
) -> PluginCatalogEntry {
    PluginCatalogEntry {
        format: plugin_format_from_i32(value.format),
        name: value.name.clone(),
        vendor: value.vendor.clone(),
        plugin_id: value.plugin_id.clone(),
        path: std::path::PathBuf::from(&value.path),
    }
}

impl From<&AudioPluginSettingsResource> for zexium_schema::AudioPluginSettings {
    fn from(value: &AudioPluginSettingsResource) -> Self {
        Self {
            scan_paths: value.scan_paths.clone(),
            disabled_plugin_ids: value.disabled_plugin_ids.clone(),
            cached_catalog: value
                .cached_catalog
                .iter()
                .map(plugin_catalog_entry_to_schema)
                .collect(),
            auto_detect_system: value.auto_detect_system,
        }
    }
}

impl TryFrom<&zexium_schema::AudioPluginSettings> for AudioPluginSettingsResource {
    type Error = String;

    fn try_from(value: &zexium_schema::AudioPluginSettings) -> Result<Self, Self::Error> {
        Ok(Self {
            scan_paths: value.scan_paths.clone(),
            disabled_plugin_ids: value.disabled_plugin_ids.clone(),
            cached_catalog: value
                .cached_catalog
                .iter()
                .map(plugin_catalog_entry_from_schema)
                .collect(),
            auto_detect_system: value.auto_detect_system,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bpm_grid_uses_subdivision_frames() {
        let mut meta = SceneMeta::new(0, "Scene 1");
        meta.fps = 30;
        meta.grid_mode = 1;
        meta.grid_bpm = 120.0;
        meta.grid_subdivision = 2;
        meta.enable_snap = true;
        meta.magnetic_snap_range = 10;

        assert_eq!(meta.effective_grid_interval(), 8);
        assert_eq!(meta.snap_frame(7), 8);
        assert_eq!(meta.snap_frame(15), 16);
    }

    #[test]
    fn fixed_frame_grid_uses_configured_interval() {
        let mut meta = SceneMeta::new(0, "Scene 1");
        meta.grid_mode = 2;
        meta.grid_interval = 24;
        meta.enable_snap = true;
        meta.magnetic_snap_range = 10;

        assert_eq!(meta.effective_grid_interval(), 24);
        assert_eq!(meta.snap_frame(23), 24);
        assert_eq!(meta.snap_frame(25), 24);
    }
}
