//! 描画対象の抽出に使う、場面全体の情報。

use super::super::EcsWorld;
use super::super::camera::{ActiveCameraCandidate, resolve_camera};
use super::super::curtain::{ControllerKind, CurtainInfo, resolve_group_chain};
use super::links::{ParentChains, parent_chains};
use super::{
    PayloadGroupViews, SelectorGroupViews, TimingGroupViews, UniqueGroupViews, is_active_at,
};
use crate::effects::compute_effect_params_at;
use shipyard::{EntityId, Get, IntoIter, View};
use std::collections::HashMap;
use zexium_foundation::components::{Layer, ObjectId, SceneId, TimeRange};
use zexium_foundation::num::real_u32;
use zexium_foundation::transform::Transform;
use zexium_foundation::transform::{Camera, compute_chained_matrix, compute_relative_matrix};

pub fn is_camera_kind(kind_id: u32) -> bool {
    zexium_objects::loader::by_kind_id(kind_id)
        .is_some_and(|p| p.stable_id == zexium_object_api::CAMERA_STABLE_ID)
}

pub fn is_light_kind(kind_id: u32) -> bool {
    zexium_objects::loader::by_kind_id(kind_id)
        .is_some_and(|p| p.stable_id == zexium_object_api::LIGHT_STABLE_ID)
}

pub struct SceneContext {
    pub controllers: Vec<CurtainInfo>,
    pub layer_positions: HashMap<i32, (f32, f32, f32)>,
    pub active_cameras: Vec<ActiveCameraCandidate>,
    pub max_depth: i32,
    pub global_camera: Camera,
    pub parents: ParentChains,
}

/// カメラの位置へ、オブジェクトの移動を加える。
fn moved(mut camera: Camera, transform: &Transform) -> Camera {
    camera.pos_x += transform.x;
    camera.pos_y += transform.y;
    camera.pos_z += transform.z;
    camera
}

pub fn build_scene_context(world: &EcsWorld, active_scene: i32, current: i32) -> SceneContext {
    let parents = parent_chains(world, current);
    world.world.run(
        |(_timeline, _scenes, project, camera, system_settings): UniqueGroupViews,
         (time_ranges, kind_ids, scene_ids, layers, .., clip_targets): SelectorGroupViews,
         (transforms, keyframe_tracks, _audio_params, effect_stacks, group_controls): PayloadGroupViews,
         (_time_remaps, _blend_modes, cameras_view): TimingGroupViews| {
            let live = |range: &TimeRange, scene: &SceneId| {
                is_active_at(*range, *scene, active_scene, current)
            };
            let animated = |id: EntityId| {
                let mut transform = transforms.get(id).copied().unwrap_or_default();
                if let Ok(kt) = keyframe_tracks.get(id) {
                    kt.apply(&mut transform, current);
                }
                transform
            };
            let controller = |id: EntityId, layer: i32, span, kind, render_self| {
                let transform = animated(id);
                let own = compute_relative_matrix(&transform);
                let outer = parents.get(&id).map_or(&[][..], Vec::as_slice);
                CurtainInfo {
                    entity: id,
                    layer,
                    span,
                    matrix: compute_chained_matrix(outer, &own),
                    effects: effect_stacks.get(id).map_or_default(|stack| {
                        compute_effect_params_at(stack, current, world)
                    }),
                    opacity: transform.opacity,
                    kind,
                    render_self,
                }
            };

            let groups = (&time_ranges, &scene_ids, &layers, &group_controls)
                .iter()
                .with_id()
                .filter(|(_, (range, scene, ..))| live(range, scene))
                .map(|(id, (_, _, layer, gc))| {
                    let kind = ControllerKind::Group {
                        generate_framebuffer: gc.generate_framebuffer,
                        hide_captured: gc.hide_captured,
                        camera: gc.camera,
                    };
                    let span = (gc.layer_count_down, gc.layer_count_up);
                    controller(id, layer.0, span, kind, true)
                });
            let clips = (&time_ranges, &scene_ids, &layers, &clip_targets)
                .iter()
                .with_id()
                .filter(|(_, (range, scene, _, ct))| ct.enabled && live(range, scene))
                .map(|(id, (_, _, layer, ct))| {
                    let kind = ControllerKind::Clip {
                        mode: ct.mode,
                        chroma_hue: ct.chroma_hue,
                        chroma_tolerance: ct.chroma_tolerance,
                        blend_edge: ct.blend_edge,
                    };
                    let span = (ct.layer_count_down, ct.layer_count_up);
                    controller(id, layer.0, span, kind, ct.render_self)
                });
            let controllers = groups.chain(clips).collect();

            let layer_positions = (&time_ranges, &scene_ids, &layers)
                .iter()
                .with_id()
                .filter(|(_, (range, scene, _))| live(range, scene))
                .map(|(id, (_, _, layer))| {
                    let transform = animated(id);
                    (layer.0, (transform.x, transform.y, transform.z))
                })
                .collect();

            let [width, height] = [project.width, project.height].map(|side| real_u32(side.max(1)));
            let default_camera = Camera::for_resolution(width, height);
            let mut active_cameras: Vec<ActiveCameraCandidate> =
                (&time_ranges, &kind_ids, &scene_ids, &layers)
                    .iter()
                    .with_id()
                    .filter(|(_, (range, kind, scene, _))| {
                        live(range, scene) && is_camera_kind(kind.0)
                    })
                    .map(|(id, (_, _, _, layer))| {
                        let own = cameras_view.get(id).ok().copied().unwrap_or(default_camera);
                        let offset = transforms.get(id).is_ok().then(|| animated(id));
                        ActiveCameraCandidate {
                            layer: layer.0,
                            camera: offset.map_or(own, |t| moved(own, &t)),
                        }
                    })
                    .collect();
            active_cameras.sort_by_key(|candidate| candidate.layer);

            SceneContext {
                controllers,
                layer_positions,
                active_cameras,
                max_depth: system_settings.max_group_chain_depth,
                global_camera: *camera,
                parents: parents.clone(),
            }
        },
    )
}

pub fn resolve_object_camera(world: &EcsWorld, object_id: usize) -> Camera {
    let active_scene = world.active_scene();
    let current = world.current_frame();
    let context = build_scene_context(world, active_scene, current);
    world
        .world
        .run(|(object_ids, layers): (View<ObjectId>, View<Layer>)| {
            for (entity, object) in object_ids.iter().with_id() {
                if object.0 != object_id {
                    continue;
                }
                let layer = layers.get(entity).map_or(0, |value| value.0);
                let chain = resolve_group_chain(layer, &context.controllers, context.max_depth);
                return resolve_camera(
                    &context.active_cameras,
                    &chain,
                    &context.controllers,
                    &context.layer_positions,
                )
                .map_or(context.global_camera, |(_, camera)| camera);
            }
            context.global_camera
        })
}
