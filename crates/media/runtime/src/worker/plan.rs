//! 復号ワーカーが次に作るコマを決める。

/// 要求されたコマより先に用意する数。`AHEAD + BLOCK + 1` は下の表明と揃える。
const AHEAD: i64 = 8;
/// 逆方向に動かすとき、目的のコマより手前を通過しながら残す数。
const BLOCK: i64 = 16;
/// 目的のコマまで遠いとき、途中経過を出す間隔。
const STRIDE: i64 = 20;
const _: () = assert!(zexium_media_api::VIDEO_TEXTURE_POOL_CAPACITY > 8 + 16 + 1);

/// 利用者が見ている位置と、動かしている向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Want {
    pub(super) target: i64,
    pub(super) reverse: bool,
}

impl Want {
    pub(super) const fn new(target: i64) -> Self {
        Self {
            target,
            reverse: false,
        }
    }

    /// 少しだけ戻る移動が続く間を、逆方向とみなす。
    pub(super) fn moved_to(self, target: i64) -> Self {
        let reverse = match self.target - target {
            0 => self.reverse,
            back => (1..=BLOCK).contains(&back),
        };
        Self { target, reverse }
    }

    /// 次に必要なコマ。`has` は用意済みかを返す。
    pub(super) fn goal(self, total: i64, has: impl Fn(i64) -> bool) -> Option<Goal> {
        let missing = |step: i64, offsets: std::ops::RangeInclusive<i64>| {
            offsets
                .map(|offset| self.target + offset * step)
                .find(|&index| (0..total).contains(&index) && !has(index))
        };
        let goal = |keep_before| move |index| Goal { index, keep_before };
        // 逆方向は手前のまとまりを読むのに時間がかかるため、早めに始める。
        if self.reverse {
            return missing(-1, 0..=BLOCK).map(goal(true));
        }
        // 前方がそろったら、逆向きに動かし始めても止まらないよう、手前も用意する。
        missing(1, 0..=AHEAD)
            .map(goal(false))
            .or_else(|| missing(-1, 1..=AHEAD).map(goal(true)))
    }
}

/// 復号して残すコマ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Goal {
    pub(super) index: i64,
    /// 手前の `BLOCK` コマも、通過しながら残す。
    keep_before: bool,
}

impl Goal {
    /// このコマへ向けて次に復号するコマ。`position` はデコーダが最後に出したコマ、
    /// `key` は `index` 以前で最も近いキーフレーム。
    pub(super) fn step(self, position: Option<i64>, key: i64) -> i64 {
        let goal = self.index;
        let Some(position) = position.filter(|p| (key..goal).contains(p)) else {
            // キーフレームはすぐに出せるので、まず見せる。
            return if position == Some(goal) { goal } else { key };
        };
        let window = if self.keep_before {
            (goal - BLOCK).max(key)
        } else {
            goal
        };
        if position < window {
            (position + STRIDE).min(window)
        } else {
            position + 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(keep_before: bool, mut position: Option<i64>, key: i64, index: i64) -> Vec<i64> {
        let goal = Goal { index, keep_before };
        let mut steps = Vec::new();
        while position != Some(index) {
            let next = goal.step(position, key);
            steps.push(next);
            position = Some(next);
        }
        steps
    }

    fn goal_of(want: Want, has: impl Fn(i64) -> bool) -> Option<(i64, bool)> {
        want.goal(200, has).map(|g| (g.index, g.keep_before))
    }

    #[test]
    fn a_far_frame_is_reached_through_previews_from_the_keyframe() {
        assert_eq!(path(false, None, 100, 150), [100, 120, 140, 150]);
        // 同じ区間の後ろへは、戻らずに進む。
        assert_eq!(path(false, Some(145), 100, 150), [150]);
        // 通り過ぎた場合はキーフレームから。
        assert_eq!(path(false, Some(145), 100, 130), [100, 120, 130]);
    }

    #[test]
    fn frames_before_the_goal_are_kept_when_asked() {
        let steps = path(true, None, 100, 150);
        assert_eq!((*steps.get(..3).unwrap()), [100, 120, 134]);
        assert_eq!((*steps.get(3..).unwrap()), (135..=150).collect::<Vec<_>>());
    }

    #[test]
    fn only_small_backward_moves_are_reverse() {
        assert!(Want::new(151).moved_to(150).reverse);
        assert!(!Want::new(100).moved_to(101).reverse);
        assert!(!Want::new(500).moved_to(100).reverse);
        assert!(Want::new(100).moved_to(98).moved_to(98).reverse);
    }

    #[test]
    fn missing_frames_are_filled_toward_travel_first() {
        let reverse = Want::new(160).moved_to(159);
        assert_eq!(goal_of(reverse, |i| i >= 147), Some((146, true)));
        assert_eq!(goal_of(Want::new(150), |_| false), Some((150, false)));
        assert_eq!(goal_of(Want::new(150), |i| i >= 150), Some((149, true)));
        assert_eq!(goal_of(Want::new(150), |i| i >= 142), None);
        assert_eq!(goal_of(Want::new(199), |i| i >= 191), None);
    }
}
