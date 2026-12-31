use super::EcsWorld;
use super::camera::{resolve_camera, zbuffer_sort_key};
use super::curtain::{ControllerKind, CurtainInfo, group_only, resolve_group_chain};
use super::placement::{Placed, Stage, place};
use super::types::{
    ActiveObject, CapturedObjects, ClipSpan, ClipTargetInfo, ComposeSource, FrameBufferKind,
};
use crate::effects::{EffectStack, compute_effect_params_at};
use crate::resources::source_size_cache;
use crate::resources::{ProjectResource, SceneResource, SystemSettingsResource, TimelineResource};
use shipyard::{EntityId, Get, IntoIter, UniqueView, View};
use std::collections::HashMap;
use zexium_foundation::components::{
    AudioParams, BlendMode, ClipTarget, GroupControl, KeyframeTracks, KindId, Layer, MediaSource,
    ObjectId, SceneId, SceneObject, ShapeParams, TextContent, TimeRange, TimeRemap,
};
use zexium_foundation::num::{nearest, real_signed, real_u32};
use zexium_foundation::transform::{
    Camera, GlobalMatrix, Transform, compute_chained_matrix, compute_global_matrix,
    rescale_for_source, scale_to_pixels,
};
use zexium_foundation::types::Value;
use zexium_media_runtime::MediaKind;
use zexium_object_api::UNIT_SIZE_PX;

mod links;
mod scene_context;

pub use links::parent_matrix;
pub use scene_context::{
    SceneContext, build_scene_context, is_camera_kind, is_light_kind, resolve_object_camera,
};

type UniqueGroupViews<'v> = (
    UniqueView<'v, TimelineResource>,
    UniqueView<'v, SceneResource>,
    UniqueView<'v, ProjectResource>,
    UniqueView<'v, Camera>,
    UniqueView<'v, SystemSettingsResource>,
);
type SelectorGroupViews<'v> = (
    View<'v, TimeRange>,
    View<'v, KindId>,
    View<'v, SceneId>,
    View<'v, Layer>,
    View<'v, TextContent>,
    View<'v, ShapeParams>,
    View<'v, MediaSource>,
    View<'v, ObjectId>,
    View<'v, SceneObject>,
    View<'v, ClipTarget>,
);
type PayloadGroupViews<'v> = (
    View<'v, Transform>,
    View<'v, KeyframeTracks>,
    View<'v, AudioParams>,
    View<'v, EffectStack>,
    View<'v, GroupControl>,
);
type TimingGroupViews<'v> = (View<'v, TimeRemap>, View<'v, BlendMode>, View<'v, Camera>);

/// コントローラのクリップ内時刻。範囲を持たない場合は零。
fn clip_span(range: Option<&TimeRange>, frame: i32) -> ClipSpan {
    range.map_or_else(ClipSpan::default, |r| ClipSpan {
        local_frame: frame.saturating_sub(r.start_frame),
        duration: r.end_frame.saturating_sub(r.start_frame),
    })
}

pub const fn is_active_at(range: TimeRange, scene: SceneId, active_scene: i32, frame: i32) -> bool {
    scene.0 == active_scene && frame >= range.start_frame && frame < range.end_frame
}

pub fn get_active_objects_system(world: &EcsWorld) -> (Vec<ActiveObject>, CapturedObjects) {
    let active_scene = world.active_scene();
    let current = world.current_frame();
    get_active_objects_system_at(world, active_scene, current)
}

