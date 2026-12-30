use arc_swap::ArcSwap;
use libloading::{Library, Symbol};
use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};
use zexium_object_api::{ENTRY_SYMBOL, EntryFn, ObjectVTable};
use zexium_shared_abi::PluginError;

pub struct ObjectPlugin {
    pub stable_id: String,
    pub name: String,
    pub kind_id: u32,
    pub vtable: &'static ObjectVTable,
    _lib: Option<Library>,
}

impl ObjectPlugin {
    /// # Errors
    ///
    /// プラグインが返した 0 以外の終了コード。
    pub fn setup_accelerator(
        &self,
        handle: &zexium_object_api::AcceleratorHandleV2,
    ) -> Result<(), u32> {
        if let Some(f) = self.vtable.setup_accelerator {
            let res = unsafe { f(std::ptr::from_ref(handle)) };
            if res == 0 { Ok(()) } else { Err(res) }
        } else {
            Ok(())
        }
    }
}

pub fn broadcast_setup_accelerator(handle: &zexium_object_api::AcceleratorHandleV2) {
    let plugins = registry();
    for plugin in plugins.iter() {
        if let Err(code) = plugin.setup_accelerator(handle) {
            eprintln!(
                "[Zexium] オブジェクトプラグイン '{}' のsetup_accelerator失敗: code={code}",
                plugin.stable_id
            );
        }
    }
}

fn registry_swap() -> &'static ArcSwap<Vec<Arc<ObjectPlugin>>> {
    static SWAP: OnceLock<ArcSwap<Vec<Arc<ObjectPlugin>>>> = OnceLock::new();
    SWAP.get_or_init(|| ArcSwap::new(Arc::new(Vec::new())))
}

fn kind_id_table() -> &'static Mutex<(HashMap<String, u32>, u32)> {
    static TABLE: OnceLock<Mutex<(HashMap<String, u32>, u32)>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new((HashMap::new(), 0)))
}

#[must_use]
pub fn ensure_kind_id(stable_id: &str) -> u32 {
    assign_kind_id(stable_id)
}

fn assign_kind_id(stable_id: &str) -> u32 {
    let mut guard = kind_id_table()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(existing) = guard.0.get(stable_id) {
        return *existing;
    }
    let next = guard.1;
    guard.1 = next.saturating_add(1);
    guard.0.insert(stable_id.to_owned(), next);
    next
}

#[must_use]
pub fn register_static(stable_id: &str, name: &str, vtable: &'static ObjectVTable) -> u32 {
    let kind_id = assign_kind_id(stable_id);
    let plugin = Arc::new(ObjectPlugin {
        stable_id: stable_id.to_owned(),
        name: name.to_owned(),
        kind_id,
        vtable,
        _lib: None,
    });
    // 並行する登録で互いの結果を失わないよう、比較交換で差し替える。
    registry_swap().rcu(|current| {
        let mut next = (**current).clone();
        if let Some(slot) = next.iter_mut().find(|p| p.stable_id == stable_id) {
            *slot = Arc::clone(&plugin);
        } else {
            next.push(Arc::clone(&plugin));
            next.sort_by(|a, b| a.stable_id.cmp(&b.stable_id));
        }
        next
    });
    kind_id
}

pub fn load_all(objects_dir: &Path) {
    let entries = match std::fs::read_dir(objects_dir) {
        Ok(e) => e,
        Err(err) => {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] objects/ 読み込み失敗: %{arg0}",
                    arg0 = format!("{}", err)
                )
            );
            return;
        }
    };
    let candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_dylib(p))
        .collect();

    let mut plugins: Vec<ObjectPlugin> = candidates
        .iter()
        .filter_map(|path| match load_one(path) {
            Ok(p) => Some(p),
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] プラグイン読み込み失敗 %{arg0}: %{arg1}",
                        arg1 = format!("{}", err)
                    )
                );
                None
            }
        })
        .collect();

    plugins.sort_by(|a, b| a.stable_id.cmp(&b.stable_id));
    for plugin in &mut plugins {
        let kind_id = assign_kind_id(&plugin.stable_id);
        plugin.kind_id = kind_id;
        eprintln!(
            "{}",
            t!(
                "[Zexium] プラグイン登録: %{arg0} (%{arg1}, kind_id=%{arg2})",
                arg0 = plugin.stable_id.clone(),
                arg1 = plugin.name.clone(),
                arg2 = format!("{}", kind_id)
            )
        );
    }
    registry_swap().store(Arc::new(plugins.into_iter().map(Arc::new).collect()));
}

