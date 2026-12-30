use zexium_actions::{EffectValue, PropertyAction, TrackRef};
use zexium_audio::{AudioMixer, plugin_registry};
use zexium_ecs::EcsWorld;
use zexium_ecs::components::{BlendMode, ParamAccess};
use zexium_ecs::effects::{ParamKind, find_effect, param_schema};
use zexium_ecs::object_schema::{SHAPE_COLOR_SCHEMA, TEXT_COLOR_SCHEMA};
use zexium_ecs::track::Track;
use zexium_ecs::types::Value;
use zexium_ecs::types::{Keyframe, next_edit_seq};
use zexium_shared_abi::COLOR_SUFFIXES;

use crate::Workspace;
use crate::timeline::require_object;
use crate::track;

const STANDARD_EASING: &str = "zexium-easing-standard";

impl Workspace {
    pub(crate) fn property(&mut self, action: PropertyAction) -> Result<(), String> {
        self.active_mut().edit(|world| {
            require_object(world, action.object_id())?;
            edit_property(world, action)
        })
    }
}

/// `key`を持つ対象か、かつアニメーション中でないかを確認する。
/// 2点以上のトラックは静的値を上書きするため、静的値の変更は無効になる。
pub(crate) fn require_static(
    world: &EcsWorld,
    id: usize,
    key: &str,
    params: Option<impl ParamAccess>,
) -> Result<(), String> {
    if params.is_none_or(|params| params.get_param(key).is_none()) {
        return Err(format!("オブジェクト{id}にパラメータがありません: {key}"));
    }
    if world.get_keyframes(id, key).len() > 1 {
        return Err(format!(
            "{key}はアニメーション中です。SetKeyframeを使用してください"
        ));
    }
    Ok(())
}

fn require_effect(world: &EcsWorld, id: usize, index: usize) -> Result<(), String> {
    if index < world.effect_stack_of(id).len() {
        Ok(())
    } else {
        Err(format!("オブジェクト{id}にエフェクトがありません: {index}"))
    }
}

fn require_effect_param(
    world: &EcsWorld,
    id: usize,
    index: usize,
    key: &str,
) -> Result<(), String> {
    require_effect(world, id, index)?;
    if world.effect_stack_of(id)[index].params.contains_key(key) {
        Ok(())
    } else {
        Err(format!("エフェクト{index}にパラメータがありません: {key}"))
    }
}

fn require_audio_plugin(world: &EcsWorld, id: usize, index: usize) -> Result<(), String> {
    if index < world.get_plugin_chain(id).map_or(0, |chain| chain.len()) {
        Ok(())
    } else {
        Err(format!(
            "オブジェクト{id}に音声プラグインがありません: {index}"
        ))
    }
}

fn set_keyframe(
    world: &mut EcsWorld,
    target: TrackRef,
    frame: i32,
    value: f32,
    engine_id: String,
    engine_payload: Vec<u8>,
) {
    match target {
        TrackRef::Object { id, key } => {
            world.set_keyframe(id, &key, frame, value, engine_id, engine_payload);
        }
        TrackRef::Effect { id, index, key } => {
            world.set_effect_keyframe(id, index, &key, frame, value, engine_id, engine_payload)
        }
    }
}

/// 色の 1 チャンネルを指す対象には、同じ色の残りのチャンネルを返す。
fn color_siblings(world: &EcsWorld, target: &TrackRef) -> Vec<TrackRef> {
    let (TrackRef::Object { key, .. } | TrackRef::Effect { key, .. }) = target;
    let is_color = match target {
        TrackRef::Object { .. } => SHAPE_COLOR_SCHEMA
            .iter()
            .chain(TEXT_COLOR_SCHEMA)
            .any(|color| color.keys.contains(&key.as_str())),
        TrackRef::Effect { id, index, .. } => world
            .effect_stack_of(*id)
            .get(*index)
            .and_then(|effect| find_effect(&effect.effect_id))
            .is_some_and(|source| {
                param_schema(&source)
                    .iter()
                    .any(|row| row.key == *key && row.kind == ParamKind::Color)
            }),
    };
    let Some(base) = COLOR_SUFFIXES
        .iter()
        .find_map(|suffix| key.strip_suffix(suffix))
        .filter(|_| is_color)
    else {
        return Vec::new();
    };
    COLOR_SUFFIXES
        .iter()
        .map(|suffix| format!("{base}{suffix}"))
        .filter(|sibling| sibling != key)
        .map(|sibling| {
            let mut track = target.clone();
            let (TrackRef::Object { key, .. } | TrackRef::Effect { key, .. }) = &mut track;
            *key = sibling;
            track
        })
        .collect()
}

/// `frame` でのトラックの値。中間点が無ければ静的な値。
fn value_at(world: &EcsWorld, target: &TrackRef, frame: i32) -> Result<f32, String> {
    let base = match target {
        TrackRef::Object { id, key } => world
            .get_text(*id)
            .and_then(|p| p.get_param(key))
            .or_else(|| world.get_shape(*id).and_then(|p| p.get_param(key))),
        TrackRef::Effect { id, index, key } => {
            world.effect_stack_of(*id).get(*index).and_then(|effect| {
                match effect.params.get(key)?.static_value {
                    Value::Number(value) => Some(value),
                    _ => None,
                }
            })
        }
    }
    .ok_or_else(|| "色のチャンネルに値がありません".to_string())?;
    Ok(track::read(world, target).evaluate(frame, base))
}

