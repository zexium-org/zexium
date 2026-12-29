//! 編集セッション。GUIとMCPは`Workspace::apply`のみで状態を変更する。

mod command;
mod preview;
mod project;
mod property;
mod session;
mod settings;
#[cfg(test)]
mod tests;
mod timeline;
mod track;

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Value, json};
use zexium_actions::AnyAction;
use zexium_ecs::resources::SystemSettingsResource;
use zexium_foundation::document::ObjectDoc;
use zexium_project::export::RenderQueue;
use zexium_schema::KeymapResource;

pub use project::Project;

/// 表示中の画面。ダイアログを伴うコマンドは対象画面の切替のみを行う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Timeline,
    Properties,
    Preview,
    SystemSettings,
    ProjectSettings,
    SceneSettings,
    Keybindings,
    OpenProject,
    SaveProjectAs,
    Export,
}

/// 全プロジェクトと共有状態。`projects`は常に1件以上、`active`は常に範囲内。
pub struct Workspace {
    data_dir: PathBuf,
    projects: Vec<Project>,
    active: usize,
    clipboard: Vec<ObjectDoc>,
    exports: RenderQueue,
    settings: SystemSettingsResource,
    keymap: KeymapResource,
    ripple: bool,
    playing: bool,
    panel: Panel,
    quit_requested: bool,
}

impl Workspace {
    /// `data_dir`配下の`projects/`と`settings/`を保存先とする。
    #[must_use]
    pub fn new(data_dir: PathBuf) -> Self {
        let settings = settings::load_system_settings(&data_dir);
        let keymap = settings::load_keymap(&data_dir);
        Self {
            projects: vec![Project::untitled(None, &settings)],
            data_dir,
            active: 0,
            clipboard: Vec::new(),
            exports: RenderQueue::new(),
            settings,
            keymap,
            ripple: false,
            playing: false,
            panel: Panel::Timeline,
            quit_requested: false,
        }
    }

    /// 実行ファイルと同じ場所を保存先とする。
    #[must_use]
    pub fn beside_executable() -> Self {
        let projects = zexium_project::projects_dir();
        Self::new(projects.parent().map_or_else(PathBuf::new, PathBuf::from))
    }

    /// Actionを適用し、状態要約を返す。失敗時は状態を変更しない。
    ///
    /// # Errors
    /// 対象が存在しない、値が範囲外、または入出力に失敗した場合。
    pub fn apply(&mut self, action: AnyAction) -> Result<Value, String> {
        match action {
            AnyAction::Command(a) => self.command(a),
            AnyAction::Timeline(a) => self.timeline(a),
            AnyAction::Property(a) => self.property(a),
            AnyAction::Preview(a) => self.preview(a),
            AnyAction::Settings(a) => self.change_settings(a),
            AnyAction::Session(a) => self.session(a),
        }?;
        self.active_mut().autosave_if_due();
        Ok(self.summary())
    }

    #[must_use]
    pub fn active(&self) -> &Project {
        &self.projects[self.active]
    }

    fn active_mut(&mut self) -> &mut Project {
        &mut self.projects[self.active]
    }

    #[must_use]
    pub const fn playing(&self) -> bool {
        self.playing
    }

    #[must_use]
    pub const fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    #[must_use]
    pub fn summary(&self) -> Value {
        let project = self.active();
        json!({
            "projects": self.projects.len(),
            "active_project": self.active,
            "project_name": project.name(),
            "scenes": project.world().scenes().len(),
            "objects": project.world().get_timeline_objects().len(),
            "clipboard": self.clipboard.len(),
            "export_queue": self.exports.pending_count(),
            "playhead": project.world().current_frame(),
            "playing": self.playing,
            "selection": project.selection(),
            "dirty": project.dirty(),
        })
    }

    /// 全状態。`object_kinds`の添字が`AddObject`の`kind`に対応する。
    #[must_use]
    pub fn describe(&self) -> Value {
        json!({
            "projects": self.projects.iter().map(Project::describe).collect::<Vec<_>>(),
            "active_project": self.active,
            "clipboard": self.clipboard.len(),
            "export": {
                "pending": self.exports.pending_count(),
                "state": format!("{:?}", self.exports.state()),
            },
            "system_settings": zexium_schema::SystemSettings::from(&self.settings),
            "keymap": self.keymap,
            "ripple": self.ripple,
            "playing": self.playing,
            "panel": self.panel,
            "quit_requested": self.quit_requested,
            "object_kinds": zexium_objects::registry()
                .iter()
                .map(|plugin| plugin.stable_id.clone())
                .collect::<Vec<_>>(),
            "effect_ids": zexium_effects::loader::registry()
                .iter()
                .map(|effect| effect.id().to_owned())
                .collect::<Vec<_>>(),
        })
    }
}

/// オブジェクト・エフェクト・デコーダ・イージングを登録する。`Workspace`生成前に1回呼ぶ。
pub fn load_plugins() {
    zexium_objects::load_all(&zexium_objects::default_objects_dir());
    zexium_effects::load_all(
        &zexium_effects::default_effects_dir(),
        &zexium_effects::default_effects_lua_dir(),
    );
    zexium_media_runtime::loader::load_all(&zexium_media_runtime::loader::default_decoders_dir());
    zexium_easings::loader::load_all(&zexium_easings::loader::default_easings_dir());
}

/// 登録済みプラグインの`AddObject`用`kind`。
#[must_use]
pub fn object_kind(stable_id: &str) -> Option<i32> {
    zexium_objects::registry()
        .iter()
        .position(|plugin| plugin.stable_id == stable_id)
        .and_then(|index| i32::try_from(index).ok())
}
