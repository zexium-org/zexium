use crate::EcsWorld;
use crate::Placement;
use crate::TimelineData;
use crate::effects::EffectStack;
use crate::resources::{LayerStates, SceneResource, TimelineResource};
use shipyard::{Get, IntoIter, UniqueView, UniqueViewMut, View, ViewMut};
use zexium_foundation::components::{
    ClipTarget, GroupControl, KeyframeTracks, KindId, Layer, MediaSource, ObjectId, SceneId,
    TimeRange,
};

impl EcsWorld {
    pub fn update_total_frames(&mut self) {
        self.world.run(
            |mut timeline: UniqueViewMut<TimelineResource>, time_ranges: View<TimeRange>| {
                let max_end = time_ranges.iter().map(|t| t.end_frame).max().unwrap_or(0);
                timeline.total_frames = max_end.max(300);
            },
        );
    }

    pub fn set_current_frame(&mut self, frame: i32) {
        self.world
            .run(|mut timeline: UniqueViewMut<TimelineResource>| {
                timeline.current_frame = frame;
            });
        self.touch();
    }

    pub fn current_frame(&self) -> i32 {
        self.world
            .run(|timeline: UniqueView<TimelineResource>| timeline.current_frame)
    }

    pub fn total_frames(&self) -> i32 {
        self.world
            .run(|timeline: UniqueView<TimelineResource>| timeline.total_frames)
    }

    pub fn layer_count(&self) -> i32 {
        self.world
            .run(|timeline: UniqueView<TimelineResource>| timeline.layer_count)
    }

    pub fn set_zoom(&mut self, scale: f32) {
        self.world
            .run(|mut timeline: UniqueViewMut<TimelineResource>| {
                timeline.zoom_scale = scale.clamp(0.1, 10.0);
            });
        self.touch();
    }

    pub fn zoom(&self) -> f32 {
        self.world
            .run(|timeline: UniqueView<TimelineResource>| timeline.zoom_scale)
    }

    pub fn set_layer_visible(&mut self, layer: usize, visible: bool) {
        self.world
            .run(|mut states: UniqueViewMut<LayerStates>| states.set_visible(layer, visible));
        self.touch();
    }

    pub fn set_layer_locked(&mut self, layer: usize, locked: bool) {
        self.world
            .run(|mut states: UniqueViewMut<LayerStates>| states.set_locked(layer, locked));
        self.touch();
    }

    pub fn layer_states(&self) -> Vec<(bool, bool)> {
        self.world
            .run(|states: UniqueView<LayerStates>| states.0.clone())
    }

    pub fn get_timeline_objects(&self) -> Vec<TimelineData> {
        self.world.run(
            |scenes: UniqueView<SceneResource>,
             object_ids: View<ObjectId>,
             time_ranges: View<TimeRange>,
             kind_ids: View<KindId>,
             layers: View<Layer>,
             scene_ids: View<SceneId>,
             media: View<MediaSource>,
             group_controls: View<GroupControl>,
             clip_targets: View<ClipTarget>| {
                let active = scenes.active_scene;
                let mut objs = Vec::new();
                for (entity, (id, range, kind, layer, scene)) in
                    (&object_ids, &time_ranges, &kind_ids, &layers, &scene_ids)
                        .iter()
                        .with_id()
                {
                    if scene.0 != active {
                        continue;
                    }
                    let (curtain_down, curtain_up) =
                        group_controls.get(entity).ok().map_or((0, 0), |gc| {
                            (signed(gc.layer_count_down), signed(gc.layer_count_up))
                        });
                    let (clip_down, clip_up) = clip_targets
                        .get(entity)
                        .ok()
                        .filter(|ct| ct.enabled)
                        .map_or((0, 0), |ct| {
                            (signed(ct.layer_count_down), signed(ct.layer_count_up))
                        });
                    objs.push(TimelineData {
                        id: i32::try_from(id.0).unwrap_or(i32::MAX),
                        start_frame: range.start_frame,
                        end_frame: range.end_frame,
                        kind: signed(kind.0),
                        layer: layer.0,
                        media_path: media.get(entity).ok().map(|m| m.path.clone()),
                        media_trim_in_frame: media.get(entity).ok().map_or(0, |m| m.trim_in_frame),
                        group_layer_count_down: curtain_down,
                        group_layer_count_up: curtain_up,
                        clip_layer_count_down: clip_down,
                        clip_layer_count_up: clip_up,
                    });
                }
                objs
            },
        )
    }

