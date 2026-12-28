//! GUI無し状態。Action全種のReducerを実装し、MCPから全操作を通す。
//!
//! 実ECS/描画には依存しない軽量モデルで、段4の「モジュール化の証明」
//! （GUI無しで全操作可能）を担う。実プロジェクトへの接続は段5以降で
//! この境界の内側を差し替える。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zexium_actions::{
    AnyAction, PreviewReducer, PropertyReducer, Reducer, SessionReducer, SettingsReducer,
    TimelineReducer,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ObjectState {
    pub id: usize,
    pub kind: i32,
    pub layer: i32,
    pub start_frame: i32,
    pub end_frame: i32,
    pub props: BTreeMap<String, Value>,
    pub effects: Vec<Value>,
    pub audio_plugins: Vec<Value>,
    pub keyframes: BTreeMap<String, Vec<(i32, f32)>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneState {
    pub id: i32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub objects: Vec<ObjectState>,
}

impl SceneState {
    pub(super) fn new(id: i32, name: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            width: 1920,
            height: 1080,
            fps: 30,
            objects: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectState {
    pub name: String,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
    pub scenes: Vec<SceneState>,
    pub active_scene: i32,
    pub dirty: bool,
    pub saved_count: usize,
}

impl ProjectState {
    pub(super) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            fps: 30,
            width: 1920,
            height: 1080,
            audio_sample_rate: 48000,
            audio_channels: 2,
            scenes: vec![SceneState::new(0, "Scene 1")],
            active_scene: 0,
            dirty: false,
            saved_count: 0,
        }
    }

    pub(super) fn scene_mut(&mut self) -> &mut SceneState {
        let id = self.active_scene;
        if !self.scenes.iter().any(|s| s.id == id) {
            self.scenes.push(SceneState::new(id, "Scene"));
        }
        self.scenes.iter_mut().find(|s| s.id == id).unwrap()
    }
}

/// GUI無しで全Actionを受ける状態。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeadlessState {
    pub projects: Vec<ProjectState>,
    pub active_project: usize,
    pub clipboard: Vec<String>,
    pub export_queue: Vec<Value>,
    pub system_settings: BTreeMap<String, Value>,
    pub keybindings: BTreeMap<String, Value>,
    pub playhead: i32,
    pub playing: bool,
    pub ripple: bool,
    pub zoom: f32,
    pub selected_layer: i32,
    pub selection: BTreeSet<usize>,
    pub selection_range: Option<(i32, i32)>,
    pub layer_visible: BTreeMap<i32, bool>,
    pub layer_locked: BTreeMap<i32, bool>,
    pub visible_panel: String,
    pub quit_requested: bool,
    pub next_object_id: usize,
    #[serde(skip)]
    pub(super) undo_stack: Vec<String>,
    #[serde(skip)]
    pub(super) redo_stack: Vec<String>,
}

impl Default for HeadlessState {
    fn default() -> Self {
        Self {
            projects: vec![ProjectState::new("Untitled")],
            active_project: 0,
            clipboard: Vec::new(),
            export_queue: Vec::new(),
            system_settings: BTreeMap::new(),
            keybindings: BTreeMap::new(),
            playhead: 0,
            playing: false,
            ripple: false,
            zoom: 1.0,
            selected_layer: 0,
            selection: BTreeSet::new(),
            selection_range: None,
            layer_visible: BTreeMap::new(),
            layer_locked: BTreeMap::new(),
            visible_panel: "timeline".to_owned(),
            quit_requested: false,
            next_object_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }
}

impl HeadlessState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn project_mut(&mut self) -> &mut ProjectState {
        if self.projects.is_empty() {
            self.projects.push(ProjectState::new("Untitled"));
            self.active_project = 0;
        }
        let i = self.active_project.min(self.projects.len() - 1);
        &mut self.projects[i]
    }

    pub(super) fn snapshot(&mut self) {
        if let Ok(json) = serde_json::to_string(&self.projects) {
            self.undo_stack.push(json);
            self.redo_stack.clear();
        }
    }

    pub(super) fn object_mut(&mut self, id: usize) -> Option<&mut ObjectState> {
        self.project_mut()
            .scene_mut()
            .objects
            .iter_mut()
            .find(|o| o.id == id)
    }

    pub(super) fn set_prop(&mut self, id: usize, key: &str, value: Value) {
        if let Some(o) = self.object_mut(id) {
            o.props.insert(key.to_owned(), value);
        }
        self.project_mut().dirty = true;
    }

    /// AnyActionを適用し、状態要約を返す。
    pub fn apply(&mut self, action: AnyAction) -> Value {
        match action {
            AnyAction::Command(a) => self.reduce(a),
            AnyAction::Timeline(a) => self.reduce_timeline(a),
            AnyAction::Property(a) => self.reduce_property(a),
            AnyAction::Preview(a) => self.reduce_preview(a),
            AnyAction::Settings(a) => self.reduce_settings(a),
            AnyAction::Session(a) => self.reduce_session(a),
        }
        self.summary()
    }

    #[must_use]
    pub fn summary(&self) -> Value {
        json!({
            "projects": self.projects.len(),
            "active_project": self.active_project,
            "project_name": self.projects.get(self.active_project).map(|p| p.name.clone()),
            "scenes": self.projects.get(self.active_project).map_or(0, |p| p.scenes.len()),
            "objects": self.projects.get(self.active_project)
                .and_then(|p| p.scenes.iter().find(|s| s.id == p.active_scene))
                .map_or(0, |s| s.objects.len()),
            "clipboard": self.clipboard.len(),
            "export_queue": self.export_queue.len(),
            "playhead": self.playhead,
            "playing": self.playing,
            "selection": self.selection.iter().collect::<Vec<_>>(),
            "dirty": self.projects.get(self.active_project).is_some_and(|p| p.dirty),
        })
    }

    pub(super) fn delete_ids(&mut self, ids: &[usize]) -> Vec<String> {
        let scene = self.project_mut().scene_mut();
        let mut docs = Vec::new();
        scene.objects.retain(|o| {
            if ids.contains(&o.id) {
                docs.push(serde_json::to_string(o).unwrap_or_default());
                false
            } else {
                true
            }
        });
        docs
    }

    pub(super) fn paste_clipboard(&mut self) {
        let docs = self.clipboard.clone();
        for doc in docs {
            if let Ok(mut object) = serde_json::from_str::<ObjectState>(&doc) {
                object.id = self.next_object_id;
                self.next_object_id += 1;
                let len = (object.end_frame - object.start_frame).max(1);
                object.start_frame = self.playhead;
                object.end_frame = self.playhead + len;
                object.layer = self.selected_layer;
                self.project_mut().scene_mut().objects.push(object);
            }
        }
        self.project_mut().dirty = true;
    }
}
