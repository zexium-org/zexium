//! PropertyActionのReducer。UIはAction生成のみを行い、状態変更はここに集約する。

use super::easing_editor::{self, TrackTarget};
use crate::app::state::SharedAppState;
use zexium_actions::{EffectValue, PropertyAction, TrackDragKind, TrackRef};
use zexium_ecs::EcsWorld;
use zexium_ecs::components::{BlendMode, ParamAccess};
use zexium_ecs::track::Track;
use zexium_ecs::types::Keyframe;

fn track_target(target: &TrackRef) -> TrackTarget {
    match target {
        TrackRef::Object { id, key } => TrackTarget::Object {
            object_id: *id,
            key: key.clone(),
        },
        TrackRef::Effect { id, index, key } => TrackTarget::Effect {
            object_id: *id,
            effect_index: *index,
            key: key.clone(),
        },
    }
}

fn blend_mode(name: &str) -> Option<BlendMode> {
    Some(match name {
        "Normal" => BlendMode::Normal,
        "Add" => BlendMode::Add,
        "Multiply" => BlendMode::Multiply,
        "Screen" => BlendMode::Screen,
        "Overlay" => BlendMode::Overlay,
        "Darken" => BlendMode::Darken,
        "Lighten" => BlendMode::Lighten,
        "Difference" => BlendMode::Difference,
        "Exclusion" => BlendMode::Exclusion,
        _ => return None,
    })
}