#[must_use]
pub fn registry() -> Arc<Vec<Arc<ObjectPlugin>>> {
    registry_swap().load_full()
}

#[must_use]
pub fn by_kind_id(kind_id: u32) -> Option<Arc<ObjectPlugin>> {
    registry().iter().find(|p| p.kind_id == kind_id).cloned()
}

#[must_use]
pub fn by_stable_id(stable_id: &str) -> Option<Arc<ObjectPlugin>> {
    registry()
        .iter()
        .find(|p| p.stable_id == stable_id)
        .cloned()
}

pub const UNRESOLVED_KIND_ID: u32 = u32::MAX;

/// # Errors
///
/// ライブラリを読み込めないか、同じ ID の登録が無い場合。
pub fn reload_one(path: &Path) -> Result<(), PluginError> {
    let mut new_plugin = load_one(path)?;
    let mut next = registry_swap().load_full().as_ref().clone();
    let Some(slot) = next
        .iter_mut()
        .find(|p| p.stable_id == new_plugin.stable_id)
    else {
        return Err(PluginError::Load(format!(
            "既存プラグイン未検出、新規追加は対象外: {}",
            new_plugin.stable_id
        )));
    };
    let kind_id = slot.kind_id;
    new_plugin.kind_id = kind_id;
    let stable_id = new_plugin.stable_id.clone();
    *slot = Arc::new(new_plugin);
    registry_swap().store(Arc::new(next));
    eprintln!(
        "{}",
        t!(
            "[Zexium] プラグイン再ロード完了: %{arg0} (kind_id=%{arg1})",
            arg0 = stable_id.clone(),
            arg1 = format!("{}", kind_id)
        )
    );
    Ok(())
}

#[must_use]
pub fn default_objects_dir() -> PathBuf {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return PathBuf::from("objects");
    };

    #[cfg(target_os = "macos")]
    {
        let resources_dir = exe_dir.join("../Resources/objects");
        if resources_dir.is_dir() {
            return resources_dir;
        }
    }

    exe_dir.join("objects")
}

fn load_one(path: &Path) -> Result<ObjectPlugin, PluginError> {
    zexium_infra::localization::load_plugin_catalog(path);
    let lib = unsafe { Library::new(path) }.map_err(|e| PluginError::Load(e.to_string()))?;
    let entry: Symbol<EntryFn> = unsafe { lib.get(ENTRY_SYMBOL) }
        .map_err(|_| PluginError::Load("ABI v2エントリが無いため拒否".to_owned()))?;
    let vtable: &'static ObjectVTable = unsafe { &*entry() };
    let meta = unsafe { &*((vtable.meta)()) };
    let stable_id = unsafe { meta.stable_id.try_as_str() }
        .ok_or(PluginError::InvalidField("meta.stable_id"))?
        .to_owned();
    let name = unsafe { meta.name.try_as_str() }
        .ok_or(PluginError::InvalidField("meta.name"))?
        .to_owned();
    Ok(ObjectPlugin {
        stable_id,
        name,
        kind_id: 0,
        vtable,
        _lib: Some(lib),
    })
}

fn is_dylib(path: &Path) -> bool {
    matches!(
        path.extension().and_then(OsStr::to_str),
        Some("so" | "dylib" | "dll")
    )
}
