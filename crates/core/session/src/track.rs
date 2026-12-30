use zexium_actions::{TrackDragKind, TrackRef};
use zexium_ecs::EcsWorld;
use zexium_foundation::track::{Track, TrackError};
use zexium_foundation::types::Keyframe;

pub(crate) fn read(world: &EcsWorld, target: &TrackRef) -> Vec<Keyframe> {
    match target {
        TrackRef::Object { id, key } => world.get_keyframes(*id, key),
        TrackRef::Effect { id, index, key } => world.get_effect_keyframes(*id, *index, key),
    }
}

/// トラックの複製を編集し、成功時のみ書き戻す。
pub(crate) fn edit(
    world: &mut EcsWorld,
    target: &TrackRef,
    f: impl FnOnce(&mut Vec<Keyframe>) -> Result<(), TrackError>,
) -> Result<(), String> {
    let mut keys = read(world, target);
    f(&mut keys).map_err(|e| format!("キーフレーム編集失敗: {e:?}"))?;
    match target {
        TrackRef::Object { id, key } => world.replace_keyframes(*id, key, keys),
        TrackRef::Effect { id, index, key } => {
            world.replace_effect_keyframes(*id, *index, key, keys);
        }
    }
    Ok(())
}

/// 中間点を移動する。Suffixは以降、Prefixは以前の中間点を連動させる。
pub(crate) fn drag(
    keys: &mut Vec<Keyframe>,
    from: i32,
    to: i32,
    kind: TrackDragKind,
) -> Result<(), TrackError> {
    let index = keys.index_of(from).ok_or(TrackError::OutOfRange)?;
    let delta = to.saturating_sub(from);
    match kind {
        TrackDragKind::Single => keys.move_point(index, to),
        TrackDragKind::Suffix => keys.move_range(index, keys.len().saturating_sub(2), delta),
        TrackDragKind::Prefix => keys.move_range(1, index, delta),
    }
    .map(drop)
}
