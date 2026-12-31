//! 配置。同じレイヤーのオブジェクトは時間が重ならない。
//!
//! 移動と追加は最も近い空きへ寄せ、長さの変更は隣で止める。

use crate::EcsWorld;

/// タイムライン上の区間。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub start: i32,
    pub end: i32,
    pub layer: i32,
}

impl Placement {
    const fn overlaps(self, other: Self) -> bool {
        let Self { start, end, .. } = other;
        self.layer == other.layer && self.start < end && start < self.end
    }

    #[must_use]
    pub const fn shifted(self, frames: i32) -> Self {
        Self {
            start: self.start.saturating_add(frames),
            end: self.end.saturating_add(frames),
            ..self
        }
    }
}

impl EcsWorld {
    fn placements(&self) -> Vec<(usize, Placement)> {
        self.get_timeline_objects()
            .iter()
            .filter_map(|object| {
                Some((
                    usize::try_from(object.id).ok()?,
                    Placement {
                        start: object.start_frame,
                        end: object.end_frame,
                        layer: object.layer,
                    },
                ))
            })
            .collect()
    }

    fn placement_of(&self, object_id: usize) -> Option<Placement> {
        self.placements()
            .into_iter()
            .find(|&(id, _)| id == object_id)
            .map(|(_, place)| place)
    }

    /// `moving` の並びを保ったまま、0 以降で他と重ならない最も近い位置までの移動量。
    /// `ignored` は移動するオブジェクト自身。
    #[must_use]
    pub fn free_shift(&self, moving: &[Placement], ignored: &[usize]) -> i32 {
        let Some(first) = moving.iter().map(|place| place.start).min() else {
            return 0;
        };
        let floor = first.saturating_neg();
        let others = self.placements();
        let mut blocked: Vec<(i32, i32)> = others
            .iter()
            .filter(|(id, _)| !ignored.contains(id))
            .flat_map(|&(_, other)| {
                moving
                    .iter()
                    .filter(move |place| place.layer == other.layer)
                    .map(move |place| {
                        (
                            other.start.saturating_sub(place.end).saturating_add(1),
                            other.end.saturating_sub(place.start).saturating_sub(1),
                        )
                    })
            })
            .filter(|(low, high)| low <= high)
            .chain([(i32::MIN, floor.saturating_sub(1))])
            .collect();
        blocked.sort_unstable();
        let mut merged: Vec<(i32, i32)> = Vec::with_capacity(blocked.len());
        for (low, high) in blocked {
            match merged.last_mut() {
                Some(last) if low <= last.1.saturating_add(1) => last.1 = last.1.max(high),
                _ => merged.push((low, high)),
            }
        }
        let Some(&(low, high)) = merged.iter().find(|(low, high)| *low <= 0 && 0 <= *high) else {
            return 0;
        };
        let after = high.saturating_add(1);
        match low.checked_sub(1) {
            Some(before) if before.unsigned_abs() < after.unsigned_abs() => before,
            _ => after,
        }
    }

    /// `object_id` の長さを変える先を、同じレイヤーの隣と素材の長さで止めた区間。
    #[must_use]
    pub fn bounded_span(&self, object_id: usize, start: i32, end: i32) -> (i32, i32) {
        let Some(current) = self.placement_of(object_id) else {
            return (start, end);
        };
        let others = self.placements();
        let neighbors = || {
            others
                .iter()
                .filter(|&&(id, other)| id != object_id && other.layer == current.layer)
                .map(|&(_, other)| other)
        };
        let lower = neighbors()
            .filter(|other| other.end <= current.start)
            .map(|other| other.end)
            .max()
            .unwrap_or(0);
        let upper = neighbors()
            .filter(|other| other.start >= current.end)
            .map(|other| other.start)
            .min()
            .unwrap_or(i32::MAX);
        let start = start.max(lower).min(upper.saturating_sub(1));
        let end = end.min(upper).max(start.saturating_add(1));
        match self.source_length(object_id) {
            // 先頭を引き伸ばした場合は先頭を、他は末尾を戻す。
            Some(length) if end.saturating_sub(start) > length => {
                if start != current.start && end == current.end {
                    (end.saturating_sub(length), end)
                } else {
                    (start, start.saturating_add(length))
                }
            }
            _ => (start, end),
        }
    }

    /// `object_id` と、同じレイヤーで `from` 以降に始まる他のオブジェクト。
    #[must_use]
    pub fn followers(&self, object_id: usize, from: i32) -> Vec<(usize, Placement)> {
        let Some(layer) = self.placement_of(object_id).map(|place| place.layer) else {
            return Vec::new();
        };
        self.placements()
            .into_iter()
            .filter(|&(id, place)| id != object_id && place.layer == layer && place.start >= from)
            .collect()
    }

    /// `(id, 開始, レイヤー)` の間隔を保って置く。重なる場合は全体を左右へ寄せる。
    /// 指定どうしが重なる場合は何も動かさず `false`。
    pub fn place_objects(&mut self, targets: &[(usize, i32, i32)]) -> bool {
        let moving: Vec<(usize, Placement)> = targets
            .iter()
            .filter_map(|&(id, start, layer)| {
                let current = self.placement_of(id)?;
                let end = start.saturating_add(current.end.saturating_sub(current.start));
                let layer = layer.max(0);
                Some((id, Placement { start, end, layer }))
            })
            .collect();
        let collides = moving.iter().any(|(id, place)| {
            moving
                .iter()
                .any(|(other_id, other)| id != other_id && place.overlaps(*other))
        });
        if collides {
            return false;
        }
        let ids: Vec<usize> = moving.iter().map(|&(id, _)| id).collect();
        let places: Vec<Placement> = moving.iter().map(|&(_, place)| place).collect();
        let shift = self.free_shift(&places, &ids);
        for (id, place) in moving {
            self.place_object(id, place.start.saturating_add(shift), place.layer);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{EcsWorld, Placement};
    use zexium_foundation::components::ShapeParams;

    fn add(world: &mut EcsWorld, start: i32, duration: i32) -> usize {
        world.add_shape_object(start, duration, 100, 0, ShapeParams::default())
    }

    fn span(world: &EcsWorld, id: usize) -> (i32, i32) {
        let place = world.placement_of(id).unwrap();
        (place.start, place.end)
    }

    #[test]
    fn a_move_onto_another_object_lands_on_the_nearest_free_side() {
        let mut world = EcsWorld::new();
        add(&mut world, 100, 100);
        let id = add(&mut world, 300, 50);
        world.place_objects(&[(id, 120, 0)]);
        assert_eq!(span(&world, id), (50, 100));
        world.place_objects(&[(id, 180, 0)]);
        assert_eq!(span(&world, id), (200, 250));
    }

    #[test]
    fn a_gap_too_small_and_the_origin_are_skipped() {
        let mut world = EcsWorld::new();
        add(&mut world, 20, 100);
        add(&mut world, 130, 100);
        let place = Placement {
            start: 10,
            end: 60,
            layer: 0,
        };
        assert_eq!(world.free_shift(&[place], &[]), 220);
    }

    #[test]
    fn resizing_stops_at_the_neighbors() {
        let mut world = EcsWorld::new();
        add(&mut world, 0, 50);
        let id = add(&mut world, 60, 40);
        add(&mut world, 120, 40);
        world.set_object_span(id, 10, 500);
        assert_eq!(span(&world, id), (50, 120));
    }
}
