//! 移動中の吸着。

use super::Point;
use crate::style::Rect;
use zexium_foundation::lane;

/// 吸着する画面上の距離。
const REACH: f32 = 6.0;

/// 吸着先の、軸ごとの座標。
#[derive(Debug, Clone, Default)]
pub(super) struct Targets([Vec<f32>; 2]);

impl Targets {
    /// 画像の端と中央。
    pub(super) fn of([x, y, w, h]: Rect) -> Self {
        let mut targets = Self::default();
        targets.add([[x, y], [x + w, y + h]]);
        targets
    }

    /// 矩形の端と中央を加える。
    pub(super) fn add(&mut self, [min, max]: [Point; 2]) {
        for (axis, lines) in self.0.iter_mut().enumerate() {
            lines.extend(edges(lane::of2(min, axis), lane::of2(max, axis)));
        }
    }

    /// `axis` で `[min, max]` の端か中央が届く吸着先。返すのは補正量と吸着先の座標。
    pub(super) fn nearest(&self, axis: usize, min: f32, max: f32) -> Option<(f32, f32)> {
        self.0
            .get(axis)
            .into_iter()
            .flatten()
            .flat_map(|&line| edges(min, max).map(|edge| (line - edge, line)))
            .filter(|(shift, _)| shift.abs() <= REACH)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    }
}

const fn edges(min: f32, max: f32) -> [f32; 3] {
    [min, f32::midpoint(min, max), max]
}
