//! 素材ファイルと参照シーン。クリップの長さは素材の終端を超えない。

use crate::EcsWorld;
use crate::effects::{compute_effect_params_at, playback_rate};
use shipyard::{Get, IntoIter, View, ViewMut};
use zexium_foundation::components::{MediaSource, ObjectId, SceneId, SceneObject, TimeRange};
use zexium_foundation::num;
use zexium_media_runtime::MediaKind;

/// クリップの先頭から `frames` 進む間に、素材が進むフレーム数。動画は素材の fps で数える。
pub fn source_offset(media: &MediaSource, frames: i32, fps: f64) -> i64 {
    let ratio = video_fps(media).map_or(1.0, |source| source / fps);
    num::nearest(f64::from(frames) * ratio)
}

fn video_fps(media: &MediaSource) -> Option<f64> {
    matches!(media.kind, MediaKind::Video)
        .then(|| {
            zexium_media_runtime::cache::global()
                .source_fps(&media.path)
                .ok()
        })
        .flatten()
        .filter(|fps| *fps > 0.0)
}

impl EcsWorld {
    #[must_use]
    pub fn media_source_of(&self, object_id: usize) -> Option<MediaSource> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|media: View<MediaSource>| media.get(entity).ok().cloned())
    }

    #[must_use]
    pub fn scene_target_of(&self, object_id: usize) -> Option<i32> {
        let entity = self.find_entity(object_id)?;
        self.world.run(|objects: View<SceneObject>| {
            objects.get(entity).ok().map(|object| object.target_scene)
        })
    }

    /// `media` を `rate` 倍速で再生できるフレーム数。静止画と、開けない素材は `None`。
    #[must_use]
    pub fn media_length(&self, media: &MediaSource, rate: f64) -> Option<i32> {
        let seconds = zexium_media_runtime::cache::global().duration(&media.path)?;
        let fps = f64::from(self.get_project().fps.max(1));
        // 動画の開始位置は素材の、音声の開始位置はタイムラインのフレーム。
        let trim = num::wide_signed(media.trim_in_frame) / video_fps(media).unwrap_or(fps);
        let frames = (seconds - trim) * fps / rate.abs();
        // 誤差で最後の 1 フレームを落とさない。
        (rate != 0.0).then(|| num::trunc_i32(frames + 1e-6).max(1))
    }

    /// `scene_id` の末尾までのフレーム数。空のシーンは `None`。
    #[must_use]
    pub fn scene_length(&self, scene_id: i32) -> Option<i32> {
        self.world
            .run(|scenes: View<SceneId>, ranges: View<TimeRange>| {
                (&scenes, &ranges)
                    .iter()
                    .filter(|(scene, _)| scene.0 == scene_id)
                    .map(|(_, range)| range.end_frame)
                    .max()
            })
    }

    /// オブジェクトの長さの上限。制限する素材が無いか、再生位置を指定した素材は `None`。
    #[must_use]
    pub fn source_length(&self, object_id: usize) -> Option<i32> {
        if let Some(target) = self.scene_target_of(object_id) {
            return self.scene_length(target);
        }
        let media = self.media_source_of(object_id)?;
        let remap = self.time_remap_of(object_id);
        if remap.freeze_frame.is_some() || !remap.keyframes.is_empty() {
            return None;
        }
        let rate = if matches!(media.kind, MediaKind::Audio) {
            let entity = self.find_entity(object_id)?;
            let start = self
                .world
                .run(|ranges: View<TimeRange>| ranges.get(entity).ok().map(|r| r.start_frame))?;
            self.world
                .run(|stacks: View<crate::effects::EffectStack>| {
                    stacks
                        .get(entity)
                        .ok()
                        .map(|stack| playback_rate(&compute_effect_params_at(stack, start, self)))
                })
                .map_or(1.0, f64::from)
        } else {
            1.0
        };
        self.media_length(&media, rate)
    }

    /// 全シーンの、素材より長くなったオブジェクトの末尾を戻す。
    pub fn clamp_to_sources(&mut self) {
        // シーンが縮むと参照元も縮むため、変化が無くなるまで繰り返す。参照は循環しない。
        loop {
            let overlong: Vec<(usize, i32, i32)> = self
                .sourced_spans()
                .into_iter()
                .filter_map(|(id, start, end)| {
                    let length = self.source_length(id)?;
                    (end.saturating_sub(start) > length)
                        .then(|| (id, start, start.saturating_add(length)))
                })
                .collect();
            if overlong.is_empty() {
                return;
            }
            for (id, start, end) in overlong {
                self.write_span(id, start, end);
            }
        }
    }

    /// 素材か参照シーンを持つ全オブジェクトの id と区間。
    fn sourced_spans(&self) -> Vec<(usize, i32, i32)> {
        self.world.run(
            |ids: View<ObjectId>,
             ranges: View<TimeRange>,
             media: View<MediaSource>,
             scenes: View<SceneObject>| {
                (&ids, &ranges)
                    .iter()
                    .with_id()
                    .filter(|&(entity, _)| media.get(entity).is_ok() || scenes.get(entity).is_ok())
                    .map(|(_, (id, range))| (id.0, range.start_frame, range.end_frame))
                    .collect()
            },
        )
    }

    /// 素材ファイルを変え、先頭から使う長さにする。
    pub fn set_media_path(&mut self, object_id: usize, path: std::path::PathBuf) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut media: ViewMut<MediaSource>| {
            if let Ok(mut media) = (&mut media).get(entity) {
                media.path = path;
                media.trim_in_frame = 0;
            }
        });
        self.fit_to_source(object_id);
    }

    /// 参照シーンを変え、その長さにする。
    pub fn set_scene_target(&mut self, object_id: usize, scene_id: i32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut objects: ViewMut<SceneObject>| {
            if let Ok(mut object) = (&mut objects).get(entity) {
                object.target_scene = scene_id;
            }
        });
        self.fit_to_source(object_id);
    }

    /// 長さを素材に合わせる。同じレイヤーの隣では止まる。
    fn fit_to_source(&mut self, object_id: usize) {
        let start = self
            .get_timeline_objects()
            .iter()
            .find(|object| usize::try_from(object.id) == Ok(object_id))
            .map(|object| object.start_frame);
        if let (Some(start), Some(length)) = (start, self.source_length(object_id)) {
            self.set_object_span(object_id, start, start.saturating_add(length));
        }
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use crate::EcsWorld;
    use zexium_foundation::components::ShapeParams;

    fn span(world: &EcsWorld, id: usize) -> (i32, i32) {
        let object = world
            .get_timeline_objects()
            .into_iter()
            .find(|object| usize::try_from(object.id) == Ok(id))
            .unwrap();
        (object.start_frame, object.end_frame)
    }

    /// 長さ `length` の内容を持つシーン。
    fn scene(world: &mut EcsWorld, length: i32) -> i32 {
        let id = world.add_scene("sub");
        world.switch_scene(id);
        world.add_shape_object(0, length, 100, 0, ShapeParams::default());
        world.switch_scene(0);
        id
    }

    #[test]
    fn a_scene_object_never_outlasts_its_scene() {
        let mut world = EcsWorld::new();
        let (short, long) = (scene(&mut world, 40), scene(&mut world, 200));
        let id = world.add_scene_object(100, 40, 100, 0, short);
        world.set_object_span(id, 100, 500);
        assert_eq!(span(&world, id), (100, 140));
        world.set_object_span(id, 10, 140);
        assert_eq!(span(&world, id), (100, 140));
        world.ripple_resize_object(id, 500);
        assert_eq!(span(&world, id), (100, 140));
        world.set_scene_target(id, long);
        assert_eq!(span(&world, id), (100, 300));
        world.set_scene_target(id, short);
        assert_eq!(span(&world, id), (100, 140));
    }

    #[test]
    fn shortening_a_nested_scene_shortens_every_referrer() {
        let mut world = EcsWorld::new();
        let inner = scene(&mut world, 200);
        let outer = world.add_scene("outer");
        world.switch_scene(outer);
        let nested = world.add_scene_object(0, 200, 100, 0, inner);
        world.switch_scene(0);
        let top = world.add_scene_object(0, 200, 100, 0, outer);

        world.switch_scene(inner);
        let content = world.get_timeline_objects().first().unwrap().id;
        world.set_object_span(usize::try_from(content).unwrap(), 0, 50);
        world.clamp_to_sources();

        world.switch_scene(outer);
        assert_eq!(span(&world, nested), (0, 50));
        world.switch_scene(0);
        assert_eq!(span(&world, top), (0, 50));
    }
}