    fn snap_to_active_scene(&self, frame: i32) -> i32 {
        self.world.run(|scenes: UniqueView<SceneResource>| {
            scenes
                .find(scenes.active_scene)
                .map_or(frame, |s| s.snap_frame(frame))
        })
    }

    fn snap_magnetic(&self, frame: i32, layer: i32, exclude_id: usize) -> i32 {
        let grid_snapped = self.snap_to_active_scene(frame);
        if grid_snapped != frame {
            return grid_snapped;
        }
        let (range, enabled) = self.world.run(|scenes: UniqueView<SceneResource>| {
            scenes
                .find(scenes.active_scene)
                .map_or((0, false), |s| (s.magnetic_snap_range, s.enable_snap))
        });
        if !enabled || range <= 0 {
            return frame;
        }
        let mut candidates = vec![self.current_frame()];
        self.world.run(
            |scenes: UniqueView<SceneResource>,
             object_ids: View<ObjectId>,
             time_ranges: View<TimeRange>,
             layers: View<Layer>,
             scene_ids: View<SceneId>| {
                let active = scenes.active_scene;
                for (id, r, l, s) in (&object_ids, &time_ranges, &layers, &scene_ids).iter() {
                    if s.0 == active && l.0 == layer && id.0 != exclude_id {
                        candidates.push(r.start_frame);
                        candidates.push(r.end_frame);
                    }
                }
            },
        );
        candidates
            .into_iter()
            .map(|c| (c, c.abs_diff(frame)))
            .filter(|&(_, d)| u32::try_from(range).is_ok_and(|range| d <= range))
            .min_by_key(|&(_, d)| d)
            .map_or(frame, |(c, _)| c)
    }

