//! 描画対象の抽出に使う、場面全体の情報。

use super::super::EcsWorld;
use super::super::camera::{ActiveCameraCandidate, resolve_camera};
use super::super::curtain::{ControllerKind, CurtainInfo, resolve_group_chain};
use super::links::{ParentChains, parent_chains};
use super::{
    PayloadGroupViews, SelectorGroupViews, TimingGroupViews, UniqueGroupViews, is_active_at,
};
use crate::effects::compute_effect_params_at;
use shipyard::{Get, IntoIter, View};
use std::collections::HashMap;
use zexium_foundation::components::{Layer, ObjectId};
use zexium_foundation::transform::{
    Camera, Transform, compute_chained_matrix, compute_relative_matrix,
};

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

pub fn build_scene_context(world: &EcsWorld, active_scene: i32, current: i32) -> SceneContext {
    let parents = parent_chains(world, current);
    let placed = |id, transform: &Transform| {
        let own = compute_relative_matrix(transform);
        compute_chained_matrix(parents.get(&id).map_or(&[][..], Vec::as_slice), &own)
    };
    world.world.run(
        |(_timeline, _scenes, project, camera, system_settings): UniqueGroupViews,
         (
            time_ranges,
            kind_ids,
            scene_ids,
            layers,
            _text_contents,
            _shape_params,
            _media_sources,
            _object_ids,
            _scene_objects,
            clip_targets,
        ): SelectorGroupViews,
         (transforms, keyframe_tracks, _audio_params, effect_stacks, group_controls): PayloadGroupViews,
         (_time_remaps, _blend_modes, cameras_view): TimingGroupViews| {
            let project_width = project.width.max(1) as f32;
            let project_height = project.height.max(1) as f32;
            let max_depth = system_settings.max_group_chain_depth;
            let mut controllers = Vec::new();

            for (id, (range, scene, layer, gc)) in
                (&time_ranges, &scene_ids, &layers, &group_controls).iter().with_id()
            {
                if !is_active_at(range, scene, active_scene, current) {
                    continue;
                }
                let mut transform = transforms.get(id).copied().unwrap_or_default();
                if let Ok(kt) = keyframe_tracks.get(id) {
                    kt.apply(&mut transform, current);
                }
                let effects = effect_stacks
                    .get(id)
                    .map(|stack| compute_effect_params_at(stack, current, world))
                    .unwrap_or_default();
                controllers.push(CurtainInfo {
                    entity: id,
                    layer: layer.0,
                    span: (gc.layer_count_down, gc.layer_count_up),
                    matrix: placed(id, &transform),
                    effects,
                    opacity: transform.opacity,
                    kind: ControllerKind::Group {
                        generate_framebuffer: gc.generate_framebuffer,
                        hide_captured: gc.hide_captured,
                        camera: gc.camera,
                    },
                    render_self: true,
                });
            }

            for (id, (range, scene, layer, ct)) in
                (&time_ranges, &scene_ids, &layers, &clip_targets).iter().with_id()
            {
                if !ct.enabled || !is_active_at(range, scene, active_scene, current) {
                    continue;
                }
                let mut transform = transforms.get(id).copied().unwrap_or_default();
                if let Ok(kt) = keyframe_tracks.get(id) {
                    kt.apply(&mut transform, current);
                }
                let effects = effect_stacks
                    .get(id)
                    .map(|stack| compute_effect_params_at(stack, current, world))
                    .unwrap_or_default();
                controllers.push(CurtainInfo {
                    entity: id,
                    layer: layer.0,
                    span: (ct.layer_count_down, ct.layer_count_up),
                    matrix: placed(id, &transform),
                    effects,
                    opacity: transform.opacity,
                    kind: ControllerKind::Clip {
                        mode: ct.mode,
                        chroma_hue: ct.chroma_hue,
                        chroma_tolerance: ct.chroma_tolerance,
                        blend_edge: ct.blend_edge,
                    },
                    render_self: ct.render_self,
                });
            }

            let mut layer_positions = HashMap::new();
            for (id, (range, scene, layer)) in
                (&time_ranges, &scene_ids, &layers).iter().with_id()
            {
                if !is_active_at(range, scene, active_scene, current) {
                    continue;
                }
                let mut transform = transforms.get(id).copied().unwrap_or_default();
                if let Ok(kt) = keyframe_tracks.get(id) {
                    kt.apply(&mut transform, current);
                }
                layer_positions.insert(layer.0, (transform.x, transform.y, transform.z));
            }

            let mut active_cameras = Vec::new();
            for (id, (range, kind, scene, layer)) in
                (&time_ranges, &kind_ids, &scene_ids, &layers).iter().with_id()
            {
                if !is_active_at(range, scene, active_scene, current) || !is_camera_kind(kind.0) {
                    continue;
                }
                let mut cam = cameras_view
                    .get(id)
                    .ok()
                    .copied()
                    .unwrap_or_else(|| Camera::for_resolution(project_width, project_height));
                if let Ok(transform) = transforms.get(id) {
                    let mut t = *transform;
                    if let Ok(kt) = keyframe_tracks.get(id) {
                        kt.apply(&mut t, current);
                    }
                    cam.pos_x += t.x;
                    cam.pos_y += t.y;
                    cam.pos_z += t.z;
                }
                active_cameras.push(ActiveCameraCandidate { layer: layer.0, camera: cam });
            }
            active_cameras.sort_by_key(|candidate| candidate.layer);

            SceneContext {
                controllers,
                layer_positions,
                active_cameras,
                max_depth,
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
