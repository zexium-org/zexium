//! 複製・切り取り・貼り付け・分割。

use crate::EcsWorld;
use crate::effects::EffectStack;
use crate::object_query_views::ObjectQueryViews;
use crate::resolve_stable_id;
use crate::resources::TimelineResource;
use shipyard::{Get, IntoIter, UniqueViewMut, ViewMut};
use std::collections::HashMap;
use zexium_foundation::components::ParamAccess;
use zexium_foundation::components::{ObjectId, ParentRef, TimeRange, TimeRemap, TrackMatte};
use zexium_foundation::document::{MediaSourceDoc, ObjectDoc, ObjectPayload, TimeRemapDoc};

impl EcsWorld {
    pub fn copy_objects(&self, ids: &[usize]) -> Vec<ObjectDoc> {
        self.world.run(|views: ObjectQueryViews| {
            let mut docs = Vec::new();
            for (entity, (id, range, kind, layer, scene)) in (
                &views.object_ids,
                &views.time_ranges,
                &views.kind_ids,
                &views.layers,
                &views.scene_ids,
            )
                .iter()
                .with_id()
            {
                if !ids.contains(&id.0) {
                    continue;
                }
                docs.push(ObjectDoc {
                    id: id.0,
                    scene_id: scene.0,
                    kind_stable_id: resolve_stable_id(kind.0, id.0),
                    layer: layer.0,
                    start_frame: range.start_frame,
                    end_frame: range.end_frame,
                    transform: views.transforms.get(entity).copied().unwrap_or_default(),
                    audio: views.audio.get(entity).copied().unwrap_or_default(),
                    keyframes: views
                        .keyframes
                        .get(entity)
                        .map(|k| k.0.clone())
                        .unwrap_or_default(),
                    effects: views
                        .stacks
                        .get(entity)
                        .map(|s| s.0.clone())
                        .unwrap_or_default(),
                    payload: ObjectPayload {
                        text: views.texts.get(entity).ok().cloned(),
                        shape: views.shapes.get(entity).ok().copied(),
                        plugin_params: views.plugins.get(entity).ok().map(|p| p.0.clone()),
                        plugin_chain: views.plugin_chains.get(entity).ok().map(|c| c.0.clone()),
                        media: views.media.get(entity).ok().map(MediaSourceDoc::from),
                        scene: views.scene_objects.get(entity).ok().map(|s| s.target_scene),
                        group_control: views.group_controls.get(entity).ok().copied(),
                        clip_target: views.clip_targets.get(entity).ok().copied(),
                        parent_id: views.parent_refs.get(entity).ok().map(|p| p.0),
                        track_matte: views.track_mattes.get(entity).ok().copied(),
                        blend_mode: views.blend_modes.get(entity).ok().copied(),
                        time_remap: views.time_remaps.get(entity).ok().map(TimeRemapDoc::from),
                        camera: views.cameras.get(entity).ok().copied(),
                    },
                });
            }
            docs
        })
    }

    pub fn paste_objects(
        &mut self,
        docs: &[ObjectDoc],
        target_frame: i32,
        target_layer: i32,
    ) -> Vec<usize> {
        if docs.is_empty() {
            return Vec::new();
        }
        let anchor_start = docs.iter().map(|d| d.start_frame).min().unwrap_or(0);
        let anchor_layer = docs.iter().map(|d| d.layer).min().unwrap_or(0);
        let active_scene = self.active_scene();
        let new_ids: Vec<usize> = docs.iter().map(|_| self.alloc_object_id()).collect();
        // 一緒に貼り付ける相手への参照は、新しい id へ付け替える。
        let renamed: HashMap<usize, usize> = docs
            .iter()
            .map(|d| d.id)
            .zip(new_ids.iter().copied())
            .collect();
        let rename = |id: usize| renamed.get(&id).copied().unwrap_or(id);
        for (d, &new_id) in docs.iter().zip(&new_ids) {
            let dur = d.end_frame - d.start_frame;
            let new_start = (target_frame + (d.start_frame - anchor_start)).max(0);
            let new_layer = (target_layer + (d.layer - anchor_layer)).max(0);
            let mut doc = d.clone();
            doc.id = new_id;
            doc.scene_id = active_scene;
            doc.start_frame = new_start;
            doc.end_frame = new_start + dur;
            doc.layer = new_layer;
            doc.payload.parent_id = d.payload.parent_id.map(rename);
            doc.payload.track_matte = d.payload.track_matte.map(|matte| TrackMatte {
                source: rename(matte.source),
                ..matte
            });
            self.spawn_object_from_doc(&doc);
        }
        self.drop_dangling_links();
        self.update_total_frames();
        new_ids
    }

    pub fn duplicate_objects(
        &mut self,
        ids: &[usize],
        target_frame: i32,
        target_layer: i32,
    ) -> Vec<usize> {
        let docs = self.copy_objects(ids);
        self.paste_objects(&docs, target_frame, target_layer)
    }

