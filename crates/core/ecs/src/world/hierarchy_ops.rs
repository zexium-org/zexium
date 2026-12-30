use crate::EcsWorld;
use crate::systems::{is_camera_kind, is_light_kind};
use shipyard::{Get, View};
use zexium_foundation::components::{BlendMode, KindId, ParentRef, TimeRemap, TrackMatte};

impl EcsWorld {
    /// 参照先の妥当性は呼び出し元が [`Self::parent_candidates`] で確かめる。
    pub fn set_parent(&mut self, object_id: usize, parent_id: Option<usize>) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        match parent_id {
            Some(parent) => self.world.add_component(entity, ParentRef(parent)),
            None => {
                self.world.remove::<(ParentRef,)>(entity);
            }
        }
        self.touch();
    }

    pub fn parent_of(&self, object_id: usize) -> Option<usize> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|parents: View<ParentRef>| parents.get(entity).ok().map(|p| p.0))
    }

    /// 参照先の妥当性は呼び出し元が [`Self::matte_candidates`] で確かめる。
    pub fn set_track_matte(&mut self, object_id: usize, matte: Option<TrackMatte>) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        match matte {
            Some(matte) => self.world.add_component(entity, matte),
            None => {
                self.world.remove::<(TrackMatte,)>(entity);
            }
        }
        self.touch();
    }

    pub fn track_matte_of(&self, object_id: usize) -> Option<TrackMatte> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|mattes: View<TrackMatte>| mattes.get(entity).ok().copied())
    }

    /// `object_id` の親にできるオブジェクト。
    pub fn parent_candidates(&self, object_id: usize) -> Vec<usize> {
        self.link_candidates(object_id, |id| self.parent_of(id))
    }

    /// `object_id` の型にできるオブジェクト。制御用のオブジェクトは絵を持たない。
    pub fn matte_candidates(&self, object_id: usize) -> Vec<usize> {
        let mut ids =
            self.link_candidates(object_id, |id| self.track_matte_of(id).map(|m| m.source));
        ids.retain(|&id| self.get_group_control(id).is_none() && !self.get_clip_target(id).enabled);
        ids
    }

    /// 場面上の位置を持ち、`next` を辿っても `object_id` へ戻らないもの。
    fn link_candidates(
        &self,
        object_id: usize,
        next: impl Fn(usize) -> Option<usize>,
    ) -> Vec<usize> {
        if !self.is_placed(object_id) {
            return Vec::new();
        }
        let objects = self.object_ids();
        objects
            .iter()
            .copied()
            .filter(|&id| id != object_id && self.is_placed(id))
            .filter(|&id| {
                std::iter::successors(Some(id), |&at| next(at))
                    .take(objects.len().saturating_add(1))
                    .all(|at| at != object_id)
            })
            .collect()
    }

    /// 画面上の位置を持つか。音声・カメラ・照明は持たない。
    fn is_placed(&self, object_id: usize) -> bool {
        let Some(entity) = self.find_entity(object_id) else {
            return false;
        };
        !self.is_audio_object(object_id)
            && self.world.run(|kinds: View<KindId>| {
                kinds
                    .get(entity)
                    .is_ok_and(|kind| !is_camera_kind(kind.0) && !is_light_kind(kind.0))
            })
    }

    /// 場面内のオブジェクト id。
    fn object_ids(&self) -> Vec<usize> {
        self.get_timeline_objects()
            .iter()
            .filter_map(|object| usize::try_from(object.id).ok())
            .collect()
    }

    /// 存在しない相手への参照を外す。
    pub(crate) fn drop_dangling_links(&mut self) {
        let ids = self.object_ids();
        for &id in &ids {
            if self.parent_of(id).is_some_and(|p| !ids.contains(&p)) {
                self.set_parent(id, None);
            }
            if self
                .track_matte_of(id)
                .is_some_and(|m| !ids.contains(&m.source))
            {
                self.set_track_matte(id, None);
            }
        }
    }

    pub fn set_blend_mode(&mut self, object_id: usize, mode: BlendMode) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.add_component(entity, mode);
        self.touch();
    }

    pub fn blend_mode_of(&self, object_id: usize) -> BlendMode {
        let Some(entity) = self.find_entity(object_id) else {
            return BlendMode::default();
        };
        self.world
            .run(|modes: View<BlendMode>| modes.get(entity).copied().unwrap_or_default())
    }

    pub fn set_time_remap(&mut self, object_id: usize, remap: TimeRemap) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.add_component(entity, remap);
        self.touch();
    }

    pub fn time_remap_of(&self, object_id: usize) -> TimeRemap {
        let Some(entity) = self.find_entity(object_id) else {
            return TimeRemap::default();
        };
        self.world
            .run(|remaps: View<TimeRemap>| remaps.get(entity).cloned().unwrap_or_default())
    }
}