pub fn get_active_objects_system_at(
    world: &EcsWorld,
    active_scene: i32,
    current: i32,
) -> (Vec<ActiveObject>, CapturedObjects) {
    let context = build_scene_context(world, active_scene, current);
    world.world.run(
        |(_timeline, scenes, project, _camera, _system_settings): UniqueGroupViews,
         selectors: SelectorGroupViews,
         (transforms, keyframe_tracks, _audio_params, effect_stacks, group_controls): PayloadGroupViews,
         (time_remaps, blend_modes, _cameras_view): TimingGroupViews| {
            let resolver = Resolver {
                world,
                context: &context,
                current,
                project_size: [project.width, project.height].map(|side| real_u32(side.max(1))),
                fps: f64::from(project.fps.max(1)),
                scenes: &scenes,
                selectors,
                transforms,
                keyframe_tracks,
                effect_stacks,
                time_remaps,
                blend_modes,
            };
            let mut frame = Resolved::default();
            let (time_ranges, kind_ids, scene_ids, .., clip_targets) = &resolver.selectors;
            for (id, (range, kind, scene)) in (time_ranges, kind_ids, scene_ids).iter().with_id() {
                let controls = group_controls.get(id).is_ok()
                    || clip_targets.get(id).is_ok_and(|t| t.enabled);
                if controls
                    || !is_active_at(*range, *scene, active_scene, current)
                    || is_camera_kind(kind.0)
                    || is_light_kind(kind.0)
                {
                    continue;
                }
                resolver.object(id, *range, *kind, &mut frame);
            }
            for controller in context.controllers.iter().filter(|c| c.requires_fb()) {
                resolver.controller(controller, &mut frame);
            }

            let Resolved {
                mut active,
                mut captured,
            } = frame;
            links::apply_track_mattes(world, active_scene, current, &mut active, &mut captured);
            let depth = |o: &ActiveObject| o.zbuffer_depth.unwrap_or_else(|| real_signed(o.layer));
            active.sort_by(|a, b| {
                depth(a)
                    .partial_cmp(&depth(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            (active, captured)
        },
    )
}

type Effects = Vec<(String, HashMap<String, Value>)>;

#[derive(Default)]
struct Resolved {
    active: Vec<ActiveObject>,
    captured: CapturedObjects,
}

/// 制御の連なり `chain` の下での、オブジェクトの置き方。
struct Arrangement {
    placed: Placed,
    opacity: f32,
    effects: Effects,
    zbuffer_depth: Option<f32>,
}

impl Arrangement {
    fn apply(self, object: &mut ActiveObject) {
        object.mvp = self.placed.mvp;
        object.anchor = self.placed.anchor;
        object.view_projection = self.placed.view_projection;
        object.lazy = self.placed.lazy;
        object.opacity = self.opacity;
        object.effects = self.effects;
        object.zbuffer_depth = self.zbuffer_depth;
    }
}

/// 配置の元になる、オブジェクト固有の値。
struct Own<'a> {
    transform: Transform,
    matrix: GlobalMatrix,
    source_size: Option<(f32, f32)>,
    parents: &'a [GlobalMatrix],
}

struct Resolver<'a, 'v> {
    world: &'a EcsWorld,
    context: &'a SceneContext,
    current: i32,
    project_size: [f32; 2],
    fps: f64,
    scenes: &'a SceneResource,
    selectors: SelectorGroupViews<'v>,
    transforms: View<'v, Transform>,
    keyframe_tracks: View<'v, KeyframeTracks>,
    effect_stacks: View<'v, EffectStack>,
    time_remaps: View<'v, TimeRemap>,
    blend_modes: View<'v, BlendMode>,
}

impl Resolver<'_, '_> {
    fn members<'c>(
        &'c self,
        chain: &'c [usize],
    ) -> impl DoubleEndedIterator<Item = &'c CurtainInfo> {
        chain
            .iter()
            .filter_map(|&i| self.context.controllers.get(i))
    }

    fn keyframed<T: Clone + Keyframed>(&self, entity: EntityId, value: Option<&T>) -> Option<T> {
        let mut value = value?.clone();
        if let Ok(tracks) = self.keyframe_tracks.get(entity) {
            value.apply_tracks(tracks, self.current);
        }
        Some(value)
    }

    /// 本文、図形、素材。キーフレームは現在の値へ反映する。
    fn content(
        &self,
        entity: EntityId,
    ) -> (
        Option<TextContent>,
        Option<ShapeParams>,
        Option<MediaSource>,
    ) {
        let (_, _, _, _, texts, shapes, media, ..) = &self.selectors;
        (
            self.keyframed(entity, texts.get(entity).ok()),
            self.keyframed(entity, shapes.get(entity).ok()),
            media.get(entity).ok().cloned(),
        )
    }

    /// クリップの先頭から `frames` 進んだときの、素材のフレーム。
    fn source_frame(&self, media: Option<&MediaSource>, frames: i32) -> i64 {
        media.map_or(0, |m| {
            let source_fps = matches!(m.kind, MediaKind::Video)
                .then(|| {
                    zexium_media_runtime::cache::global()
                        .source_fps(&m.path)
                        .ok()
                })
                .flatten();
            let ratio = source_fps.map_or(1.0, |fps| fps / self.fps);
            m.trim_in_frame
                .saturating_add(nearest(f64::from(frames) * ratio))
        })
    }

    fn effects_of(&self, entity: EntityId) -> Effects {
        self.effect_stacks
            .get(entity)
            .map_or_default(|stack| compute_effect_params_at(stack, self.current, self.world))
    }

    /// 外側の制御の不透明度とエフェクトを引き継ぐ。
    fn inherit(&self, groups: &[usize], opacity: f32, own: Effects) -> (f32, Effects) {
        let opacity = self.members(groups).fold(opacity, |sum, c| sum * c.opacity);
        let effects = self
            .members(groups)
            .flat_map(|c| c.effects.iter().cloned())
            .chain(own)
            .collect();
        (opacity, effects)
    }

    /// `chain` に効くカメラと、深度順の鍵。
    fn view(&self, chain: &[usize], matrix: &GlobalMatrix) -> (Camera, Option<f32>) {
        let context = self.context;
        match resolve_camera(
            &context.active_cameras,
            chain,
            &context.controllers,
            &context.layer_positions,
        ) {
            Some((layer, camera)) => (
                camera,
                camera
                    .zbuffer_enabled
                    .then(|| zbuffer_sort_key(layer, matrix, &camera)),
            ),
            None => (context.global_camera, None),
        }
    }

    fn clip_target(&self, chain: &[usize]) -> Option<ClipTargetInfo> {
        self.members(chain).find_map(|c| match c.kind {
            ControllerKind::Clip {
                mode,
                chroma_hue,
                chroma_tolerance,
                blend_edge,
            } => Some(ClipTargetInfo {
                controller: c.entity,
                mode,
                chroma_hue,
                chroma_tolerance,
                blend_edge,
            }),
            ControllerKind::Group { .. } => None,
        })
    }

    fn arrange(&self, entity: EntityId, own: &Own<'_>, chain: &[usize]) -> Arrangement {
        let groups = group_only(chain, &self.context.controllers);
        // グループ制御の内側に、親の行列を並べる。
        let matrices: Vec<GlobalMatrix> = self
            .members(&groups)
            .map(|c| c.matrix)
            .chain(own.parents.iter().copied())
            .collect();
        let matrix = compute_chained_matrix(&matrices, &own.matrix);
        let (camera, zbuffer_depth) = self.view(chain, &matrix);
        let (opacity, effects) =
            self.inherit(&groups, own.transform.opacity, self.effects_of(entity));
        // グループ制御を含む世界行列。遅延描画は一部の成分だけで作り直す。
        let model = |t: &Transform, grouped: bool| {
            let matrix = compute_global_matrix(t);
            let matrix = own
                .source_size
                .map_or(matrix, |(w, h)| rescale_for_source(&matrix, w, h));
            // グループ制御を外す場合も、親は残す。
            let outer = if grouped { &matrices } else { own.parents };
            compute_chained_matrix(outer, &matrix)
        };
        let placed = place(
            &Stage {
                camera,
                project: self.project_size,
                model: &model,
            },
            &own.transform,
            &effects,
        );
        Arrangement {
            placed,
            opacity,
            effects,
            zbuffer_depth,
        }
    }

    fn source_size(
        &self,
        media: Option<&MediaSource>,
        compose: Option<ComposeSource>,
    ) -> Option<(f32, f32)> {
        let size = match media {
            Some(src) if matches!(src.kind, MediaKind::Video | MediaKind::Image) => {
                zexium_media_runtime::cache::global()
                    .dimensions(&src.path)
                    .ok()
            }
            _ => match compose {
                Some(ComposeSource::NestedScene { target_scene, .. }) => self
                    .scenes
                    .find(target_scene)
                    .map(|scene| (scene.width, scene.height)),
                _ => None,
            },
        };
        size.map(|(w, h)| (real_u32(w), real_u32(h)))
    }

    /// 制御でないオブジェクトを解決する。
    fn object(&self, id: EntityId, range: TimeRange, kind: KindId, out: &mut Resolved) {
        let (_, _, _, layers, _, _, _, object_ids, scene_objects, _) = &self.selectors;
        let transform = self
            .keyframed(id, self.transforms.get(id).ok())
            .unwrap_or_default();
        let (text_content, shape_params, media_source) = self.content(id);
        let layer_frame = self.current.saturating_sub(range.start_frame);
        let remapped = self
            .time_remaps
            .get(id)
            .map_or(layer_frame, |r| r.resolve(layer_frame, layer_frame));
        let compose_source = scene_objects
            .get(id)
            .ok()
            .map(|s| ComposeSource::NestedScene {
                target_scene: s.target_scene,
                local_frame: layer_frame,
            });
        let object_id = object_ids.get(id).map_or(0, |o| o.0);
        let source_size = self.source_size(media_source.as_ref(), compose_source);
        let matrix = compute_global_matrix(&transform);
        let matrix = source_size.map_or(matrix, |(w, h)| {
            source_size_cache::global().insert(object_id, w, h);
            rescale_for_source(&matrix, w, h)
        });
        let own = Own {
            transform,
            matrix,
            source_size,
            parents: self.context.parents.get(&id).map_or(&[][..], Vec::as_slice),
        };

        let controllers = &self.context.controllers;
        let layer = layers.get(id).map_or(0, |l| l.0);
        let chain = resolve_group_chain(layer, controllers, self.context.max_depth);
        let full = self.arrange(id, &own, &chain);
        let object = ActiveObject {
            kind_id: kind.0,
            clip_instance: u64::try_from(object_id).unwrap_or(u64::MAX),
            source_frame: self.source_frame(media_source.as_ref(), remapped),
            span: clip_span(Some(&range), self.current),
            text_content,
            shape_params,
            media_source,
            mvp: full.placed.mvp,
            anchor: full.placed.anchor,
            view_projection: full.placed.view_projection,
            lazy: full.placed.lazy,
            opacity: full.opacity,
            effects: full.effects,
            compose_source,
            layer,
            clip_target: self.clip_target(&chain),
            zbuffer_depth: full.zbuffer_depth,
            blend_mode: self.blend_modes.get(id).copied().unwrap_or_default(),
        };

        // フレームバッファを作る制御があれば、その内側で描いた像を制御へ渡す。
        let buffered = chain.iter().enumerate().find_map(|(position, &i)| {
            let controller = controllers.get(i)?;
            match controller.kind {
                ControllerKind::Group {
                    generate_framebuffer: true,
                    ..
                } => Some((position, controller)),
                _ => None,
            }
        });
        let Some((position, controller)) = buffered else {
            out.active.push(object);
            return;
        };
        let inner = chain.get(..position).unwrap_or_default();
        let mut captured = object.clone();
        self.arrange(id, &own, inner).apply(&mut captured);
        captured.clip_target = self.clip_target(inner);
        out.captured
            .entry(controller.entity)
            .or_default()
            .push(captured);
        if !controller.hide_captured() {
            let stationary: Vec<usize> = chain
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != position)
                .map(|(_, &v)| v)
                .collect();
            let mut shown = object;
            self.arrange(id, &own, &stationary).apply(&mut shown);
            out.active.push(shown);
        }
    }

    /// フレームバッファを持つ制御を解決する。
    fn controller(&self, c: &CurtainInfo, out: &mut Resolved) {
        let (time_ranges, kind_ids, .., object_ids, _, _) = &self.selectors;
        let Ok(kind) = kind_ids.get(c.entity) else {
            return;
        };
        let controllers = &self.context.controllers;
        let chain = resolve_group_chain(c.layer, controllers, self.context.max_depth);
        let groups = group_only(&chain, controllers);
        let matrices: Vec<GlobalMatrix> = self.members(&groups).map(|m| m.matrix).collect();
        let [width, height] = self.project_size;
        let own = match c.kind {
            ControllerKind::Group { .. } => scale_to_pixels(&c.matrix, width, height),
            ControllerKind::Clip { .. } => scale_to_pixels(&c.matrix, UNIT_SIZE_PX, UNIT_SIZE_PX),
        };
        let matrix = compute_chained_matrix(&matrices, &own);
        let (camera, zbuffer_depth) = self.view(&chain, &matrix);
        let (opacity, effects) = self.inherit(&groups, c.opacity, c.effects.clone());
        let placed = place(
            &Stage {
                camera,
                project: self.project_size,
                model: &|_: &Transform, _: bool| GlobalMatrix(matrix.0),
            },
            &Transform::default(),
            &effects,
        );
        let range = time_ranges.get(c.entity).ok();
        let object_id = object_ids.get(c.entity).map_or(0, |o| o.0);
        let mut object = ActiveObject {
            kind_id: kind.0,
            clip_instance: u64::try_from(object_id).unwrap_or(u64::MAX),
            source_frame: 0,
            span: clip_span(range, self.current),
            text_content: None,
            shape_params: None,
            media_source: None,
            mvp: placed.mvp,
            anchor: placed.anchor,
            view_projection: placed.view_projection,
            lazy: placed.lazy,
            opacity,
            effects,
            compose_source: None,
            layer: c.layer,
            clip_target: None,
            zbuffer_depth,
            blend_mode: BlendMode::default(),
        };
        match c.kind {
            ControllerKind::Group { .. } => {
                if c.render_self {
                    source_size_cache::global().insert(object_id, width, height);
                    object.compose_source = Some(ComposeSource::FrameBuffer {
                        controller: c.entity,
                        kind: FrameBufferKind::Group,
                    });
                    out.active.push(object);
                }
            }
            ControllerKind::Clip { .. } => {
                (
                    object.text_content,
                    object.shape_params,
                    object.media_source,
                ) = self.content(c.entity);
                let elapsed = range.map_or(0, |r| self.current.saturating_sub(r.start_frame));
                object.source_frame = self.source_frame(object.media_source.as_ref(), elapsed);
                out.captured
                    .entry(c.entity)
                    .or_default()
                    .push(object.clone());
                if c.render_self {
                    out.active.push(object);
                }
            }
        }
    }
}

/// キーフレームを持てる値。
trait Keyframed {
    fn apply_tracks(&mut self, tracks: &KeyframeTracks, frame: i32);
}

macro_rules! keyframed {
    ($($type:ty),+) => {
        $(impl Keyframed for $type {
            fn apply_tracks(&mut self, tracks: &KeyframeTracks, frame: i32) {
                tracks.apply(self, frame);
            }
        })+
    };
}

keyframed!(Transform, TextContent, ShapeParams);
