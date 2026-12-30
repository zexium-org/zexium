use crate::builtin::{QuickPaletteExtension, SubtitleImporterExtension};
use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use zexium_sdk::extension::*;

mod c_abi;
mod events;

use c_abi::{CCommonPluginTable, CExtensionAdapter};

pub struct LoadedPlugin {
    pub instance: Box<dyn ExtensionPlugin>,
    pub metadata: ExtensionMetadata,
    pub _lib: Option<Library>,
}

pub struct ExtensionManager {
    plugins: Vec<LoadedPlugin>,
    open_panels: HashMap<String, bool>,
    registered_panels: Vec<(String, PanelDescriptor)>,
    registered_menus: Vec<(String, MenuItemDescriptor)>,
    registered_commands: Vec<(String, CommandDescriptor)>,
    registered_file_drops: Vec<(String, FileDropDescriptor)>,
    registered_script_functions: HashMap<String, (String, ScriptFn)>,
    plugin_storages: HashMap<String, ProjectStorage>,
    pub toasts: Vec<String>,
}

impl ExtensionManager {
    pub fn new() -> Self {
        let mut mgr = Self {
            plugins: Vec::new(),
            open_panels: HashMap::new(),
            registered_panels: Vec::new(),
            registered_menus: Vec::new(),
            registered_commands: Vec::new(),
            registered_file_drops: Vec::new(),
            registered_script_functions: HashMap::new(),
            plugin_storages: HashMap::new(),
            toasts: Vec::new(),
        };

        mgr.register_plugin(Box::new(QuickPaletteExtension::new()), None);
        mgr.register_plugin(Box::new(SubtitleImporterExtension::new()), None);

        mgr
    }

    pub fn register_plugin(&mut self, mut plugin: Box<dyn ExtensionPlugin>, lib: Option<Library>) {
        let meta = plugin.metadata();
        let plugin_id = meta.id.clone();
        let storage = self.plugin_storages.entry(plugin_id.clone()).or_default();

        let mut panels = Vec::new();
        let mut menus = Vec::new();
        let mut commands = Vec::new();
        let mut file_drops = Vec::new();
        let mut script_functions = Vec::new();
        let mut toasts = Vec::new();
        let mut outgoing = Vec::new();

        let mut ctx = ExtensionContext {
            plugin_id: &plugin_id,
            storage,
            edit_session: None,
            registered_panels: &mut panels,
            registered_menus: &mut menus,
            registered_commands: &mut commands,
            registered_file_drops: &mut file_drops,
            registered_script_functions: &mut script_functions,
            toast_messages: &mut toasts,
            outgoing_events: &mut outgoing,
        };

        if let Err(err) = plugin.init(&mut ctx) {
            eprintln!("[Zexium] プラグイン '{}' の初期化失敗: {err}", plugin_id);
            return;
        }

        for p in panels {
            self.open_panels.insert(p.id.clone(), p.default_open);
            self.registered_panels.push((plugin_id.clone(), p));
        }
        for m in menus {
            self.registered_menus.push((plugin_id.clone(), m));
        }
        for c in commands {
            self.registered_commands.push((plugin_id.clone(), c));
        }
        for f in file_drops {
            self.registered_file_drops.push((plugin_id.clone(), f));
        }
        for s in script_functions {
            if let Some((owner, _)) = self.registered_script_functions.get(s.name) {
                eprintln!(
                    "[Zexium] スクリプト関数 '{}' は '{}' により登録済みのため '{}' の登録を拒否",
                    s.name, owner, plugin_id
                );
                continue;
            }
            self.registered_script_functions
                .insert(s.name.to_owned(), (plugin_id.clone(), s.func));
        }

        self.plugins.push(LoadedPlugin {
            instance: plugin,
            metadata: meta,
            _lib: lib,
        });
    }

    pub fn load_native(&mut self, path: &Path) -> Result<(), String> {
        unsafe {
            let lib = Library::new(path).map_err(|e| format!("ライブラリ読み込み失敗: {e}"))?;
            if let Ok(entry) = lib.get::<ExtensionCreateFn>(EXTENSION_ENTRY_SYMBOL) {
                let entry = *entry;
                self.register_plugin(entry(), Some(lib));
                return Ok(());
            }
            let c_entry: Symbol<unsafe extern "C" fn() -> *const CCommonPluginTable> = lib
                .get(b"zexium_c_extension_entry\0")
                .map_err(|e| format!("Rust/C拡張エントリシンボル未検出: {e}"))?;
            let table = c_entry();
            let plugin = CExtensionAdapter::from_table(table)?;
            self.register_plugin(Box::new(plugin), Some(lib));
            Ok(())
        }
    }