    fn object_layer(&self, object_id: usize) -> Option<i32> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|layers: View<Layer>| layers.get(entity).ok().map(|l| l.0))
    }

    pub fn object_exists(&self, object_id: usize) -> bool {
        self.find_entity(object_id).is_some()
    }

    pub fn move_object(&mut self, object_id: usize, new_start: i32, new_layer: i32) {
        let new_start = self.snap_magnetic(new_start, new_layer, object_id);
        self.place_objects(&[(object_id, new_start, new_layer)]);
    }

    /// スナップせず指定フレームへ配置する。詰め・連動移動で間隔を保つために使う。
    pub fn place_object(&mut self, object_id: usize, new_start: i32, new_layer: i32) {
        self.world.run(
            |object_ids: View<ObjectId>,
             mut time_ranges: ViewMut<TimeRange>,
             mut layers: ViewMut<Layer>,
             mut keyframe_tracks: ViewMut<KeyframeTracks>,
             mut effect_stacks: ViewMut<EffectStack>| {
                for (entity, id) in object_ids.iter().with_id() {
                    if id.0 == object_id {
                        let delta = if let Ok(mut range) = (&mut time_ranges).get(entity) {
                            let dur = range.end_frame.saturating_sub(range.start_frame);
                            let delta = new_start.saturating_sub(range.start_frame);
                            range.start_frame = new_start;
                            range.end_frame = new_start.saturating_add(dur);
                            delta
                        } else {
                            break;
                        };
                        if delta != 0 {
                            if let Ok(mut tracks) = (&mut keyframe_tracks).get(entity) {
                                tracks.shift(delta);
                            }
                            if let Ok(mut stack) = (&mut effect_stacks).get(entity) {
                                for instance in &mut stack.0 {
                                    for param in instance.params.values_mut() {
                                        param.shift_keyframes(delta);
                                    }
                                }
                            }
                        }
                        if let Ok(mut layer) = (&mut layers).get(entity) {
                            layer.0 = new_layer.max(0);
                        }
                        break;
                    }
                }
            },
        );
        self.update_total_frames();
        self.touch();
    }

    pub fn resize_object(&mut self, object_id: usize, new_start: i32, new_end: i32) {
        let layer = self.object_layer(object_id).unwrap_or(0);
        let new_start = self.snap_magnetic(new_start, layer, object_id);
        let new_end = self.snap_magnetic(new_end, layer, object_id);
        self.set_object_span(object_id, new_start, new_end);
    }

    /// スナップせず開始・終了フレームを設定する。同じレイヤーの隣で止まる。
    pub fn set_object_span(&mut self, object_id: usize, new_start: i32, new_end: i32) {
        let (new_start, new_end) = self.bounded_span(object_id, new_start, new_end);
        self.write_span(object_id, new_start, new_end);
    }

    pub(super) fn write_span(&mut self, object_id: usize, new_start: i32, new_end: i32) {
        self.world.run(
            |object_ids: View<ObjectId>,
             mut time_ranges: ViewMut<TimeRange>,
             mut keyframe_tracks: ViewMut<KeyframeTracks>,
             mut effect_stacks: ViewMut<EffectStack>| {
                for (entity, id) in object_ids.iter().with_id() {
                    if id.0 == object_id {
                        let (start, end) = if let Ok(mut range) = (&mut time_ranges).get(entity) {
                            range.start_frame = new_start.max(0);
                            range.end_frame = new_end.max(range.start_frame.saturating_add(1));
                            (range.start_frame, range.end_frame)
                        } else {
                            break;
                        };
                        if let Ok(mut tracks) = (&mut keyframe_tracks).get(entity) {
                            tracks.bind_range(start, end);
                        }
                        if let Ok(mut stack) = (&mut effect_stacks).get(entity) {
                            for instance in &mut stack.0 {
                                for param in instance.params.values_mut() {
                                    param.bind_range(start, end);
                                }
                            }
                        }
                        break;
                    }
                }
            },
        );
        self.update_total_frames();
        self.touch();
    }

    pub fn find_entity(&self, object_id: usize) -> Option<shipyard::EntityId> {
        self.world.run(|object_ids: View<ObjectId>| {
            object_ids
                .iter()
                .with_id()
                .find(|(_, id)| id.0 == object_id)
                .map(|(e, _)| e)
        })
    }

    fn shift_followers(&mut self, followers: &[(usize, Placement)], delta: i32) {
        for &(id, place) in followers {
            self.place_object(id, place.start.saturating_add(delta), place.layer);
        }
    }

    /// 後続を連動させて移動する。後続ごと、手前と重ならない位置で止まる。
    pub fn ripple_move_object(&mut self, object_id: usize, new_start: i32) {
        let Some(layer) = self.object_layer(object_id) else {
            return;
        };
        let Some(old_start) = self.find_entity(object_id).and_then(|e| {
            self.world
                .run(|time_ranges: View<TimeRange>| time_ranges.get(e).ok().map(|r| r.start_frame))
        }) else {
            return;
        };
        let snapped_start = self.snap_magnetic(new_start, layer, object_id);
        let followers = self.followers(object_id, old_start);
        let targets: Vec<(usize, i32, i32)> = followers
            .iter()
            .map(|&(id, place)| {
                let start = place
                    .start
                    .saturating_add(snapped_start.saturating_sub(old_start));
                (id, start, layer)
            })
            .chain([(object_id, snapped_start, layer)])
            .collect();
        self.place_objects(&targets);
    }

    pub fn ripple_resize_object(&mut self, object_id: usize, new_end: i32) {
        let Some((old_start, old_end)) = self.find_entity(object_id).and_then(|e| {
            self.world.run(|time_ranges: View<TimeRange>| {
                time_ranges
                    .get(e)
                    .ok()
                    .map(|r| (r.start_frame, r.end_frame))
            })
        }) else {
            return;
        };
        let Some(layer) = self.object_layer(object_id) else {
            return;
        };
        let longest = self
            .source_length(object_id)
            .map_or(i32::MAX, |length| old_start.saturating_add(length));
        let snapped_end = self
            .snap_magnetic(new_end, layer, object_id)
            .min(longest)
            .max(old_start.saturating_add(1));
        let delta = snapped_end.saturating_sub(old_end);
        // 後続を退かす前なので、隣で止めずに書き込む。
        let followers = self.followers(object_id, old_end);
        self.write_span(object_id, old_start, snapped_end);
        self.shift_followers(&followers, delta);
    }
}

/// 層数と種類番号を画面側の符号付き整数にする。
fn signed(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use crate::EcsWorld;
    use zexium_foundation::components::ShapeParams;

    #[test]
    fn resizing_advances_the_revision() {
        let mut world = EcsWorld::new();
        let id = world.add_shape_object(0, 0, 100, 0, ShapeParams::default());
        let before = world.revision();
        world.set_object_span(id, 10, 50);
        assert!(world.revision() > before);
    }
}
