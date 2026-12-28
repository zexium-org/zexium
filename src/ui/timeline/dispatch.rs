//! TimelineActionのReducer。UIはAction生成のみを行い、状態変更はここに集約する。

use super::TimelineWindow;
use crate::app::state::{self as app_state, SharedAppState};
use crate::ui::preview::PreviewPanel;
use std::cell::RefCell;
use std::rc::Rc;
use zexium_actions::TimelineAction;

impl TimelineWindow {
    pub(super) fn dispatch_timeline(
        &mut self,
        state: &SharedAppState,
        preview_panel: &Rc<RefCell<PreviewPanel>>,
        action: TimelineAction,
    ) {
        match action {
            TimelineAction::AddObject { frame, layer, kind } => {
                self.add_object_at(state, preview_panel, frame, layer, kind);
            }
            TimelineAction::MoveObject {
                id,
                start_frame,
                layer,
                ripple,
            } => {
                if !object_exists(state, id) {
                    return;
                }
                app_state::snapshot_before_edit(state);
                let world_holder = app_state::active_world(state);
                let mut world = world_holder.lock().unwrap();
                if ripple {
                    world.ripple_move_object(id, start_frame);
                } else {
                    world.move_object(id, start_frame, layer);
                }
                drop(world);
                preview_panel.borrow_mut().refresh_total_frames(state);
            }
            TimelineAction::TrimObject {
                id,
                start_frame,
                end_frame,
                ripple,
            } => {
                if !object_exists(state, id) {
                    return;
                }
                app_state::snapshot_before_edit(state);
                let world_holder = app_state::active_world(state);
                let mut world = world_holder.lock().unwrap();
                if ripple {
                    world.ripple_resize_object(id, end_frame);
                } else {
                    world.resize_object(id, start_frame, end_frame);
                }
                drop(world);
                preview_panel.borrow_mut().refresh_total_frames(state);
            }
            TimelineAction::DeleteRange { start, end, pack } => {
                self.delete_range(state, preview_panel, start, end, pack);
            }
            TimelineAction::PackLeft { ids } => self.pack_left(state, preview_panel, &ids),
            TimelineAction::CutAndPack { ids } => {
                self.cut_and_pack(state, preview_panel, &ids);
            }
            TimelineAction::ExtractSelection { ids, range } => {
                self.extract_range(state, preview_panel, &ids, range);
            }
            TimelineAction::ToggleLayerVisible { layer } => {
                self.toggle_layer_visible(state, preview_panel, layer);
            }
            TimelineAction::ToggleLayerLocked { layer } => {
                self.toggle_layer_locked(state, preview_panel, layer);
            }
            TimelineAction::SelectLayer { layer } => self.selected_layer = layer,
            TimelineAction::MoveKeyframe {
                id,
                old_frame,
                new_frame,
            } => self.keyframe_moved(state, id, old_frame, new_frame),
            TimelineAction::SelectObject { id, additive } => {
                self.select_object(state, &(), id, additive);
            }
            TimelineAction::ToggleObjectSelection { id } => {
                if !self.selected_ids.remove(&id) {
                    self.selected_ids.insert(id);
                }
            }
            TimelineAction::ClearSelection => self.selected_ids.clear(),
            TimelineAction::SetSelectionRange { range } => self.select_range = range,
            TimelineAction::SwitchScene { id } => {
                self.switch_scene_tab(state, preview_panel, id);
            }
            TimelineAction::CloseScene { id } => {
                self.close_scene_tab(state, preview_panel, id);
            }
        }
    }
}

fn object_exists(state: &SharedAppState, id: usize) -> bool {
    app_state::active_world(state)
        .lock()
        .unwrap()
        .object_exists(id)
}