    pub fn load_dir(&mut self, dir: &Path) {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext == "so" || ext == "dll" || ext == "dylib" || ext == "aux2");
            if is_ext {
                if let Err(err) = self.load_native(&path) {
                    eprintln!(
                        "[Zexium] ネイティブ拡張 '{}' 読み込み失敗: {err}",
                        path.display()
                    );
                } else {
                    eprintln!("[Zexium] ネイティブ拡張ロード完了: {}", path.display());
                }
            }
        }
    }

    pub fn menus_for_location(&self, location: &MenuLocation) -> Vec<&MenuItemDescriptor> {
        self.registered_menus
            .iter()
            .filter_map(|(_, m)| {
                if &m.location == location {
                    Some(m)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn is_panel_open(&self, panel_id: &str) -> bool {
        self.open_panels.get(panel_id).copied().unwrap_or(false)
    }

    pub fn toggle_panel(&mut self, panel_id: &str) {
        let entry = self.open_panels.entry(panel_id.to_owned()).or_insert(false);
        *entry = !*entry;
    }

    #[allow(dead_code)]
    pub fn set_panel_open(&mut self, panel_id: &str, open: bool) {
        self.open_panels.insert(panel_id.to_owned(), open);
    }

    pub fn registered_panels(&self) -> &[(String, PanelDescriptor)] {
        &self.registered_panels
    }

    /// スクリプト(Lua)側から呼び出し可能な登録関数を実行する。
    /// `name`未登録時は`Err`を返す。呼び出し自体の橋渡し(引数/戻り値の型変換)は
    /// crates/lua-runtime側でこの関数をラップして行う。
    pub fn call_script_function(
        &self,
        name: &str,
        args: &ScriptArgs,
    ) -> Result<Vec<ScriptValue>, String> {
        match self.registered_script_functions.get(name) {
            Some((_, func)) => func(args),
            None => Err(format!("未登録のスクリプト関数: {name}")),
        }
    }

    pub fn execute_command(
        &mut self,
        command_id: &str,
        mut edit_session: Option<&mut dyn EditSession>,
    ) -> Result<(), String> {
        let panel_to_toggle = self.registered_panels.iter().find_map(|(_, panel)| {
            if command_id == format!("{}.toggle", panel.id) || command_id == panel.id {
                Some(panel.id.clone())
            } else {
                None
            }
        });
        if let Some(id) = panel_to_toggle {
            self.toggle_panel(&id);
            return Ok(());
        }

        let mut executed = false;

        for plugin in &mut self.plugins {
            let plugin_id = plugin.metadata.id.clone();
            let storage = self.plugin_storages.entry(plugin_id.clone()).or_default();
            let mut panels = Vec::new();
            let mut menus = Vec::new();
            let mut commands = Vec::new();
            let mut file_drops = Vec::new();
            let mut script_functions = Vec::new();
            let mut toasts = Vec::new();
            let mut outgoing = Vec::new();

            let mut ctx = ExtensionContext {
                plugin_id: &plugin_id,
                storage,
                edit_session: match &mut edit_session {
                    Some(s) => Some(&mut **s),
                    None => None,
                },
                registered_panels: &mut panels,
                registered_menus: &mut menus,
                registered_commands: &mut commands,
                registered_file_drops: &mut file_drops,
                registered_script_functions: &mut script_functions,
                toast_messages: &mut toasts,
                outgoing_events: &mut outgoing,
            };

            if plugin.instance.on_command(command_id, &mut ctx).is_ok() {
                executed = true;
            }
            self.toasts.extend(toasts);
        }

        if executed {
            Ok(())
        } else {
            Err(format!("未知のコマンド: {command_id}"))
        }
    }
}

pub fn global_extension_manager() -> &'static Mutex<ExtensionManager> {
    static MGR: OnceLock<Mutex<ExtensionManager>> = OnceLock::new();
    MGR.get_or_init(|| Mutex::new(ExtensionManager::new()))
}

pub fn default_extensions_dir() -> PathBuf {
    PathBuf::from("plugins")
}
