use serde_json::{Value, json};
use zexium_actions::{PropertyAction, PropertyReducer, TimelineAction, TimelineReducer};

use super::state::{HeadlessState, ObjectState};

impl TimelineReducer for HeadlessState {
    fn reduce_timeline(&mut self, action: TimelineAction) {
        if action.is_structural() {
            self.snapshot();
        }
        match action {
            TimelineAction::AddObject { frame, layer, kind } => {
                let id = self.next_object_id;
                self.next_object_id += 1;
                self.project_mut().scene_mut().objects.push(ObjectState {
                    id,
                    kind,
                    layer,
                    start_frame: frame,
                    end_frame: frame + 90,
                    ..Default::default()
                });
                self.selection = [id].into_iter().collect();
            }
            TimelineAction::MoveObject {
                id,
                start_frame,
                layer,
                ripple,
            } => {
                let delta = self.object_mut(id).map(|o| {
                    let d = start_frame - o.start_frame;
                    o.end_frame += d;
                    o.start_frame = start_frame;
                    o.layer = layer;
                    d
                });
                if ripple && let Some(d) = delta {
                    for o in &mut self.project_mut().scene_mut().objects {
                        if o.id != id && o.start_frame >= start_frame {
                            o.start_frame += d;
                            o.end_frame += d;
                        }
                    }
                }
            }
            TimelineAction::TrimObject {
                id,
                start_frame,
                end_frame,
                ..
            } => {
                if let Some(o) = self.object_mut(id) {
                    o.start_frame = start_frame;
                    o.end_frame = end_frame.max(start_frame + 1);
                }
            }
            TimelineAction::DeleteRange { start, end, pack } => {
                self.project_mut()
                    .scene_mut()
                    .objects
                    .retain(|o| o.end_frame <= start || o.start_frame >= end);
                if pack {
                    let shift = end - start;
                    for o in &mut self.project_mut().scene_mut().objects {
                        if o.start_frame >= end {
                            o.start_frame -= shift;
                            o.end_frame -= shift;
                        }
                    }
                }
            }
            TimelineAction::PackLeft { ids } | TimelineAction::CutAndPack { ids } => {
                self.delete_ids(&ids);
            }
            TimelineAction::ExtractSelection { ids, range } => {
                self.project_mut()
                    .scene_mut()
                    .objects
                    .retain(|o| ids.contains(&o.id));
                for o in &mut self.project_mut().scene_mut().objects {
                    o.start_frame = o.start_frame.max(range.0);
                    o.end_frame = o.end_frame.min(range.1);
                }
            }
            TimelineAction::ToggleLayerVisible { layer } => {
                let v = self.layer_visible.entry(layer).or_insert(true);
                *v = !*v;
            }
            TimelineAction::ToggleLayerLocked { layer } => {
                let v = self.layer_locked.entry(layer).or_insert(false);
                *v = !*v;
            }
            TimelineAction::SelectLayer { layer } => self.selected_layer = layer,
            TimelineAction::MoveKeyframe {
                id,
                old_frame,
                new_frame,
            } => {
                if let Some(o) = self.object_mut(id as usize) {
                    for track in o.keyframes.values_mut() {
                        for kf in track.iter_mut() {
                            if kf.0 == old_frame {
                                kf.0 = new_frame;
                            }
                        }
                    }
                }
            }
            TimelineAction::SelectObject { id, additive } => {
                if !additive {
                    self.selection.clear();
                }
                if id >= 0 {
                    self.selection.insert(id as usize);
                }
            }
            TimelineAction::ToggleObjectSelection { id } => {
                if id >= 0 && !self.selection.remove(&(id as usize)) {
                    self.selection.insert(id as usize);
                }
            }
            TimelineAction::ClearSelection => self.selection.clear(),
            TimelineAction::SetSelectionRange { range } => self.selection_range = range,
            TimelineAction::SwitchScene { id } => {
                let p = self.project_mut();
                if p.scenes.iter().any(|s| s.id == id) {
                    p.active_scene = id;
                }
            }
            TimelineAction::CloseScene { id } => {
                let p = self.project_mut();
                if p.scenes.len() > 1 {
                    p.scenes.retain(|s| s.id != id);
                    if p.active_scene == id {
                        p.active_scene = p.scenes[0].id;
                    }
                }
            }
        }
        self.project_mut().dirty = true;
    }
}

