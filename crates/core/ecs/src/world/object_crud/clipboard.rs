//! 複製・切り取り・貼り付け・分割。

use crate::EcsWorld;
use crate::Placement;
use crate::effects::EffectStack;
use crate::object_query_views::ObjectQueryViews;
use crate::resolve_stable_id;
use crate::world::source::source_offset;
use shipyard::{EntityId, Get, IntoIter, ViewMut};
use std::collections::HashMap;
use zexium_foundation::components::ParamAccess;
use zexium_foundation::components::{
    AudioParams, BlendMode, KeyframeTracks, KindId, Layer, MediaSource, ObjectId, ParentRef,
    PluginParams, SceneId, ShapeParams, TextContent, TimeRange, TimeRemap, TrackMatte,
};
use zexium_foundation::document::{MediaSourceDoc, ObjectDoc, ObjectPayload, TimeRemapDoc};
use zexium_foundation::transform::Transform;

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
                    keyframes: views.keyframes.get(entity).map_or_default(|k| k.0.clone()),
                    effects: views.stacks.get(entity).map_or_default(|s| s.0.clone()),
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
        let targets: Vec<Placement> = docs
            .iter()
            .map(|d| {
                let start = target_frame
                    .saturating_add(d.start_frame.saturating_sub(anchor_start))
                    .max(0);
                Placement {
                    start,
                    end: start.saturating_add(d.end_frame.saturating_sub(d.start_frame)),
                    layer: target_layer
                        .saturating_add(d.layer.saturating_sub(anchor_layer))
                        .max(0),
                }
            })
            .collect();
        let shift = self.free_shift(&targets, &[]);
        for ((d, &new_id), place) in docs.iter().zip(&new_ids).zip(targets) {
            let place = place.shifted(shift);
            let mut doc = d.clone();
            doc.id = new_id;
            doc.scene_id = active_scene;
            doc.start_frame = place.start;
            doc.end_frame = place.end;
            doc.layer = place.layer;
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

    /// 分割位置がクリップの内側なら、分割に使う現在の値。
    fn split_snapshot(&self, entity: EntityId, split_frame: i32) -> Option<Snapshot> {
        self.world.run(|v: ObjectQueryViews| {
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
        })
    }

    pub fn split_object(&mut self, object_id: usize, split_frame: i32) -> Option<usize> {
        let entity = self.find_entity(object_id)?;

        let snapshot = self.split_snapshot(entity, split_frame)?;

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

        let mut values = SplitValues {
            transform,
            audio,
            text,
            shape,
        };
        let (keyframes_first, keyframes_second) = keyframes.map_or((None, None), |mut tracks| {
            let second = values.split(&mut tracks, split_frame);
            (Some(tracks), Some(second))
        });
        let SplitValues {
            transform: first_transform,
            audio: first_audio,
            text: first_text,
            shape: first_shape,
        } = values;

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

        let new_id = self.alloc_object_id();

        let new_entity = self.world.add_entity((
            ObjectId(new_id),
            TimeRange {
                start_frame: split_frame,
                end_frame: range.end_frame,
            },
            kind,
            layer,
            scene,
            first_transform,
            first_audio,
            stack_second,
        ));
        self.world
            .add_component(new_entity, (blend_mode_source, TimeRemap::default()));

        if let Some(t) = first_text {
            self.world.add_component(new_entity, t);
        }
        if let Some(s) = first_shape {
            self.world.add_component(new_entity, s);
        }
        if let Some(p) = plugins {
            self.world.add_component(new_entity, p);
        }
        if let Some(mut m) = media {
            let fps = f64::from(self.get_project().fps.max(1));
            // 音声の開始位置はタイムラインのフレーム。
            let offset = source_offset(&m, split_frame.saturating_sub(range.start_frame), fps);
            m.trim_in_frame = m.trim_in_frame.saturating_add(offset);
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

type Snapshot = (
    TimeRange,
    KindId,
    Layer,
    SceneId,
    Transform,
    AudioParams,
    EffectStack,
    Option<TextContent>,
    Option<ShapeParams>,
    Option<PluginParams>,
    Option<MediaSource>,
    Option<KeyframeTracks>,
    BlendMode,
);

/// 分割した後半が始まる時点の値。
struct SplitValues {
    transform: Transform,
    audio: AudioParams,
    text: Option<TextContent>,
    shape: Option<ShapeParams>,
}

impl SplitValues {
    /// `tracks` を `frame` で分け、後半のトラックを返す。値は `frame` の時点へ進める。
    fn split(&mut self, tracks: &mut KeyframeTracks, frame: i32) -> KeyframeTracks {
        let fallback = |key: &str| -> Option<f32> {
            self.transform
                .get_param(key)
                .or_else(|| self.audio.get_param(key))
                .or_else(|| self.text.as_ref().and_then(|t| t.get_param(key)))
                .or_else(|| self.shape.and_then(|s| s.get_param(key)))
        };
        let (second, evaluated) = tracks.split_at(frame, fallback);
        for (key, value) in &evaluated {
            if self.transform.set_param(key, *value) || self.audio.set_param(key, *value) {
                continue;
            }
            if let Some(t) = self.text.as_mut()
                && t.set_param(key, *value)
            {
                continue;
            }
            if let Some(s) = self.shape.as_mut() {
                s.set_param(key, *value);
            }
        }
        second
    }
}
