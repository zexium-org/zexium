//! 拡張の登録と呼び出し。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use libloading::Library;
use zexium_sdk::extension::{
    CommandDescriptor, EXTENSION_ENTRY_SYMBOL, EditSession, ExtensionContext, ExtensionCreateFn,
    ExtensionEvent, ExtensionPlugin, FileDropDescriptor, MenuItemDescriptor, MenuLocation,
    OverlayShape, PanelDescriptor, PreviewOverlayContext, ProjectStorage, Rect,
    TimelineOverlayContext,
};
use zexium_session::Workspace;

use crate::builtin::{QuickPalette, SubtitleImporter};
use crate::c_abi::CExtension;
use crate::edit::Session;

mod observe;
#[cfg(test)]
mod tests;

#[derive(Default)]
struct Registration {
    panels: Vec<PanelDescriptor>,
    menus: Vec<MenuItemDescriptor>,
    commands: Vec<CommandDescriptor>,
    file_drops: Vec<FileDropDescriptor>,
}

/// 呼び出し中に拡張が積んだ出力。
#[derive(Default)]
struct Output {
    toasts: Vec<String>,
    events: Vec<ExtensionEvent>,
}

struct Loaded {
    id: String,
    registration: Registration,
    // `plugin` のコードは `_lib` にあるため、先に宣言して先に破棄する。
    plugin: Box<dyn ExtensionPlugin>,
    _lib: Option<Library>,
}

impl Loaded {
    fn call<R>(
        &mut self,
        storage: &mut HashMap<String, ProjectStorage>,
        session: Option<&mut dyn EditSession>,
        output: &mut Output,
        f: impl FnOnce(&mut dyn ExtensionPlugin, &mut ExtensionContext) -> R,
    ) -> R {
        let mut context = ExtensionContext {
            plugin_id: &self.id,
            storage: storage.entry(self.id.clone()).or_default(),
            edit_session: session,
            registered_panels: &mut self.registration.panels,
            registered_menus: &mut self.registration.menus,
            registered_commands: &mut self.registration.commands,
            registered_file_drops: &mut self.registration.file_drops,
            toast_messages: &mut output.toasts,
            outgoing_events: &mut output.events,
        };
        f(self.plugin.as_mut(), &mut context)
    }

    fn handles(&self, command_id: &str) -> bool {
        let registration = &self.registration;
        registration.commands.iter().any(|c| c.id == command_id)
            || registration
                .menus
                .iter()
                .any(|m| m.command_id == command_id)
    }
}

/// 表示中のパネル。
pub struct Panel<'a> {
    pub id: &'a str,
    pub title: &'a str,
    /// コマンド id と、そのボタン名。
    pub buttons: Vec<(&'a str, &'a str)>,
}

#[derive(Default)]
pub struct Extensions {
    plugins: Vec<Loaded>,
    /// 表示中のプロジェクトの保存領域。
    storage: HashMap<String, ProjectStorage>,
    observed: observe::Observed,
    open_panels: HashSet<String>,
    output: Output,
}

