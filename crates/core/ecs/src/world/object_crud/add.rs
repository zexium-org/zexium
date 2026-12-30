//! オブジェクトの追加。

use super::TRANSFORM_KEYS;
use crate::EcsWorld;
use crate::effects::EffectStack;
use crate::resources::{SceneResource, TimelineResource};
use shipyard::{UniqueView, UniqueViewMut};
use zexium_foundation::audio_plugins::PluginChain;
use zexium_foundation::components::ParamAccess;
use zexium_foundation::components::{
    AudioParams, BlendMode, GroupControl, KeyframeTracks, KindId, Layer, MediaSource, ObjectId,
    ParentRef, PluginParams, SceneId, SceneObject, ShapeParams, TextContent, TimeRange, TimeRemap,
};
use zexium_foundation::document::ObjectDoc;
use zexium_foundation::transform::{Camera, Transform};

impl EcsWorld {
    pub fn add_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        text: Option<TextContent>,
    ) -> usize {
        let (id, scene_id) = self.world.run(
            |mut timeline: UniqueViewMut<TimelineResource>, scenes: UniqueView<SceneResource>| {
                let id = timeline.next_id;
                timeline.next_id += 1;
                (id, scenes.active_scene)
            },
        );

        let entity = self.world.add_entity((
            ObjectId(id),
            TimeRange {
                start_frame: start,
                end_frame: start + duration,
            },
            KindId(kind_id),
            Layer(layer),
            SceneId(scene_id),
            Transform::default(),
            EffectStack::default(),
        ));
        self.world
            .add_component(entity, (BlendMode::default(), TimeRemap::default()));
        let transform = Transform::default();
        let mut tracks = KeyframeTracks::default();
        for key in TRANSFORM_KEYS {
            if let Some(value) = transform.get_param(key) {
                tracks.seed_start(key, start, value);
            }
        }
        self.world.add_component(entity, tracks);

        let is_audio_kind = zexium_objects::loader::by_kind_id(kind_id)
            .is_some_and(|p| p.stable_id == zexium_object_api::AUDIO_STABLE_ID);
        if is_audio_kind {
            self.world.add_component(entity, AudioParams::default());
        }

        if let Some(t) = text {
            self.world.add_component(entity, t);
        }

        self.update_total_frames();
        self.touch();
        id
    }

    pub fn add_shape_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        shape: ShapeParams,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        if let Some(entity) = self.find_entity(id) {
            self.world.add_component(entity, shape);
        }
        self.touch();
        id
    }

    pub fn add_media_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        media: MediaSource,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        if let Some(entity) = self.find_entity(id) {
            self.world.add_component(entity, media);
        }
        self.touch();
        id
    }

    pub fn add_scene_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        target_scene: i32,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        if let Some(entity) = self.find_entity(id) {
            self.world
                .add_component(entity, SceneObject { target_scene });
        }
        self.touch();
        id
    }

    pub fn add_group_control_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        gc: GroupControl,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        if let Some(entity) = self.find_entity(id) {
            self.world.add_component(entity, gc);
        }
        self.touch();
        id
    }

    pub fn add_camera_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
        camera: Camera,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        if let Some(entity) = self.find_entity(id) {
            self.world.add_component(entity, camera);
        }
        self.touch();
        id
    }

    pub fn add_light_object(
        &mut self,
        start: i32,
        duration: i32,
        kind_id: u32,
        layer: i32,
    ) -> usize {
        let id = self.add_object(start, duration, kind_id, layer, None);
        self.touch();
        id
    }

    pub fn spawn_object_from_doc(&mut self, o: &ObjectDoc) -> shipyard::EntityId {
        let kind_id = match zexium_objects::loader::by_stable_id(&o.kind_stable_id) {
            Some(plugin) => plugin.kind_id,
            None => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] オブジェクト %{arg0} のプラグイン未検出、無描画で保持: stable_id=%{arg1}",
                        arg0 = format!("{}", o.id),
                        arg1 = format!("{}", o.kind_stable_id)
                    )
                );
                zexium_objects::loader::UNRESOLVED_KIND_ID
            }
        };
        let is_audio_kind = o.kind_stable_id == zexium_object_api::AUDIO_STABLE_ID;
        let entity = self.world.add_entity((
            ObjectId(o.id),
            TimeRange {
                start_frame: o.start_frame,
                end_frame: o.end_frame,
            },
            KindId(kind_id),
            Layer(o.layer),
            SceneId(o.scene_id),
            o.transform,
            EffectStack(o.effects.clone()),
        ));
        if is_audio_kind {
            self.world.add_component(entity, o.audio);
        }
        if let Some(t) = &o.payload.text {
            self.world.add_component(entity, t.clone());
        }
        if let Some(s) = &o.payload.shape {
            self.world.add_component(entity, *s);
        }
        if let Some(p) = &o.payload.plugin_params {
            self.world.add_component(entity, PluginParams(p.clone()));
        }
        if let Some(chain) = &o.payload.plugin_chain {
            let mut chain = PluginChain(chain.clone());
            chain.repair_instance_uids();
            self.world.add_component(entity, chain);
        }
        if let Some(m) = &o.payload.media {
            self.world.add_component(entity, MediaSource::from(m));
        }
        if let Some(target_scene) = o.payload.scene {
            self.world
                .add_component(entity, SceneObject { target_scene });
        }
        if let Some(gc) = o.payload.group_control {
            self.world.add_component(entity, gc);
        }
        if let Some(ct) = o.payload.clip_target {
            self.world.add_component(entity, ct);
        }
        if let Some(parent_id) = o.payload.parent_id {
            self.world.add_component(entity, ParentRef(parent_id));
        }
        if let Some(matte) = o.payload.track_matte {
            self.world.add_component(entity, matte);
        }
        self.world
            .add_component(entity, o.payload.blend_mode.unwrap_or_default());
        if let Some(remap) = &o.payload.time_remap {
            self.world.add_component(entity, TimeRemap::from(remap));
        }
        if let Some(cam) = o.payload.camera {
            self.world.add_component(entity, cam);
        } else if o.kind_stable_id == zexium_object_api::CAMERA_STABLE_ID {
            self.world.add_component(entity, Camera::default());
        }
        if !o.keyframes.is_empty() {
            self.world
                .add_component(entity, KeyframeTracks(o.keyframes.clone()));
        }
        entity
    }

    pub(super) fn alloc_object_id(&mut self) -> usize {
        self.world
            .run(|mut timeline: UniqueViewMut<TimelineResource>| {
                let id = timeline.next_id;
                timeline.next_id += 1;
                id
            })
    }
}
