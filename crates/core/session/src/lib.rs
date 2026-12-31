//! 編集セッション。GUIとMCPは`Workspace::apply`のみで状態を変更する。

mod command;
mod export;
mod history;
mod playback;
mod presets;
mod preview;
mod project;
mod projects;
mod property;
mod session;
mod settings;
#[cfg(test)]
mod tests;
mod timeline;
mod track;

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use serde_json::{Value, json};
use zexium_actions::{AnyAction, ExportSettings};
use zexium_ecs::resources::SystemSettingsResource;
use zexium_foundation::document::ObjectDoc;
use zexium_project::export::RenderQueue;
use zexium_schema::KeymapResource;

use export::ExportProgress;
use playback::Playback;
use presets::Presets;
pub use project::{Project, load_world};
pub use projects::Projects;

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
    projects: Projects,
    active: usize,
    clipboard: Vec<ObjectDoc>,
    exports: RenderQueue,
    export_progress: ExportProgress,
    settings: SystemSettingsResource,
    keymap: KeymapResource,
    presets: Presets,
    ripple: bool,
    playing: bool,
    playback: Playback,
    panel: Panel,
    quit_requested: bool,
}

impl Workspace {
    /// プロジェクトと設定の保存先。
    #[must_use]
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }

    /// `data_dir`配下の`projects/`と`settings/`を保存先とする。
    #[must_use]
    pub fn new(data_dir: PathBuf) -> Self {
        let settings = settings::load_system_settings(&data_dir);
        let keymap = settings::load_keymap(&data_dir);
        let presets = Presets::load(data_dir.join("settings"));
        Self {
            projects: Projects::new(Project::untitled(None, &settings)),
            data_dir,
            active: 0,
            clipboard: Vec::new(),
            exports: RenderQueue::new(),
            export_progress: ExportProgress::default(),
            settings,
            keymap,
            presets,
            ripple: false,
            playing: false,
            playback: Playback::new(),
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

    /// 再生中なら`now`まで再生を進める。末尾で停止する。
    pub fn tick(&mut self, now: Instant) {
        if self.playing {
            self.playing = self
                .playback
                .advance(self.projects.at_mut(self.active), now);
            if !self.playing {
                self.playback.stop();
            }
        }
    }

    #[must_use]
    pub const fn projects(&self) -> &Projects {
        &self.projects
    }

    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active
    }

    #[must_use]
    pub const fn settings(&self) -> &SystemSettingsResource {
        &self.settings
    }

    #[must_use]
    pub const fn keymap(&self) -> &KeymapResource {
        &self.keymap
    }

    /// エフェクト`effect_id`の保存済みプリセット名。
    pub fn effect_presets(&self, effect_id: &str) -> impl Iterator<Item = &str> {
        self.presets.effect_names(effect_id)
    }

    /// 曲線のプリセット名と JSON。
    pub fn curve_presets(&self) -> impl Iterator<Item = (&str, &str)> {
        self.presets.curves()
    }

    /// 書き出しのプリセット名と値。
    pub fn export_presets(&self) -> impl Iterator<Item = (&str, ExportSettings)> {
        self.presets.exports()
    }

    #[must_use]
    pub const fn panel(&self) -> Panel {
        self.panel
    }

    #[must_use]
    pub const fn ripple(&self) -> bool {
        self.ripple
    }

    #[must_use]
    pub const fn speed_percent(&self) -> i32 {
        self.playback.speed_percent()
    }

    #[must_use]
    pub const fn can_paste(&self) -> bool {
        !self.clipboard.is_empty()
    }

    #[must_use]
    pub fn active(&self) -> &Project {
        self.projects.at(self.active)
    }

    fn active_mut(&mut self) -> &mut Project {
        self.projects.at_mut(self.active)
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
                .map(|effect| effect.id.clone())
                .collect::<Vec<_>>(),
        })
    }
}

/// オブジェクト・エフェクト・デコーダ・イージングを登録する。`Workspace`生成前に1回呼ぶ。
pub fn load_plugins() {
    zexium_objects::load_all(&zexium_objects::default_objects_dir());
    zexium_effects::load_all(&zexium_effects::default_effects_dir());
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