/// `target` と、色なら残りのチャンネルへ同じ編集をする。
fn edit_tracks(
    world: &mut EcsWorld,
    target: &TrackRef,
    f: impl Fn(&mut Vec<Keyframe>) -> Result<(), zexium_ecs::track::TrackError>,
) -> Result<(), String> {
    for sibling in color_siblings(world, target) {
        track::edit(world, &sibling, &f)?;
    }
    track::edit(world, target, &f)
}

fn require_track(world: &EcsWorld, target: &TrackRef) -> Result<(), String> {
    match target {
        TrackRef::Object { id, key } => {
            let known = world
                .get_transform(*id)
                .and_then(|p| p.get_param(key))
                .is_some()
                || world.get_text(*id).and_then(|p| p.get_param(key)).is_some()
                || world
                    .get_shape(*id)
                    .and_then(|p| p.get_param(key))
                    .is_some()
                || world
                    .get_audio_params(*id)
                    .and_then(|p| p.get_param(key))
                    .is_some();
            if known {
                Ok(())
            } else {
                Err(format!("オブジェクト{id}にパラメータがありません: {key}"))
            }
        }
        TrackRef::Effect { id, index, key } => require_effect_param(world, *id, *index, key),
    }
}

fn blend_mode(name: &str) -> Result<BlendMode, String> {
    Ok(match name {
        "Normal" => BlendMode::Normal,
        "Add" => BlendMode::Add,
        "Multiply" => BlendMode::Multiply,
        "Screen" => BlendMode::Screen,
        "Overlay" => BlendMode::Overlay,
        "Darken" => BlendMode::Darken,
        "Lighten" => BlendMode::Lighten,
        "Difference" => BlendMode::Difference,
        "Exclusion" => BlendMode::Exclusion,
        _ => return Err(format!("未知の合成モードです: {name}")),
    })
}

