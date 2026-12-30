//! 親子付けとトラックマットの解決。

use super::super::EcsWorld;
use super::super::types::{ActiveObject, CapturedObjects, ClipTargetInfo};
use super::is_active_at;
use shipyard::{EntityId, Get, IntoIter, View};
use std::collections::HashMap;
use zexium_foundation::components::{
    KeyframeTracks, ObjectId, ParentRef, SceneId, TimeRange, TrackMatte,
};
use zexium_foundation::transform::{GlobalMatrix, Transform, compute_relative_matrix, mat4_mul};

/// 親を持つオブジェクトごとの、親の行列。外側から順に並ぶ。
pub type ParentChains = HashMap<EntityId, Vec<GlobalMatrix>>;

pub(super) fn parent_chains(world: &EcsWorld, current: i32) -> ParentChains {
    world.world.run(
        |(ids, parents): (View<ObjectId>, View<ParentRef>),
         (transforms, tracks): (View<Transform>, View<KeyframeTracks>)| {
            let entities: HashMap<usize, EntityId> =
                ids.iter().with_id().map(|(e, id)| (id.0, e)).collect();
            let parent_of = |entity| {
                parents
                    .get(entity)
                    .ok()
                    .and_then(|p| entities.get(&p.0))
                    .copied()
            };
            parents
                .iter()
                .with_id()
                .map(|(entity, _)| {
                    let mut chain: Vec<GlobalMatrix> =
                        std::iter::successors(parent_of(entity), |&at| parent_of(at))
                            // 壊れた文書の循環で止まらなくならないよう、個数で打ち切る。
                            .take(entities.len())
                            .map(|parent| {
                                let mut transform =
                                    transforms.get(parent).copied().unwrap_or_default();
                                if let Ok(keys) = tracks.get(parent) {
                                    keys.apply(&mut transform, current);
                                }
                                compute_relative_matrix(&transform)
                            })
                            .collect();
                    chain.reverse();
                    (entity, chain)
                })
                .collect()
        },
    )
}

/// 現在のフレームで `object_id` の親が掛ける行列。親が無ければ `None`。
pub fn parent_matrix(world: &EcsWorld, object_id: usize) -> Option<GlobalMatrix> {
    let entity = world.find_entity(object_id)?;
    parent_chains(world, world.current_frame())
        .remove(&entity)?
        .into_iter()
        .reduce(|outer, inner| GlobalMatrix(mat4_mul(&outer.0, &inner.0)))
}

/// 型を使うオブジェクトへ切り抜きを設定し、型そのものは画面から `captured` へ移す。
pub(super) fn apply_track_mattes(
    world: &EcsWorld,
    active_scene: i32,
    current: i32,
    active: &mut Vec<ActiveObject>,
    captured: &mut CapturedObjects,
) {
    let mattes: HashMap<u64, (u64, EntityId, TrackMatte)> = world.world.run(
        |(ids, mattes): (View<ObjectId>, View<TrackMatte>),
         (ranges, scenes): (View<TimeRange>, View<SceneId>)| {
            let entities: HashMap<usize, EntityId> =
                ids.iter().with_id().map(|(e, id)| (id.0, e)).collect();
            (&ids, &mattes, &ranges, &scenes)
                .iter()
                .filter(|(_, _, range, scene)| {
                    is_active_at(**range, **scene, active_scene, current)
                })
                .filter_map(|(id, matte, _, _)| {
                    let entity = *entities.get(&matte.source)?;
                    Some((id.0 as u64, (matte.source as u64, entity, *matte)))
                })
                .collect()
        },
    );
    if mattes.is_empty() {
        return;
    }
    for object in active.iter_mut().chain(captured.values_mut().flatten()) {
        if let Some(&(_, controller, matte)) = mattes.get(&object.clip_instance) {
            object.clip_target = Some(ClipTargetInfo {
                controller,
                mode: matte.mode,
                chroma_hue: 0.0,
                chroma_tolerance: 0.0,
                blend_edge: false,
            });
        }
    }
    let sources: HashMap<u64, EntityId> = mattes
        .values()
        .map(|&(source, entity, _)| (source, entity))
        .collect();
    for (&source, &entity) in &sources {
        let (hidden, shown) = std::mem::take(active)
            .into_iter()
            .partition(|object| object.clip_instance == source);
        *active = shown;
        // 型がこのフレームに無ければ、空の型になる。
        captured.insert(entity, hidden);
    }
}