pub fn dispatch_property(state: &SharedAppState, world: &mut EcsWorld, action: PropertyAction) {
    match action {
        PropertyAction::SetTransformParam { id, key, value } => {
            world.set_transform_param(id, &key, value);
        }
        PropertyAction::SetText {
            id,
            text,
            font_size,
        } => world.set_text(id, text, font_size),
        PropertyAction::SetTextParam { id, key, value } => world.set_text_param(id, &key, value),
        PropertyAction::SetTextFontStack { id, stack } => world.set_text_font_stack(id, stack),
        PropertyAction::SetShapeParam { id, key, value } => world.set_shape_param(id, &key, value),
        PropertyAction::SetAudioParams {
            id,
            volume,
            pan,
            mute,
        } => world.set_audio_params(id, volume, pan, mute),
        PropertyAction::SetGroupControlParam { id, key, value } => {
            if let Some(mut gc) = world.get_group_control(id) {
                gc.set_param(&key, value);
                world.set_group_control(id, gc);
            }
        }
        PropertyAction::SetClipTargetParam { id, key, value } => {
            let mut ct = world.get_clip_target(id);
            ct.set_param(&key, value);
            world.set_clip_target(id, ct);
        }
        PropertyAction::SetBlendMode { id, mode } => {
            if let Some(mode) = blend_mode(&mode) {
                world.set_blend_mode(id, mode);
            }
        }
        PropertyAction::SetTimeRemap {
            id,
            freeze_frame,
            keyframes,
        } => {
            let mut remap = world.time_remap_of(id);
            remap.freeze_frame = freeze_frame;
            remap.keyframes = keyframes
                .into_iter()
                .map(|(frame, value)| {
                    remap
                        .keyframes
                        .iter()
                        .find(|k| k.frame == frame)
                        .map_or_else(
                            || {
                                Keyframe::new(
                                    frame,
                                    value,
                                    "zexium-easing-standard".to_string(),
                                    Vec::new(),
                                )
                            },
                            |k| {
                                let mut k = k.clone();
                                if k.value != value {
                                    k.value = value;
                                    k.edit_seq = zexium_ecs::types::next_edit_seq();
                                }
                                k
                            },
                        )
                })
                .collect();
            remap.keyframes.sort_by_key(|k| k.frame);
            world.set_time_remap(id, remap);
        }
        PropertyAction::SetKeyframe {
            target,
            frame,
            value,
            engine_id,
            engine_payload,
        } => match target {
            TrackRef::Object { id, key } => {
                world.set_keyframe(id, &key, frame, value, engine_id, engine_payload);
            }
            TrackRef::Effect { id, index, key } => {
                world.set_effect_keyframe(id, index, &key, frame, value, engine_id, engine_payload);
            }
        },
        PropertyAction::RemoveKeyframe { target, frame } => match target {
            TrackRef::Object { id, key } => world.remove_keyframe(id, &key, frame),
            TrackRef::Effect { id, index, key } => {
                world.remove_effect_keyframe(id, index, &key, frame);
            }
        },
        PropertyAction::SeedKeyframeTrack {
            target,
            clip_start,
            base_value,
        } => {
            easing_editor::seed_start(world, &track_target(&target), clip_start, base_value);
        }
        PropertyAction::InsertKeyframePoint { target, frame } => {
            easing_editor::edit_track(world, &track_target(&target), |t| {
                let _ = t.insert_point(frame);
            });
        }
        PropertyAction::DragKeyframeTrack {
            target,
            from,
            to,
            kind,
        } => {
            let commit = super::track::DragCommit {
                from,
                to,
                kind: match kind {
                    TrackDragKind::Single => super::track::DragKind::Single,
                    TrackDragKind::Suffix => super::track::DragKind::Suffix,
                    TrackDragKind::Prefix => super::track::DragKind::Prefix,
                },
            };
            easing_editor::edit_track(world, &track_target(&target), |t| commit.apply(t));
        }
        PropertyAction::EqualizeKeyframeTrack { target } => {
            easing_editor::edit_track(world, &track_target(&target), |t| {
                let _ = t.equalize();
            });
        }
        PropertyAction::AddEffect { id, effect_id } => world.add_effect(id, &effect_id),
        PropertyAction::RemoveEffect { id, index } => world.remove_effect(id, index),
        PropertyAction::ReorderEffect { id, from, to } => world.reorder_effect(id, from, to),
        PropertyAction::SetEffectEnabled { id, index, enabled } => {
            world.set_effect_enabled(id, index, enabled);
        }
        PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value,
        } => match value {
            EffectValue::Number(v) => world.set_effect_param(id, index, &key, v),
            EffectValue::Bool(b) => world.set_effect_param_bool(id, index, &key, b),
            EffectValue::Text(t) => world.set_effect_param_text(id, index, &key, t),
            EffectValue::FilePath(p) => world.set_effect_param_path(id, index, &key, p),
            EffectValue::Enum(e) => world.set_effect_param_enum(id, index, &key, e),
            EffectValue::TrackRef(t) => world.set_effect_param_track_ref(id, index, &key, t),
        },
        PropertyAction::AddAudioPlugin { id, selected_id } => {
            if let Some(plugin_entry) =
                zexium_audio::plugin_registry::find_by_id_or_path(&selected_id)
            {
                let mixer_holder = crate::app::state::active_audio_mixer(state);
                let mut mixer = mixer_holder.lock().unwrap();
                let param_info = mixer.probe_plugin_param_info(
                    plugin_entry.format,
                    &plugin_entry.path,
                    &plugin_entry.plugin_id,
                );
                drop(mixer);
                world.add_audio_plugin(id, &plugin_entry, param_info);
            } else {
                world.add_effect(id, &selected_id);
            }
            crate::ui::effect_catalog::mark_effect_used(&selected_id);
        }
        PropertyAction::RemoveAudioPlugin { id, index } => world.remove_audio_plugin(id, index),
        PropertyAction::ReorderAudioPlugin { id, from, to } => {
            world.reorder_audio_plugin(id, from, to);
        }
        PropertyAction::SetAudioPluginBypass { id, index, bypass } => {
            world.set_audio_plugin_bypass(id, index, bypass);
        }
        PropertyAction::SetAudioPluginParam {
            id,
            index,
            param_id,
            value,
        } => world.set_audio_plugin_param(id, index, param_id, value),
    }
}