    pub fn cut_objects(&mut self, ids: &[usize]) -> Vec<ObjectDoc> {
        let docs = self.copy_objects(ids);
        self.delete_objects(ids);
        docs
    }

    pub fn split_object(&mut self, object_id: usize, split_frame: i32) -> Option<usize> {
        let entity = self.find_entity(object_id)?;

        let snapshot = self.world.run(|v: ObjectQueryViews| {
            let range = v.time_ranges.get(entity).ok().copied()?;
            if split_frame <= range.start_frame || split_frame >= range.end_frame {
                return None;
            }
            Some((
                range,
                v.kind_ids.get(entity).ok().copied()?,
                v.layers.get(entity).ok().copied()?,
                v.scene_ids.get(entity).ok().copied()?,
                v.transforms.get(entity).ok().copied().unwrap_or_default(),
                v.audio.get(entity).ok().copied().unwrap_or_default(),
                v.stacks.get(entity).ok().cloned().unwrap_or_default(),
                v.texts.get(entity).ok().cloned(),
                v.shapes.get(entity).ok().copied(),
                v.plugins.get(entity).ok().cloned(),
                v.media.get(entity).ok().cloned(),
                v.keyframes.get(entity).ok().cloned(),
                v.blend_modes.get(entity).ok().copied().unwrap_or_default(),
            ))
        })?;

        let (
            range,
            kind,
            layer,
            scene,
            transform,
            audio,
            mut stack_first,
            text,
            shape,
            plugins,
            media,
            keyframes,
            blend_mode_source,
        ) = snapshot;

        let stack_second = stack_first.split_at(split_frame);

        let (keyframes_first, keyframes_second, evaluated) = match keyframes {
            Some(mut kt) => {
                let fallback_for = |key: &str| -> Option<f32> {
                    transform
                        .get_param(key)
                        .or_else(|| audio.get_param(key))
                        .or_else(|| text.as_ref().and_then(|t| t.get_param(key)))
                        .or_else(|| shape.and_then(|s| s.get_param(key)))
                };
                let (second, evaluated) = kt.split_at(split_frame, fallback_for);
                (Some(kt), Some(second), evaluated)
            }
            None => (None, None, HashMap::new()),
        };

        let mut transform2 = transform;
        let mut audio2 = audio;
        let mut text2 = text;
        let mut shape2 = shape;
        for (key, value) in &evaluated {
            if transform2.set_param(key, *value) {
                continue;
            }
            if audio2.set_param(key, *value) {
                continue;
            }
            if let Some(t) = text2.as_mut() {
                if t.set_param(key, *value) {
                    continue;
                }
            }
            if let Some(s) = shape2.as_mut() {
                s.set_param(key, *value);
            }
        }

        self.world.run(
            |mut time_ranges: ViewMut<TimeRange>, mut stacks: ViewMut<EffectStack>| {
                if let Ok(mut r) = (&mut time_ranges).get(entity) {
                    r.end_frame = split_frame;
                }
                if let Ok(mut s) = (&mut stacks).get(entity) {
                    *s = stack_first;
                }
            },
        );
        if let Some(kf) = keyframes_first {
            self.world.add_component(entity, kf);
        }

        let new_id = self
            .world
            .run(|mut timeline: UniqueViewMut<TimelineResource>| {
                let id = timeline.next_id;
                timeline.next_id += 1;
                id
            });

        let new_entity = self.world.add_entity((
            ObjectId(new_id),
            TimeRange {
                start_frame: split_frame,
                end_frame: range.end_frame,
            },
            kind,
            layer,
            scene,
            transform2,
            audio2,
            stack_second,
        ));
        self.world
            .add_component(new_entity, (blend_mode_source, TimeRemap::default()));

        if let Some(t) = text2 {
            self.world.add_component(new_entity, t);
        }
        if let Some(s) = shape2 {
            self.world.add_component(new_entity, s);
        }
        if let Some(p) = plugins {
            self.world.add_component(new_entity, p);
        }
        if let Some(mut m) = media {
            m.trim_in_frame += (split_frame - range.start_frame) as i64;
            self.world.add_component(new_entity, m);
        }
        if let Some(kf) = keyframes_second.filter(|kt| !kt.0.is_empty()) {
            self.world.add_component(new_entity, kf);
        }

        if let Some(parent) = self.parent_of(object_id) {
            self.world.add_component(new_entity, ParentRef(parent));
        }
        if let Some(matte) = self.track_matte_of(object_id) {
            self.world.add_component(new_entity, matte);
        }
        if let Some(control) = self.get_group_control(object_id) {
            self.world.add_component(new_entity, control);
        }
        let clip = self.get_clip_target(object_id);
        if clip.enabled {
            self.world.add_component(new_entity, clip);
        }

        self.update_total_frames();
        Some(new_id)
    }
}
