//! 入力された値を編集操作へ変換する。

use super::{BLEND_MODES, Param, channels, keys, owner, section, span, zexium_easing_id};
use crate::color::from_hex;
use crate::control::Setting;
use zexium_actions::{AnyAction, EffectValue, MatteMode, PropertyAction, TrackRef};
use zexium_ecs::EcsWorld;
use zexium_foundation::components::ParamAccess;
use zexium_foundation::types::Value;

/// 中間点を使わないときの値。
pub(super) fn static_value(world: &EcsWorld, target: &TrackRef) -> Option<f32> {
    match target {
        TrackRef::Object { id, key } => world
            .get_transform(*id)
            .and_then(|p| p.get_param(key))
            .or_else(|| world.get_text(*id).and_then(|p| p.get_param(key)))
            .or_else(|| world.get_shape(*id).and_then(|p| p.get_param(key)))
            .or_else(|| world.get_audio_params(*id).and_then(|p| p.get_param(key))),
        TrackRef::Effect { id, index, key } => {
            match world
                .effect_stack_of(*id)
                .get(*index)?
                .params
                .get(key)?
                .static_value
            {
                Value::Number(value) => Some(value),
                _ => None,
            }
        }
    }
}

/// `target` の区間の開始値 (`end` なら終了値) を `value` にする編集。
pub(crate) fn number_actions(
    world: &EcsWorld,
    target: &TrackRef,
    end: bool,
    value: f32,
) -> Vec<AnyAction> {
    let keys = keys(world, target);
    let at = section(&keys, world.current_frame());
    let set = |frame, engine_id: &str, payload: &[u8]| {
        AnyAction::Property(PropertyAction::SetKeyframe {
            target: target.clone(),
            frame,
            value,
            engine_id: engine_id.to_owned(),
            engine_payload: payload.to_vec(),
        })
    };
    if let Some(key) = keys.get(at + usize::from(end)) {
        return vec![set(key.frame, &key.engine_id, &key.engine_payload)];
    }
    if !end {
        return static_action(world, target, value).into_iter().collect();
    }
    let (Some((clip_start, clip_end)), Some(base_value)) =
        (span(world, owner(target)), static_value(world, target))
    else {
        return Vec::new();
    };
    let seed = keys.is_empty().then(|| {
        AnyAction::Property(PropertyAction::SeedKeyframeTrack {
            target: target.clone(),
            clip_start,
            base_value,
        })
    });
    seed.into_iter()
        .chain([set(clip_end, zexium_easing_id(), &[])])
        .collect()
}