impl PropertyReducer for HeadlessState {
    fn reduce_property(&mut self, action: PropertyAction) {
        self.snapshot();
        match action {
            PropertyAction::SetTransformParam { id, key, value } => {
                self.set_prop(id, &format!("transform.{key}"), json!(value));
            }
            PropertyAction::SetText {
                id,
                text,
                font_size,
            } => {
                self.set_prop(id, "text", json!(text));
                self.set_prop(id, "text.font_size", json!(font_size));
            }
            PropertyAction::SetTextParam { id, key, value } => {
                self.set_prop(id, &format!("text.{key}"), json!(value));
            }
            PropertyAction::SetTextFontStack { id, stack } => {
                self.set_prop(id, "text.font_stack", json!(stack));
            }
            PropertyAction::SetShapeParam { id, key, value } => {
                self.set_prop(id, &format!("shape.{key}"), json!(value));
            }
            PropertyAction::SetAudioParams {
                id,
                volume,
                pan,
                mute,
            } => {
                self.set_prop(
                    id,
                    "audio",
                    json!({"volume": volume, "pan": pan, "mute": mute}),
                );
            }
            PropertyAction::SetGroupControlParam { id, key, value } => {
                self.set_prop(id, &format!("group.{key}"), json!(value));
            }
            PropertyAction::SetClipTargetParam { id, key, value } => {
                self.set_prop(id, &format!("clip_target.{key}"), json!(value));
            }
            PropertyAction::SetBlendMode { id, mode } => {
                self.set_prop(id, "blend_mode", json!(mode));
            }
            PropertyAction::SetTimeRemap {
                id,
                freeze_frame,
                keyframes,
            } => {
                self.set_prop(
                    id,
                    "time_remap",
                    json!({"freeze_frame": freeze_frame, "keyframes": keyframes}),
                );
            }
            PropertyAction::SetKeyframe {
                target,
                frame,
                value,
                ..
            } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id) {
                    let track = o.keyframes.entry(key).or_default();
                    track.retain(|kf| kf.0 != frame);
                    track.push((frame, value));
                    track.sort_by_key(|kf| kf.0);
                }
            }
            PropertyAction::RemoveKeyframe { target, frame } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id)
                    && let Some(track) = o.keyframes.get_mut(&key)
                {
                    track.retain(|kf| kf.0 != frame);
                }
            }
            PropertyAction::SeedKeyframeTrack {
                target,
                clip_start,
                base_value,
            } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id) {
                    o.keyframes
                        .entry(key)
                        .or_insert_with(|| vec![(clip_start, base_value)]);
                }
            }
            PropertyAction::InsertKeyframePoint { target, frame } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id) {
                    let track = o.keyframes.entry(key).or_default();
                    if !track.iter().any(|kf| kf.0 == frame) {
                        track.push((frame, 0.0));
                        track.sort_by_key(|kf| kf.0);
                    }
                }
            }
            PropertyAction::DragKeyframeTrack {
                target, from, to, ..
            } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id)
                    && let Some(track) = o.keyframes.get_mut(&key)
                {
                    for kf in track.iter_mut() {
                        if kf.0 == from {
                            kf.0 = to;
                        }
                    }
                }
            }
            PropertyAction::EqualizeKeyframeTrack { target } => {
                let (id, key) = track_target(&target);
                if let Some(o) = self.object_mut(id)
                    && let Some(track) = o.keyframes.get_mut(&key)
                    && track.len() > 1
                {
                    let first = track.first().unwrap().0;
                    let last = track.last().unwrap().0;
                    let step = (last - first) as f32 / (track.len() - 1) as f32;
                    for (i, kf) in track.iter_mut().enumerate() {
                        kf.0 = first + (step * i as f32).round() as i32;
                    }
                }
            }
            PropertyAction::AddEffect { id, effect_id } => {
                if let Some(o) = self.object_mut(id) {
                    o.effects
                        .push(json!({"id": effect_id, "enabled": true, "params": {}}));
                }
            }
            PropertyAction::RemoveEffect { id, index } => {
                if let Some(o) = self.object_mut(id)
                    && index < o.effects.len()
                {
                    o.effects.remove(index);
                }
            }
            PropertyAction::ReorderEffect { id, from, to } => {
                if let Some(o) = self.object_mut(id)
                    && from < o.effects.len()
                    && to < o.effects.len()
                {
                    let e = o.effects.remove(from);
                    o.effects.insert(to, e);
                }
            }
            PropertyAction::SetEffectEnabled { id, index, enabled } => {
                if let Some(o) = self.object_mut(id)
                    && let Some(e) = o.effects.get_mut(index)
                {
                    e["enabled"] = json!(enabled);
                }
            }
            PropertyAction::SetEffectParam {
                id,
                index,
                key,
                value,
            } => {
                if let Some(o) = self.object_mut(id)
                    && let Some(e) = o.effects.get_mut(index)
                {
                    e["params"][key] = serde_json::to_value(value).unwrap_or(Value::Null);
                }
            }
            PropertyAction::AddAudioPlugin { id, selected_id } => {
                if let Some(o) = self.object_mut(id) {
                    o.audio_plugins
                        .push(json!({"id": selected_id, "bypass": false, "params": {}}));
                }
            }
            PropertyAction::RemoveAudioPlugin { id, index } => {
                if let Some(o) = self.object_mut(id)
                    && index < o.audio_plugins.len()
                {
                    o.audio_plugins.remove(index);
                }
            }
            PropertyAction::ReorderAudioPlugin { id, from, to } => {
                if let Some(o) = self.object_mut(id)
                    && from < o.audio_plugins.len()
                    && to < o.audio_plugins.len()
                {
                    let e = o.audio_plugins.remove(from);
                    o.audio_plugins.insert(to, e);
                }
            }
            PropertyAction::SetAudioPluginBypass { id, index, bypass } => {
                if let Some(o) = self.object_mut(id)
                    && let Some(e) = o.audio_plugins.get_mut(index)
                {
                    e["bypass"] = json!(bypass);
                }
            }
            PropertyAction::SetAudioPluginParam {
                id,
                index,
                param_id,
                value,
            } => {
                if let Some(o) = self.object_mut(id)
                    && let Some(e) = o.audio_plugins.get_mut(index)
                {
                    e["params"][param_id.to_string()] = json!(value);
                }
            }
        }
    }
}

fn track_target(target: &zexium_actions::TrackRef) -> (usize, String) {
    match target {
        zexium_actions::TrackRef::Object { id, key } => (*id, key.clone()),
        zexium_actions::TrackRef::Effect { id, index, key } => {
            (*id, format!("effect{index}.{key}"))
        }
    }
}
