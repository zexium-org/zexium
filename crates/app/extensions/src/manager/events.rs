//! 拡張へのイベント配送と状態の保存。

use super::ExtensionManager;
use std::path::Path;
use zexium_sdk::extension::{
    EditSession, ExtensionContext, ExtensionEvent, PanelDescriptor, PreviewOverlayContext,
    TimelineOverlayContext,
};

impl ExtensionManager {
    pub fn dispatch_event(
        &mut self,
        event: &ExtensionEvent,
        mut edit_session: Option<&mut dyn EditSession>,
    ) {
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

            plugin.instance.on_event(event, &mut ctx);
            self.toasts.extend(toasts);
        }
    }

    /// 登録済みパネル一覧。表示構築はホスト（contixion）側の責務で、
    /// 拡張への操作はコマンド（`execute_command`）経由で渡す。
    #[must_use]
    pub fn panels(&self) -> &[(String, PanelDescriptor)] {
        &self.registered_panels
    }

    pub fn preview_overlay(
        &mut self,
        overlay: &mut PreviewOverlayContext,
        mut edit_session: Option<&mut dyn EditSession>,
    ) {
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

            let mut ext_ctx = ExtensionContext {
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

            plugin.instance.draw_preview_overlay(overlay, &mut ext_ctx);
            self.toasts.extend(toasts);
        }
    }

    pub fn timeline_overlay(
        &mut self,
        overlay: &mut TimelineOverlayContext,
        mut edit_session: Option<&mut dyn EditSession>,
    ) {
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

            let mut ext_ctx = ExtensionContext {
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

            plugin.instance.draw_timeline_overlay(overlay, &mut ext_ctx);
            self.toasts.extend(toasts);
        }
    }

    pub fn handle_file_drop(
        &mut self,
        path: &str,
        layer: i32,
        frame: i32,
        mut edit_session: Option<&mut dyn EditSession>,
    ) -> bool {
        let p = Path::new(path);
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        for (plugin_id, drop_desc) in &self.registered_file_drops {
            if drop_desc
                .file_extensions
                .iter()
                .any(|e| e.eq_ignore_ascii_case(&ext))
            {
                if let Some(plugin) = self
                    .plugins
                    .iter_mut()
                    .find(|p| &p.metadata.id == plugin_id)
                {
                    let storage = self.plugin_storages.entry(plugin_id.clone()).or_default();
                    let mut panels = Vec::new();
                    let mut menus = Vec::new();
                    let mut commands = Vec::new();
                    let mut file_drops = Vec::new();
                    let mut script_functions = Vec::new();
                    let mut toasts = Vec::new();
                    let mut outgoing = Vec::new();

                    let mut ext_ctx = ExtensionContext {
                        plugin_id,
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

                    if plugin
                        .instance
                        .on_file_drop(path, layer, frame, &mut ext_ctx)
                    {
                        self.toasts.extend(toasts);
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn save_project_storage(&self, project_dir: &Path) {
        let path = project_dir.join("extensions.json");
        if let Ok(json) = serde_json::to_string_pretty(&self.plugin_storages) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn load_project_storage(&mut self, project_dir: &Path) {
        let path = project_dir.join("extensions.json");
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(path) {
                if let Ok(storages) = serde_json::from_str(&content) {
                    self.plugin_storages = storages;
                }
            }
        }
    }
}
