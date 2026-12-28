use serde_json::json;
use zexium_actions::{
    Action, Reducer, SessionAction, SessionReducer, TimelineAction, TimelineReducer,
};

use super::state::{HeadlessState, ObjectState, ProjectState, SceneState};

impl Reducer for HeadlessState {
    fn reduce(&mut self, action: Action) {
        match action {
            Action::NewProject => {
                self.projects.push(ProjectState::new("Untitled"));
                self.active_project = self.projects.len() - 1;
            }
            Action::OpenProject | Action::SaveProjectAs => {
                self.project_mut().saved_count += 1;
                self.project_mut().dirty = false;
            }
            Action::SaveProject => {
                self.project_mut().saved_count += 1;
                self.project_mut().dirty = false;
            }
            Action::ExportMedia => {
                self.export_queue
                    .push(json!({"output_path": "export.mp4", "codec": "H264"}));
            }
            Action::Quit => self.quit_requested = true,
            Action::Undo => {
                if let Some(prev) = self.undo_stack.pop() {
                    if let Ok(cur) = serde_json::to_string(&self.projects) {
                        self.redo_stack.push(cur);
                    }
                    if let Ok(projects) = serde_json::from_str(&prev) {
                        self.projects = projects;
                    }
                }
            }
            Action::Redo => {
                if let Some(next) = self.redo_stack.pop() {
                    if let Ok(cur) = serde_json::to_string(&self.projects) {
                        self.undo_stack.push(cur);
                    }
                    if let Ok(projects) = serde_json::from_str(&next) {
                        self.projects = projects;
                    }
                }
            }
            Action::TogglePlay => self.playing = !self.playing,
            Action::StepFrameFwd => self.playhead += 1,
            Action::StepFrameBack => self.playhead = (self.playhead - 1).max(0),
            Action::SeekHome => self.playhead = 0,
            Action::SeekEnd => {
                let end = self
                    .project_mut()
                    .scene_mut()
                    .objects
                    .iter()
                    .map(|o| o.end_frame)
                    .max()
                    .unwrap_or(0);
                self.playhead = end;
            }
            Action::ShowTimeline => self.visible_panel = "timeline".into(),
            Action::ShowProperties => self.visible_panel = "properties".into(),
            Action::ShowPreview => self.visible_panel = "preview".into(),
            Action::ShowSystemSettings => self.visible_panel = "system_settings".into(),
            Action::ShowProjectSettings => self.visible_panel = "project_settings".into(),
            Action::ShowSceneSettings => self.visible_panel = "scene_settings".into(),
            Action::ShowKeybindings => self.visible_panel = "keybindings".into(),
            Action::NextProjectTab => {
                self.reduce_session(SessionAction::SwitchProjectTabRelative { delta: 1 });
            }
            Action::PrevProjectTab => {
                self.reduce_session(SessionAction::SwitchProjectTabRelative { delta: -1 });
            }
            Action::CloseProjectTab => {
                let index = self.active_project;
                self.reduce_session(SessionAction::CloseProjectTab { index });
            }
            Action::NewScene => {
                self.snapshot();
                let p = self.project_mut();
                let id = p.scenes.iter().map(|s| s.id).max().unwrap_or(-1) + 1;
                p.scenes
                    .push(SceneState::new(id, &format!("Scene {}", id + 1)));
                p.active_scene = id;
                p.dirty = true;
            }
            Action::CloseScene => {
                self.snapshot();
                let p = self.project_mut();
                if p.scenes.len() > 1 {
                    let id = p.active_scene;
                    p.scenes.retain(|s| s.id != id);
                    p.active_scene = p.scenes[0].id;
                }
            }
            Action::NextScene | Action::PrevScene => {
                let delta = if action == Action::NextScene { 1 } else { -1 };
                let p = self.project_mut();
                let len = p.scenes.len() as i32;
                if len > 0 {
                    let cur = p
                        .scenes
                        .iter()
                        .position(|s| s.id == p.active_scene)
                        .unwrap_or(0) as i32;
                    let next = (cur + delta).rem_euclid(len) as usize;
                    p.active_scene = p.scenes[next].id;
                }
            }
            Action::DeleteSelected => {
                self.snapshot();
                let ids: Vec<usize> = self.selection.iter().copied().collect();
                self.delete_ids(&ids);
                self.selection.clear();
                self.project_mut().dirty = true;
            }
            Action::SplitAtPlayhead => {
                self.snapshot();
                let frame = self.playhead;
                let mut additions = Vec::new();
                let mut next_id = self.next_object_id;
                for o in &mut self.project_mut().scene_mut().objects {
                    if o.start_frame < frame && frame < o.end_frame {
                        let mut tail = o.clone();
                        tail.id = next_id;
                        next_id += 1;
                        tail.start_frame = frame;
                        o.end_frame = frame;
                        additions.push(tail);
                    }
                }
                self.next_object_id = next_id;
                self.project_mut().scene_mut().objects.extend(additions);
                self.project_mut().dirty = true;
            }
            Action::Duplicate => {
                self.snapshot();
                let ids: Vec<usize> = self.selection.iter().copied().collect();
                let copies: Vec<ObjectState> = self
                    .project_mut()
                    .scene_mut()
                    .objects
                    .iter()
                    .filter(|o| ids.contains(&o.id))
                    .cloned()
                    .collect();
                for mut copy in copies {
                    copy.id = self.next_object_id;
                    self.next_object_id += 1;
                    self.project_mut().scene_mut().objects.push(copy);
                }
                self.project_mut().dirty = true;
            }
            Action::Cut => {
                self.snapshot();
                let ids: Vec<usize> = self.selection.iter().copied().collect();
                self.clipboard = self.delete_ids(&ids);
                self.selection.clear();
                self.project_mut().dirty = true;
            }
            Action::Copy => {
                let ids: Vec<usize> = self.selection.iter().copied().collect();
                self.clipboard = self
                    .project_mut()
                    .scene_mut()
                    .objects
                    .iter()
                    .filter(|o| ids.contains(&o.id))
                    .map(|o| serde_json::to_string(o).unwrap_or_default())
                    .collect();
            }
            Action::Paste => {
                self.snapshot();
                self.paste_clipboard();
            }
            Action::ToggleRipple => self.ripple = !self.ripple,
            Action::ZoomIn => self.zoom = (self.zoom * 1.25).min(16.0),
            Action::ZoomOut => self.zoom = (self.zoom / 1.25).max(0.05),
            Action::CutRange | Action::CutRangeAndPack => {
                if let Some((start, end)) = self.selection_range {
                    self.snapshot();
                    self.reduce_timeline(TimelineAction::DeleteRange {
                        start,
                        end,
                        pack: action == Action::CutRangeAndPack,
                    });
                }
            }
        }
    }
}
