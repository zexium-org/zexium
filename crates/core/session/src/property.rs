use std::path::PathBuf;

use crate::timeline::media_source;
use std::collections::HashMap;

use zexium_actions::{EffectValue, MatteMode, PropertyAction, TrackRef};
use zexium_audio::{AudioMixer, plugin_registry};
use zexium_ecs::EcsWorld;
use zexium_ecs::effects::{ParamKind, find_effect, param_schema};
use zexium_ecs::object_schema::{SHAPE_COLOR_SCHEMA, TEXT_COLOR_SCHEMA};
use zexium_foundation::components::{BlendMode, ParamAccess};
use zexium_foundation::components::{ClipMode, TrackMatte};
use zexium_foundation::track::Track;
use zexium_foundation::types::Value;
use zexium_foundation::types::{Keyframe, next_edit_seq};
use zexium_shared_abi::COLOR_SUFFIXES;

use crate::Workspace;
use crate::timeline::require_object;
use crate::track;

const STANDARD_EASING: &str = "zexium-easing-standard";

impl Workspace {
    pub(crate) fn property(&mut self, action: PropertyAction) -> Result<(), String> {
        let presets = &self.presets;
        self.projects.at_mut(self.active).edit(|world| {
            require_object(world, action.object_id())?;
            match action {
                PropertyAction::ApplyEffectPreset { id, index, name } => {
                    require_effect(world, id, index)?;
                    let effect_id = world
                        .effect_stack_of(id)
                        .get(index)
                        .ok_or_else(|| {
                            format!("オブジェクト{id}にエフェクトがありません: {index}")
                        })?
                        .effect_id
                        .clone();
                    let values = presets.effect(&effect_id, &name)?.clone();
                    apply_values(world, id, index, values)
                }
                action => edit_property(world, action),
            }
        })
    }
}