fn edit_property(world: &mut EcsWorld, action: PropertyAction) -> Result<(), String> {
    match action {
        PropertyAction::SetTransformParam { id, key, value } => {
            require_static(world, id, &key, world.get_transform(id))?;
            world.set_transform_param(id, &key, value);
        }
        PropertyAction::SetText {
            id,
            text,
            font_size,
        } => {
            require_text(world, id)?;
            world.set_text(id, text, font_size);
        }
        PropertyAction::SetTextParam { id, key, value } => {
            require_static(world, id, &key, world.get_text(id))?;
            world.set_text_param(id, &key, value);
        }
        PropertyAction::SetTextFontStack { id, stack } => {
            require_text(world, id)?;
            world.set_text_font_stack(id, stack);
        }
        PropertyAction::SetShapeParam { id, key, value } => {
            require_static(world, id, &key, world.get_shape(id))?;
            world.set_shape_param(id, &key, value);
        }
        PropertyAction::SetAudioParams {
            id,
            volume,
            pan,
            mute,
        } => {
            world
                .get_audio_params(id)
                .ok_or_else(|| format!("音声オブジェクトではありません: {id}"))?;
            world.set_audio_params(id, volume, pan, mute);
        }
        PropertyAction::SetGroupControlParam { id, key, value } => {
            let mut control = world
                .get_group_control(id)
                .ok_or_else(|| format!("グループ制御ではありません: {id}"))?;
            set_param(&mut control, &key, value)?;
            world.set_group_control(id, control);
        }
        PropertyAction::SetClipTargetParam { id, key, value } => {
            let mut target = world.get_clip_target(id);
            set_param(&mut target, &key, value)?;
            world.set_clip_target(id, target);
        }
        PropertyAction::SetBlendMode { id, mode } => {
            world.set_blend_mode(id, blend_mode(&mode)?);
        }
        PropertyAction::SetTimeRemap {
            id,
            freeze_frame,
            keyframes,
        } => set_time_remap(world, id, freeze_frame, keyframes),
        PropertyAction::SetKeyframe {
            target,
            frame,
            value,
            engine_id,
            engine_payload,
        } => {
            require_track(world, &target)?;
            // 色の残りのチャンネルは、値を保ったまま同じ中間点とイージングを持つ。
            for sibling in color_siblings(world, &target) {
                let value = value_at(world, &sibling, frame)?;
                let (id, payload) = (engine_id.clone(), engine_payload.clone());
                set_keyframe(world, sibling, frame, value, id, payload);
            }
            set_keyframe(world, target, frame, value, engine_id, engine_payload);
        }
        PropertyAction::RemoveKeyframe { target, frame } => {
            edit_tracks(world, &target, |keys| {
                let index = keys
                    .index_of(frame)
                    .ok_or(zexium_ecs::track::TrackError::OutOfRange)?;
                keys.remove_point(index).map(drop)
            })?;
        }
        PropertyAction::SeedKeyframeTrack {
            target,
            clip_start,
            base_value,
        } => {
            require_track(world, &target)?;
            for sibling in color_siblings(world, &target) {
                let value = value_at(world, &sibling, clip_start)?;
                track::edit(world, &sibling, |keys| {
                    keys.seed_start(clip_start, value);
                    Ok(())
                })?;
            }
            track::edit(world, &target, |keys| {
                keys.seed_start(clip_start, base_value);
                Ok(())
            })?;
        }
        PropertyAction::InsertKeyframePoint { target, frame } => {
            edit_tracks(world, &target, |keys| keys.insert_point(frame).map(drop))?;
        }
        PropertyAction::DragKeyframeTrack {
            target,
            from,
            to,
            kind,
        } => edit_tracks(world, &target, |keys| track::drag(keys, from, to, kind))?,
        PropertyAction::EqualizeKeyframeTrack { target } => {
            edit_tracks(world, &target, Track::equalize)?;
        }
        PropertyAction::AddEffect { id, effect_id } => add_effect(world, id, &effect_id)?,
        PropertyAction::RemoveEffect { id, index } => {
            require_effect(world, id, index)?;
            world.remove_effect(id, index);
        }
        PropertyAction::ReorderEffect { id, from, to } => {
            require_effect(world, id, from)?;
            require_effect(world, id, to)?;
            world.reorder_effect(id, from, to);
        }
        PropertyAction::SetEffectEnabled { id, index, enabled } => {
            require_effect(world, id, index)?;
            world.set_effect_enabled(id, index, enabled);
        }
        PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value,
        } => {
            require_effect_param(world, id, index, &key)?;
            match value {
                EffectValue::Number(v) => world.set_effect_param(id, index, &key, v),
                EffectValue::Bool(v) => world.set_effect_param_bool(id, index, &key, v),
                EffectValue::Text(v) => world.set_effect_param_text(id, index, &key, v),
                EffectValue::FilePath(v) => world.set_effect_param_path(id, index, &key, v),
                EffectValue::Enum(v) => world.set_effect_param_enum(id, index, &key, v),
                EffectValue::TrackRef(v) => world.set_effect_param_track_ref(id, index, &key, v),
            }
        }
        PropertyAction::AddAudioPlugin { id, selected_id } => {
            let Some(entry) = plugin_registry::find_by_id_or_path(&selected_id) else {
                return add_effect(world, id, &selected_id);
            };
            let params = AudioMixer::silent().probe_plugin_param_info(
                entry.format,
                &entry.path,
                &entry.plugin_id,
            );
            world.add_audio_plugin(id, &entry, params);
        }
        PropertyAction::RemoveAudioPlugin { id, index } => {
            require_audio_plugin(world, id, index)?;
            world.remove_audio_plugin(id, index);
        }
        PropertyAction::ReorderAudioPlugin { id, from, to } => {
            require_audio_plugin(world, id, from)?;
            require_audio_plugin(world, id, to)?;
            world.reorder_audio_plugin(id, from, to);
        }
        PropertyAction::SetAudioPluginBypass { id, index, bypass } => {
            require_audio_plugin(world, id, index)?;
            world.set_audio_plugin_bypass(id, index, bypass);
        }
        PropertyAction::SetAudioPluginParam {
            id,
            index,
            param_id,
            value,
        } => {
            require_audio_plugin(world, id, index)?;
            world.set_audio_plugin_param(id, index, param_id, value);
        }
    }
    Ok(())
}

fn require_text(world: &EcsWorld, id: usize) -> Result<(), String> {
    world
        .get_text(id)
        .map(drop)
        .ok_or_else(|| format!("テキストオブジェクトではありません: {id}"))
}

fn set_param(params: &mut impl ParamAccess, key: &str, value: f32) -> Result<(), String> {
    if params.set_param(key, value) {
        Ok(())
    } else {
        Err(format!("未知のパラメータです: {key}"))
    }
}

fn add_effect(world: &mut EcsWorld, id: usize, effect_id: &str) -> Result<(), String> {
    if zexium_effects::loader::by_id(effect_id).is_none() {
        return Err(format!("未知のエフェクトです: {effect_id}"));
    }
    world.add_effect(id, effect_id);
    Ok(())
}

fn set_time_remap(
    world: &mut EcsWorld,
    id: usize,
    freeze_frame: Option<i32>,
    keyframes: Vec<(i32, f32)>,
) {
    let mut remap = world.time_remap_of(id);
    let mut keys: Vec<Keyframe> = keyframes
        .into_iter()
        .map(|(frame, value)| {
            let Some(existing) = remap.keyframes.iter().find(|key| key.frame == frame) else {
                return Keyframe::new(frame, value, STANDARD_EASING.to_owned(), Vec::new());
            };
            let mut key = existing.clone();
            if key.value != value {
                key.value = value;
                key.edit_seq = next_edit_seq();
            }
            key
        })
        .collect();
    keys.sort_by_key(|key| key.frame);
    remap.keyframes = keys;
    remap.freeze_frame = freeze_frame;
    world.set_time_remap(id, remap);
}
