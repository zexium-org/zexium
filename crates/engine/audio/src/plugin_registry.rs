use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use zexium_plugin_host::{PluginCatalogEntry, PluginFormat};

static REGISTRY: OnceLock<Mutex<Vec<PluginCatalogEntry>>> = OnceLock::new();
static DISABLED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn registry_lock() -> &'static Mutex<Vec<PluginCatalogEntry>> {
    REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

fn disabled_lock() -> &'static Mutex<HashSet<String>> {
    DISABLED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn dedup_sorted(mut entries: Vec<PluginCatalogEntry>) -> Vec<PluginCatalogEntry> {
    let mut seen = HashSet::new();
    entries.retain(|entry| {
        let key = (entry.format, entry.plugin_id.clone(), entry.path.clone());
        seen.insert(key)
    });
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

fn log_entries(entries: &[PluginCatalogEntry]) {
    for entry in entries {
        eprintln!(
            "{}",
            t!(
                "[Zexium] audioプラグイン登録: %{arg0} (%{arg1}, %{arg2})",
                arg0 = entry.name.clone(),
                arg1 = format!("{:?}", entry.format),
                arg2 = format!("{}", entry.path.display())
            )
        );
    }
}

pub fn init_from_cache(entries: Vec<PluginCatalogEntry>, disabled_ids: &[String]) {
    let entries = dedup_sorted(entries);
    log_entries(&entries);
    *registry_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = entries;
    *disabled_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = disabled_ids.iter().cloned().collect();
}

#[must_use]
pub fn rescan(paths: &[PathBuf], auto_detect_system: bool) -> Vec<PluginCatalogEntry> {
    let mut entries = Vec::new();
    entries.extend(zexium_plugin_host::scan_directories(
        PluginFormat::Vst3,
        paths,
    ));
    entries.extend(zexium_plugin_host::scan_directories(
        PluginFormat::Clap,
        paths,
    ));
    #[cfg(unix)]
    entries.extend(zexium_plugin_host::scan_directories(
        PluginFormat::Lv2,
        paths,
    ));

    if auto_detect_system {
        entries.extend(zexium_plugin_host::catalog(PluginFormat::Vst3));
        entries.extend(zexium_plugin_host::catalog(PluginFormat::Clap));
        #[cfg(unix)]
        entries.extend(zexium_plugin_host::catalog(PluginFormat::Lv2));
    }

    let entries = dedup_sorted(entries);
    log_entries(&entries);
    (*registry_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner))
    .clone_from(&entries);
    entries
}

#[must_use]
pub fn get_all() -> Vec<PluginCatalogEntry> {
    let disabled = disabled_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    registry_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|e| !disabled.contains(&e.plugin_id))
        .cloned()
        .collect()
}

#[must_use]
pub fn find_by_id_or_path(id_or_path: &str) -> Option<PluginCatalogEntry> {
    get_all()
        .into_iter()
        .find(|e| e.plugin_id == id_or_path || e.path.to_string_lossy() == id_or_path)
}

#[must_use]
pub fn default_plugins_dir() -> PathBuf {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return PathBuf::from("audio-plugins");
    };
    exe_dir.join("audio-plugins")
}