impl Extensions {
    /// 組み込みの拡張と `dir` の共有ライブラリを読み込む。
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let mut extensions = Self::default();
        extensions.register(Box::new(QuickPalette), None);
        extensions.register(Box::new(SubtitleImporter), None);
        for path in std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|e| e == std::env::consts::DLL_EXTENSION)
            })
        {
            if let Err(err) = extensions.load_library(&path) {
                eprintln!("[Zexium] 拡張 '{}' 読み込み失敗: {err}", path.display());
            }
        }
        extensions
    }

    fn load_library(&mut self, path: &Path) -> Result<(), String> {
        // Safety: 拡張フォルダの共有ライブラリを読み込む。初期化処理は拡張の責任とする。
        let lib = unsafe { Library::new(path) }.map_err(|e| e.to_string())?;
        // Safety: シンボルの型は SDK の `export_extension!` が定める。
        let plugin = match unsafe { lib.get::<ExtensionCreateFn>(EXTENSION_ENTRY_SYMBOL) } {
            // 返る値は `lib` より先に破棄する。
            Ok(entry) => entry(),
            // Safety: `lib` は `plugin` より長く保持する。
            Err(_) => Box::new(unsafe { CExtension::load(&lib) }?),
        };
        self.register(plugin, Some(lib));
        Ok(())
    }

    fn register(&mut self, plugin: Box<dyn ExtensionPlugin>, lib: Option<Library>) {
        let mut loaded = Loaded {
            id: plugin.metadata().id,
            registration: Registration::default(),
            plugin,
            _lib: lib,
        };
        match loaded.call(&mut self.storage, None, &mut self.output, |p, c| p.init(c)) {
            Ok(()) => self.plugins.push(loaded),
            Err(err) => eprintln!("[Zexium] 拡張 '{}' の初期化失敗: {err}", loaded.id),
        }
    }

    /// `command_id` を登録した拡張で実行する。
    ///
    /// # Errors
    /// 登録した拡張が無い場合と、拡張が失敗を返した場合。
    pub fn run(&mut self, workspace: &mut Workspace, command_id: &str) -> Result<(), String> {
        let loaded = self
            .plugins
            .iter_mut()
            .find(|loaded| loaded.handles(command_id))
            .ok_or_else(|| format!("未知のコマンド: {command_id}"))?;
        let mut session = Session::new(workspace);
        loaded.call(
            &mut self.storage,
            Some(&mut session),
            &mut self.output,
            |p, c| p.on_command(command_id, c),
        )
    }

    /// 拡張子を登録した拡張へファイルを渡す。引き受けた拡張があれば `true`。
    pub fn drop_file(
        &mut self,
        workspace: &mut Workspace,
        path: &Path,
        layer: i32,
        frame: i32,
    ) -> bool {
        let Some(extension) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        let text = path.to_string_lossy();
        let handled = self.plugins.iter_mut().any(|loaded| {
            let accepts = loaded.registration.file_drops.iter().any(|drop| {
                drop.file_extensions
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(extension))
            });
            accepts && {
                let mut session = Session::new(workspace);
                loaded.call(
                    &mut self.storage,
                    Some(&mut session),
                    &mut self.output,
                    |p, c| p.on_file_drop(&text, layer, frame, c),
                )
            }
        });
        if handled {
            self.output.events.push(ExtensionEvent::FileDropped {
                path: text.into_owned(),
                layer,
                frame,
            });
        }
        handled
    }

    fn broadcast(&mut self, workspace: &mut Workspace, event: &ExtensionEvent) {
        for loaded in &mut self.plugins {
            let mut session = Session::new(workspace);
            loaded.call(
                &mut self.storage,
                Some(&mut session),
                &mut self.output,
                |p, c| p.on_event(event, c),
            );
        }
    }

    pub fn draw_preview(&mut self, overlay: &mut PreviewOverlayContext) {
        for loaded in &mut self.plugins {
            loaded.call(&mut self.storage, None, &mut self.output, |p, c| {
                p.draw_preview_overlay(overlay, c);
            });
        }
    }

    pub fn draw_timeline(&mut self, overlay: &mut TimelineOverlayContext) {
        for loaded in &mut self.plugins {
            loaded.call(&mut self.storage, None, &mut self.output, |p, c| {
                p.draw_timeline_overlay(overlay, c);
            });
        }
    }

    /// プレビューの `viewport` に重ねる図形。
    pub fn preview_shapes(&mut self, workspace: &Workspace, viewport: Rect) -> Vec<OverlayShape> {
        let project = workspace.active();
        let world = project.world();
        let format = world.get_project();
        let selection = project.selection();
        let mut overlay = PreviewOverlayContext {
            viewport_rect: viewport,
            scene_resolution: [format.width, format.height],
            current_frame: world.current_frame(),
            fps: format.fps,
            is_playing: workspace.playing(),
            selected_object_ids: &selection,
            shapes: Vec::new(),
        };
        self.draw_preview(&mut overlay);
        overlay.shapes
    }

    pub fn menus<'a>(
        &'a self,
        location: &'a MenuLocation,
    ) -> impl Iterator<Item = &'a MenuItemDescriptor> {
        self.plugins
            .iter()
            .flat_map(|loaded| &loaded.registration.menus)
            .filter(move |item| item.location == *location)
    }

    /// 拡張が追加するメニューバーの区分。
    #[must_use]
    pub fn custom_menus(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .plugins
            .iter()
            .flat_map(|loaded| &loaded.registration.menus)
            .filter_map(|item| match &item.location {
                MenuLocation::MenuBar(zexium_sdk::extension::MenuBarSection::Custom(name)) => {
                    Some(name.as_str())
                }
                _ => None,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// 読み込み先の名前と拡張子。
    pub fn importers(&self) -> impl Iterator<Item = &FileDropDescriptor> {
        self.plugins
            .iter()
            .flat_map(|loaded| &loaded.registration.file_drops)
    }

    /// コマンド id と既定のショートカット。
    pub fn shortcuts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.plugins
            .iter()
            .flat_map(|loaded| &loaded.registration.commands)
            .filter_map(|c| Some((c.id.as_str(), c.default_shortcut.as_deref()?)))
    }

    /// パネルの id、題名、表示中か。
    pub fn panel_toggles(&self) -> impl Iterator<Item = (&str, &str, bool)> {
        self.plugins
            .iter()
            .flat_map(|loaded| &loaded.registration.panels)
            .map(|panel| {
                let open = self.open_panels.contains(&panel.id);
                (panel.id.as_str(), panel.title.as_str(), open)
            })
    }

    pub fn toggle_panel(&mut self, id: &str) {
        if !self.open_panels.remove(id) {
            self.open_panels.insert(id.to_owned());
        }
    }

    #[must_use]
    pub fn open_panels(&self) -> Vec<Panel<'_>> {
        self.plugins
            .iter()
            .flat_map(|loaded| {
                let commands = &loaded.registration.commands;
                loaded
                    .registration
                    .panels
                    .iter()
                    .filter(|panel| self.open_panels.contains(&panel.id))
                    .map(|panel| Panel {
                        id: &panel.id,
                        title: &panel.title,
                        buttons: panel
                            .command_ids
                            .iter()
                            .filter_map(|id| commands.iter().find(|c| c.id == *id))
                            .map(|c| (c.id.as_str(), c.name.as_str()))
                            .collect(),
                    })
            })
            .collect()
    }

    /// 拡張が求めた通知を取り出す。
    pub fn take_toasts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output.toasts)
    }
}

impl Drop for Extensions {
    fn drop(&mut self) {
        for loaded in &mut self.plugins {
            loaded.call(&mut self.storage, None, &mut self.output, |p, c| {
                p.shutdown(c);
            });
        }
    }
}
