use serde_json::{Value, json};
use zexium_actions::{
    PreviewAction, PreviewReducer, SessionAction, SessionReducer, SettingsAction, SettingsReducer,
    SystemSettingValue,
};

use super::state::{HeadlessState, SceneState};

impl PreviewReducer for HeadlessState {
    fn reduce_preview(&mut self, action: PreviewAction) {
        if action.is_structural() {
            self.snapshot();
        }
        match action {
            PreviewAction::MoveObjects { moves } => {
                for (id, x, y) in moves {
                    self.set_prop(id, "transform.x", json!(x));
                    self.set_prop(id, "transform.y", json!(y));
                }
            }
            PreviewAction::ScaleObject {
                id,
                scale_x,
                scale_y,
            } => {
                self.set_prop(id, "transform.scale_x", json!(scale_x));
                self.set_prop(id, "transform.scale_y", json!(scale_y));
            }
            PreviewAction::RotateObject { id, rot_z } => {
                self.set_prop(id, "transform.rot_z", json!(rot_z));
            }
            PreviewAction::SetCenterOffset {
                id,
                center_x,
                center_y,
            } => {
                self.set_prop(id, "center", json!([center_x, center_y]));
            }
            PreviewAction::SetCamera { id, camera } => {
                self.set_prop(
                    id,
                    "camera",
                    serde_json::to_value(camera).unwrap_or(Value::Null),
                );
            }
            PreviewAction::SelectObject { id } => {
                self.selection = [id].into_iter().collect();
            }
            PreviewAction::ClearSelection => self.selection.clear(),
        }
    }
}

impl SettingsReducer for HeadlessState {
    fn reduce_settings(&mut self, action: SettingsAction) {
        match action {
            SettingsAction::SetProjectSettings {
                name,
                fps,
                width,
                height,
                audio_sample_rate,
                audio_channels,
            } => {
                let p = self.project_mut();
                p.name = name;
                p.fps = fps;
                p.width = width;
                p.height = height;
                p.audio_sample_rate = audio_sample_rate;
                p.audio_channels = audio_channels;
                p.dirty = true;
            }
            SettingsAction::SetSceneSettings {
                scene_id,
                name,
                width,
                height,
                fps,
                ..
            } => {
                let p = self.project_mut();
                let id = scene_id
                    .unwrap_or_else(|| p.scenes.iter().map(|s| s.id).max().unwrap_or(-1) + 1);
                if let Some(scene) = p.scenes.iter_mut().find(|s| s.id == id) {
                    scene.name = name;
                    scene.width = width;
                    scene.height = height;
                    scene.fps = fps;
                } else {
                    let mut scene = SceneState::new(id, &name);
                    scene.width = width;
                    scene.height = height;
                    scene.fps = fps;
                    p.scenes.push(scene);
                }
                p.active_scene = id;
                p.dirty = true;
            }
            SettingsAction::SetSystemSetting { key, value } => {
                let value = match value {
                    SystemSettingValue::Bool(v) => json!(v),
                    SystemSettingValue::Int(v) => json!(v),
                    SystemSettingValue::Text(v) => json!(v),
                    SystemSettingValue::TextList(v) => json!(v),
                };
                self.system_settings.insert(key, value);
            }
            SettingsAction::SetKeybinding {
                command,
                scope,
                binding,
            } => {
                self.keybindings.insert(
                    format!("{command:?}"),
                    json!({"scope": format!("{scope:?}"), "binding": serde_json::to_value(binding).unwrap_or(Value::Null)}),
                );
            }
            SettingsAction::ResetKeybinding { command } => {
                self.keybindings.remove(&format!("{command:?}"));
            }
            SettingsAction::ResetAllKeybindings => self.keybindings.clear(),
        }
    }
}

impl SessionReducer for HeadlessState {
    fn reduce_session(&mut self, action: SessionAction) {
        match action {
            SessionAction::SwitchProjectTab { index } => {
                if index < self.projects.len() {
                    self.active_project = index;
                }
            }
            SessionAction::SwitchProjectTabRelative { delta } => {
                let len = self.projects.len() as i32;
                if len > 1 {
                    self.active_project =
                        (self.active_project as i32 + delta).rem_euclid(len) as usize;
                }
            }
            SessionAction::CloseProjectTab { index } => {
                if self.projects.len() > 1 && index < self.projects.len() {
                    self.projects.remove(index);
                    if self.active_project >= self.projects.len() {
                        self.active_project = self.projects.len() - 1;
                    } else if self.active_project > index {
                        self.active_project -= 1;
                    }
                }
            }
            SessionAction::SetClipboard { docs_json } => self.clipboard = docs_json,
            SessionAction::ClearClipboard => self.clipboard.clear(),
            SessionAction::EnqueueExport {
                output_path,
                codec,
                backend,
                average_bitrate,
                max_bitrate,
                start_frame,
                end_frame,
            } => {
                self.export_queue.push(json!({
                    "output_path": output_path,
                    "codec": format!("{codec:?}"),
                    "backend": format!("{backend:?}"),
                    "average_bitrate": average_bitrate,
                    "max_bitrate": max_bitrate,
                    "start_frame": start_frame,
                    "end_frame": end_frame,
                }));
            }
            SessionAction::CancelExport => {
                self.export_queue.clear();
            }
        }
    }
}