/// `key`を持つ対象か、かつアニメーション中でないかを確認する。
/// 2点以上のトラックは静的値を上書きするため、静的値の変更は無効になる。
pub fn require_static(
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
    if world
        .effect_stack_of(id)
        .get(index)
        .is_some_and(|effect| effect.params.contains_key(key))
    {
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
            let keyframe = Keyframe::new(frame, value, engine_id, engine_payload);
            world.set_effect_keyframe(id, index, &key, keyframe);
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
    f: impl Fn(&mut Vec<Keyframe>) -> Result<(), zexium_foundation::track::TrackError>,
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

/// エフェクトが持つパラメーターへ`values`を書く。
fn apply_values(
    world: &mut EcsWorld,
    id: usize,
    index: usize,
    values: HashMap<String, Value>,
) -> Result<(), String> {
    for (key, value) in values {
        if require_effect_param(world, id, index, &key).is_err() {
            continue;
        }
        let value = match value {
            Value::Number(v) => EffectValue::Number(v),
            Value::Bool(v) => EffectValue::Bool(v),
            Value::Text(v) => EffectValue::Text(v),
            Value::FilePath(v) => EffectValue::FilePath(v),
            Value::Enum(v) => EffectValue::Enum(v),
            Value::TrackRef(v) => EffectValue::TrackRef(v),
        };
        edit_property(
            world,
            PropertyAction::SetEffectParam {
                id,
                index,
                key,
                value,
            },
        )?;
    }
    Ok(())
}

fn edit_property(world: &mut EcsWorld, action: PropertyAction) -> Result<(), String> {
    match action {
        action @ (PropertyAction::SetTransformParam { .. }
        | PropertyAction::SetText { .. }
        | PropertyAction::SetTextParam { .. }
        | PropertyAction::SetTextFontStack { .. }
        | PropertyAction::SetShapeParam { .. }
        | PropertyAction::SetAudioParams { .. }
        | PropertyAction::SetGroupControlParam { .. }
        | PropertyAction::SetClipTargetParam { .. }
        | PropertyAction::SetBlendMode { .. }
        | PropertyAction::SetTimeRemap { .. }
        | PropertyAction::SetMediaSource { .. }
        | PropertyAction::SetSceneSource { .. }
        | PropertyAction::SetParent { .. }
        | PropertyAction::SetTrackMatte { .. }) => edit_content(world, action),
        action @ (PropertyAction::SetKeyframe { .. }
        | PropertyAction::RemoveKeyframe { .. }
        | PropertyAction::SeedKeyframeTrack { .. }
        | PropertyAction::InsertKeyframePoint { .. }
        | PropertyAction::DragKeyframeTrack { .. }
        | PropertyAction::EqualizeKeyframeTrack { .. }) => edit_keyframes(world, action),
        action @ (PropertyAction::AddEffect { .. }
        | PropertyAction::RemoveEffect { .. }
        | PropertyAction::ReorderEffect { .. }
        | PropertyAction::ApplyEffectPreset { .. }
        | PropertyAction::SetEffectEnabled { .. }
        | PropertyAction::SetEffectParam { .. }
        | PropertyAction::AddAudioPlugin { .. }
        | PropertyAction::RemoveAudioPlugin { .. }
        | PropertyAction::ReorderAudioPlugin { .. }
        | PropertyAction::SetAudioPluginBypass { .. }
        | PropertyAction::SetAudioPluginParam { .. }) => edit_stack(world, action),
    }
}

/// オブジェクトの値と関係。ほかの操作は扱わない。
fn edit_content(world: &mut EcsWorld, action: PropertyAction) -> Result<(), String> {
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
        PropertyAction::SetMediaSource { id, path } => set_media_path(world, id, path.into())?,
        PropertyAction::SetSceneSource { id, scene_id } => set_scene_target(world, id, scene_id)?,
        PropertyAction::SetParent { id, parent } => {
            if let Some(parent) = parent
                && !world.parent_candidates(id).contains(&parent)
            {
                return Err(format!("オブジェクト{parent}は親にできません"));
            }
            world.set_parent(id, parent);
        }
        PropertyAction::SetTrackMatte { id, source, mode } => {
            if let Some(source) = source
                && !world.matte_candidates(id).contains(&source)
            {
                return Err(format!("オブジェクト{source}は型にできません"));
            }
            let mode = match mode {
                MatteMode::Alpha => ClipMode::Alpha,
                MatteMode::AlphaInvert => ClipMode::AlphaInvert,
                MatteMode::Luminance => ClipMode::Luminance,
                MatteMode::LuminanceInvert => ClipMode::LuminanceInvert,
            };
            world.set_track_matte(id, source.map(|source| TrackMatte { source, mode }));
        }
        _ => {}
    }
    Ok(())
}

/// 素材の種類はオブジェクトの種類を決めるため、同じ種類にだけ変える。
fn set_media_path(world: &mut EcsWorld, id: usize, path: PathBuf) -> Result<(), String> {
    let current = world
        .media_source_of(id)
        .ok_or_else(|| format!("素材を持つオブジェクトではありません: {id}"))?;
    let media = media_source(path)?;
    if media.kind != current.kind {
        return Err("種類の異なるファイルには変更できません".to_owned());
    }
    world.set_media_path(id, media.path);
    Ok(())
}

fn set_scene_target(world: &mut EcsWorld, id: usize, scene_id: i32) -> Result<(), String> {
    world
        .scene_target_of(id)
        .ok_or_else(|| format!("シーンオブジェクトではありません: {id}"))?;
    if world.get_scene(scene_id).is_none() {
        return Err(format!("存在しないシーンです: {scene_id}"));
    }
    if world.would_create_scene_cycle(world.active_scene(), scene_id) {
        return Err("循環するシーンは参照できません".to_owned());
    }
    world.set_scene_target(id, scene_id);
    Ok(())
}

/// 中間点。ほかの操作は扱わない。
fn edit_keyframes(world: &mut EcsWorld, action: PropertyAction) -> Result<(), String> {
    match action {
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
                    .ok_or(zexium_foundation::track::TrackError::OutOfRange)?;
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
        _ => {}
    }
    Ok(())
}

/// エフェクトと音声プラグイン。ほかの操作は扱わない。
fn edit_stack(world: &mut EcsWorld, action: PropertyAction) -> Result<(), String> {
    match action {
        PropertyAction::AddEffect { id, effect_id } => add_effect(world, id, &effect_id)?,
        PropertyAction::RemoveEffect { id, index } => {
            require_effect(world, id, index)?;
            world.remove_effect(id, index)?;
        }
        PropertyAction::ReorderEffect { id, from, to } => {
            require_effect(world, id, from)?;
            require_effect(world, id, to)?;
            world.reorder_effect(id, from, to)?;
        }
        PropertyAction::ApplyEffectPreset { .. } => {
            return Err("プリセットの適用は保存先を持つ呼び出し元が行います".to_owned());
        }
        PropertyAction::SetEffectEnabled { id, index, enabled } => {
            require_effect(world, id, index)?;
            world.set_effect_enabled(id, index, enabled)?;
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
        _ => {}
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
    world.add_effect(id, effect_id)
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
            if key.value.to_bits() != value.to_bits() {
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