fn static_action(world: &EcsWorld, target: &TrackRef, value: f32) -> Option<AnyAction> {
    let action = match target.clone() {
        TrackRef::Effect { id, index, key } => PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value: EffectValue::Number(value),
        },
        TrackRef::Object { id, key } => {
            let has = |found: Option<f32>| found.is_some();
            if has(world.get_transform(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetTransformParam { id, key, value }
            } else if has(world.get_text(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetTextParam { id, key, value }
            } else if has(world.get_shape(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetShapeParam { id, key, value }
            } else {
                let mut audio = world.get_audio_params(id)?;
                match key.as_str() {
                    "volume" => audio.volume = value,
                    "pan" => audio.pan = value,
                    "mute" => audio.mute = value > 0.5,
                    _ => return None,
                }
                PropertyAction::SetAudioParams {
                    id,
                    volume: audio.volume,
                    pan: audio.pan,
                    mute: audio.mute,
                }
            }
        }
    };
    Some(AnyAction::Property(action))
}

/// `param` へ `setting` を入れる編集。
pub(crate) fn set_actions(
    world: &EcsWorld,
    param: &Param,
    end: bool,
    setting: Setting,
) -> Vec<AnyAction> {
    let number = match &setting {
        Setting::Number(value) => *value,
        Setting::Toggle(on) => f64::from(u8::from(*on)),
        Setting::Choice(index) => *index as f64,
        Setting::Text(_) | Setting::Color(_) => 0.0,
    };
    let value = number as f32;
    let action = match param.clone() {
        Param::Track(target) => return number_actions(world, &target, end, value),
        Param::Color(red) => {
            let color = match setting {
                Setting::Color(color) => Some(color),
                Setting::Text(text) => from_hex(&text),
                _ => None,
            };
            let Some(color) = color else {
                return Vec::new();
            };
            return channels(&red)
                .iter()
                .zip(color)
                .flat_map(|(track, value)| number_actions(world, track, end, value))
                .collect();
        }
        Param::Group { id, key } => PropertyAction::SetGroupControlParam {
            id,
            key: key.to_owned(),
            value,
        },
        Param::ClipTarget { id, key } => PropertyAction::SetClipTargetParam {
            id,
            key: key.to_owned(),
            value,
        },
        Param::Parent(id) => PropertyAction::SetParent {
            id,
            parent: picked(&world.parent_candidates(id), number as usize),
        },
        Param::Matte(id) => PropertyAction::SetTrackMatte {
            id,
            source: picked(&world.matte_candidates(id), number as usize),
            mode: world
                .track_matte_of(id)
                .map_or_else(MatteMode::default, |matte| {
                    MatteMode::ALL[(matte.mode as usize).min(MatteMode::ALL.len() - 1)]
                }),
        },
        Param::MatteMode(id) => PropertyAction::SetTrackMatte {
            id,
            source: world.track_matte_of(id).map(|matte| matte.source),
            mode: MatteMode::ALL[(number as usize).min(MatteMode::ALL.len() - 1)],
        },
        Param::Blend(id) => PropertyAction::SetBlendMode {
            id,
            mode: BLEND_MODES[(number as usize).min(BLEND_MODES.len() - 1)].to_owned(),
        },
        Param::Fonts(id) => {
            let Setting::Text(text) = setting else {
                return Vec::new();
            };
            PropertyAction::SetTextFontStack {
                id,
                stack: text
                    .split(',')
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty())
                    .collect(),
            }
        }
        Param::Body(id) => {
            let (Setting::Text(text), Some(content)) = (setting, world.get_text(id)) else {
                return Vec::new();
            };
            PropertyAction::SetText {
                id,
                text,
                font_size: content.font_size,
            }
        }
        Param::Freeze(id) => PropertyAction::SetTimeRemap {
            id,
            freeze_frame: match setting {
                Setting::Toggle(true) => Some(world.current_frame()),
                Setting::Toggle(false) => None,
                _ => Some(number as i32),
            },
            keyframes: remap_keys(world, id),
        },
        Param::Remap { id, frame } => {
            let mut keyframes = remap_keys(world, id);
            match keyframes.iter_mut().find(|(at, _)| *at == frame) {
                Some(key) => key.1 = value,
                None => keyframes.push((frame, value)),
            }
            // 切り替えの解除は、その点の削除。
            if setting == Setting::Toggle(false) {
                keyframes.retain(|(at, _)| *at != frame);
            }
            PropertyAction::SetTimeRemap {
                id,
                freeze_frame: world.time_remap_of(id).freeze_frame,
                keyframes,
            }
        }
        Param::Effect {
            id,
            index,
            key,
            path,
        } => PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value: match setting {
                Setting::Number(_) => EffectValue::Number(value),
                Setting::Toggle(on) => EffectValue::Bool(on),
                Setting::Choice(index) => EffectValue::Enum(index as u32),
                Setting::Text(text) if path => EffectValue::FilePath(text),
                Setting::Text(text) => EffectValue::Text(text),
                Setting::Color(_) => return Vec::new(),
            },
        },
        Param::EffectEnabled { id, index } => PropertyAction::SetEffectEnabled {
            id,
            index,
            enabled: setting == Setting::Toggle(true),
        },
        Param::PluginBypass { id, index } => PropertyAction::SetAudioPluginBypass {
            id,
            index,
            bypass: setting != Setting::Toggle(true),
        },
        Param::Plugin { id, index, param } => PropertyAction::SetAudioPluginParam {
            id,
            index,
            param_id: param,
            value: number,
        },
    };
    vec![AnyAction::Property(action)]
}

fn remap_keys(world: &EcsWorld, id: usize) -> Vec<(i32, f32)> {
    world
        .time_remap_of(id)
        .keyframes
        .iter()
        .map(|key| (key.frame, key.value))
        .collect()
}

/// 先頭の「なし」を除いた、選ばれた相手。
fn picked(candidates: &[usize], selected: usize) -> Option<usize> {
    candidates.get(selected.checked_sub(1)?).copied()
}
