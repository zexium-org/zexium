//! システム設定と、その保存形式との変換。

use crate::config;
use zexium_plugin_host::{PluginCatalogEntry, PluginFormat};
use shipyard::Unique;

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
    pub check_update_on_startup: bool,
    pub crash_reporting_enabled: bool,
    pub max_group_chain_depth: i32,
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
            check_update_on_startup: value.check_update_on_startup,
            crash_reporting_enabled: value.crash_reporting_enabled,
            max_group_chain_depth: value.max_group_chain_depth,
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
            check_update_on_startup: value.check_update_on_startup,
            crash_reporting_enabled: value.crash_reporting_enabled,
            max_group_chain_depth: value.max_group_chain_depth,
        })
    }
}

impl Default for SystemSettingsResource {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemSettingsResource {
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
            check_update_on_startup: config::SYSTEM_DEFAULT_CHECK_UPDATE_ON_STARTUP,
            crash_reporting_enabled: config::SYSTEM_DEFAULT_CRASH_REPORTING_ENABLED,
            max_group_chain_depth: config::SYSTEM_DEFAULT_MAX_GROUP_CHAIN_DEPTH,
        }
    }
}

fn plugin_format_to_i32(format: PluginFormat) -> i32 {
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

fn plugin_format_from_i32(value: i32) -> PluginFormat {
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
