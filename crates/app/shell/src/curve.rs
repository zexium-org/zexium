//! イージング曲線の編集状態と、画面上の座標の対応。

use std::collections::BTreeSet;
use zexium_foundation::lane;

use zexium_actions::{AnyAction, PropertyAction, TrackRef};
use zexium_easing_standard::{
    CurveKind, CurvePath, EasingPayload, Shape, Side, encode_payload, parse_payload,
};
use zexium_ecs::EcsWorld;
use zexium_foundation::types::Keyframe;

use crate::properties;
use crate::style::Rect;

pub mod view;

#[cfg(test)]
mod tests;

/// アンカーと、ハンドルの先端をつかめる距離 (px)。
const REACH: f32 = 7.0;
/// 吸着する格子の間隔。
pub const SNAP: f32 = 0.05;

type Point = [f32; 2];

/// `target` の `frame` から始まる区間へ `payload` を書く編集。
fn write(target: &TrackRef, key: &Keyframe, payload: &EasingPayload) -> AnyAction {
    AnyAction::Property(PropertyAction::SetKeyframe {
        target: target.clone(),
        frame: key.frame,
        value: key.value,
        engine_id: properties::zexium_easing_id().to_owned(),
        engine_payload: encode_payload(payload),
    })
}

/// 現在の区間の始点へイージングを付ける編集。
pub fn easing_action(world: &EcsWorld, target: &TrackRef, kind: CurveKind) -> Option<AnyAction> {
    let keys = properties::keys(world, target);
    let key = keys.get(properties::section(&keys, world.current_frame()))?;
    let payload = EasingPayload {
        kind,
        ..parse_payload(&key.engine_payload)
    };
    Some(write(target, key, &payload))
}

/// グラフに表示している曲線の範囲。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    x: [f32; 2],
    y: [f32; 2],
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: [-0.05, 1.05],
            y: [-0.25, 1.25],
        }
    }
}

impl Viewport {
    pub(crate) fn screen(&self, [left, top, w, h]: Rect, [x, y]: Point) -> Point {
        [
            ((x - self.x[0]) / (self.x[1] - self.x[0])).mul_add(w, left),
            ((y - self.y[0]) / (self.y[1] - self.y[0])).mul_add(-h, top + h),
        ]
    }

    pub(crate) fn curve(&self, [left, top, w, h]: Rect, [x, y]: Point) -> Point {
        [
            f32::mul_add((x - left) / w.max(1.0), self.x[1] - self.x[0], self.x[0]),
            f32::mul_add((top + h - y) / h.max(1.0), self.y[1] - self.y[0], self.y[0]),
        ]
    }

    /// `at` の指す点を動かさず、表示の幅を `factor` 倍にする。
    pub(crate) fn zoom(&mut self, rect: Rect, at: Point, factor: f32) {
        let pivot = self.curve(rect, at);
        for (range, pivot) in [&mut self.x, &mut self.y].into_iter().zip(pivot) {
            let width = (range[1] - range[0]).max(1e-3);
            let factor = factor.clamp(0.02 / width, 20.0 / width);
            *range = range.map(|end| f32::mul_add(end - pivot, factor, pivot));
        }
    }

    /// 画面上の移動量だけ表示をずらす。
    pub(crate) fn pan(&mut self, [_, _, w, h]: Rect, [dx, dy]: Point) {
        let x = -dx / w.max(1.0) * (self.x[1] - self.x[0]);
        let y = dy / h.max(1.0) * (self.y[1] - self.y[0]);
        self.x = self.x.map(|v| v + x);
        self.y = self.y.map(|v| v + y);
    }

    /// 曲線全体が収まる範囲。
    pub(crate) fn fit(payload: &EasingPayload) -> Self {
        let (low, high) = (0..=200u8)
            .map(|i| zexium_easing_standard::ease(payload, f32::from(i) / 200.0))
            .fold((0.0f32, 1.0f32), |(low, high), y| (low.min(y), high.max(y)));
        let margin = (high - low) * 0.15;
        Self {
            y: [low - margin, high + margin],
            ..Self::default()
        }
    }
}

/// ポインタが指すもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Node(usize),
    Handle(usize, Side),
}

/// `index` の `side` にハンドルがあるか。隣の区間がベジェの場合に限る。
pub fn has_handle(path: &CurvePath, index: usize, side: Side) -> bool {
    let segment = match side {
        Side::Arrive => index.checked_sub(1),
        Side::Leave => Some(index),
    };
    segment
        .filter(|&s| s + 1 < path.nodes().len())
        .is_some_and(|s| {
            path.nodes()
                .get(s)
                .is_some_and(|n| n.shape == Shape::Bezier)
        })
}

/// ハンドルの先端。区間の外へは出ない。
pub fn handle_tip(path: &CurvePath, index: usize, side: Side) -> Option<Point> {
    if !has_handle(path, index, side) {
        return None;
    }
    match side {
        Side::Arrive => Some(path.controls(index - 1)?[2]),
        Side::Leave => Some(path.controls(index)?[1]),
    }
}

fn near(a: Point, b: Point) -> Option<f32> {
    let distance = (a[0] - b[0]).hypot(a[1] - b[1]);
    (distance <= REACH).then_some(distance)
}

/// ハンドルは選択中のアンカーのものだけを出し、アンカーより先につかむ。
pub fn hit(
    path: &CurvePath,
    selected: &BTreeSet<usize>,
    viewport: &Viewport,
    rect: Rect,
    at: Point,
) -> Option<Hit> {
    let closest = |found: Vec<(Hit, f32)>| {
        found
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(hit, _)| hit)
    };
    let handles = selected
        .iter()
        .flat_map(|&index| [(index, Side::Arrive), (index, Side::Leave)])
        .filter_map(|(index, side)| {
            let tip = viewport.screen(rect, handle_tip(path, index, side)?);
            Some((Hit::Handle(index, side), near(tip, at)?))
        })
        .collect();
    closest(handles).or_else(|| {
        let nodes = path
            .nodes()
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                Some((Hit::Node(index), near(viewport.screen(rect, node.at), at)?))
            })
            .collect();
        closest(nodes)
    })
}

/// グラフ上のドラッグ。開始時の状態を持ち、何度適用しても同じ結果になる。
#[derive(Debug, Clone)]
pub enum CurveDrag {
    Nodes {
        start: CurvePath,
        grabbed: usize,
        from: Point,
    },
    Handle {
        start: CurvePath,
        index: usize,
        side: Side,
    },
    Marquee {
        from: Point,
        to: Point,
        keep: BTreeSet<usize>,
    },
    Pan {
        last: Point,
    },
}

/// ドラッグ中の修飾キー。
#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    /// 移動を大きい方の軸に限る。
    pub(crate) straight: bool,
    /// ハンドルの左右の結びを解く。
    pub(crate) broken: bool,
}

pub struct CurveEditor {
    pub(crate) target: TrackRef,
    /// 編集中の区間の始点。
    pub(crate) frame: i32,
    /// 対象を持つプロジェクト。
    pub(crate) project: u64,
    pub(crate) selected: BTreeSet<usize>,
    pub(crate) viewport: Viewport,
    pub(crate) drag: Option<CurveDrag>,
    /// ドラッグを履歴のまとまりにしたか。
    pub(crate) grouped: bool,
    pub(crate) snap: bool,
    /// プリセットの名前の欄。
    pub(crate) name: String,
    /// 直前に描いたグラフの矩形。
    pub(crate) rect: Rect,
}

impl CurveEditor {
    pub(crate) fn open(world: &EcsWorld, project: u64, target: TrackRef) -> Option<Self> {
        let keys = properties::keys(world, &target);
        // 終点の区間は無いため、最後の中間点では手前の区間を開く。
        let at = properties::section(&keys, world.current_frame()).min(keys.len().checked_sub(2)?);
        let key = keys.get(at)?;
        Some(Self {
            viewport: Viewport::fit(&parse_payload(&key.engine_payload)),
            frame: key.frame,
            target,
            project,
            selected: BTreeSet::new(),
            drag: None,
            grouped: false,
            snap: false,
            name: String::new(),
            rect: [0.0; 4],
        })
    }

    /// 区間の始点と終点。中間点が消えた場合は `None`。
    pub(crate) fn section(&self, world: &EcsWorld) -> Option<(Keyframe, Keyframe)> {
        let mut keys = properties::keys(world, &self.target).into_iter();
        let start = keys.by_ref().find(|key| key.frame == self.frame)?;
        Some((start, keys.next()?))
    }

    pub(crate) fn payload(&self, world: &EcsWorld) -> Option<EasingPayload> {
        Some(parse_payload(&self.section(world)?.0.engine_payload))
    }

    pub(crate) fn path(&self, world: &EcsWorld) -> Option<CurvePath> {
        Some(CurvePath::from_kind(&self.payload(world)?.kind))
    }

    /// `change` を加えた内容を書く編集。変わらなければ `None`。
    pub(crate) fn change(
        &self,
        world: &EcsWorld,
        change: impl FnOnce(&mut EasingPayload),
    ) -> Option<AnyAction> {
        let (key, _) = self.section(world)?;
        let mut payload = parse_payload(&key.engine_payload);
        let before = encode_payload(&payload);
        change(&mut payload);
        (encode_payload(&payload) != before).then(|| write(&self.target, &key, &payload))
    }

    /// パスの形を変える編集。
    pub(crate) fn reshape(
        &self,
        world: &EcsWorld,
        change: impl FnOnce(&mut CurvePath),
    ) -> Option<AnyAction> {
        self.change(world, |payload| {
            let before = CurvePath::from_kind(&payload.kind);
            let mut path = before.clone();
            change(&mut path);
            if path != before {
                payload.kind = CurveKind::Path { path };
            }
        })
    }

    fn snapped(&self, at: Point) -> Point {
        if self.snap {
            at.map(|v| (v / SNAP).round() * SNAP)
        } else {
            at
        }
    }

    /// ポインタが `at` にあるときの編集。
    pub(crate) fn drag_to(
        &mut self,
        world: &EcsWorld,
        at: Point,
        keys: Modifiers,
    ) -> Option<AnyAction> {
        let pointer = self.viewport.curve(self.rect, at);
        match self.drag.as_mut()? {
            CurveDrag::Pan { last } => {
                let delta = [at[0] - last[0], at[1] - last[1]];
                *last = at;
                self.viewport.pan(self.rect, delta);
                None
            }
            CurveDrag::Marquee { from, to, keep } => {
                *to = at;
                let [a, b] = [*from, at].map(|p| self.viewport.curve(self.rect, p));
                let inside = |axis: usize, v: f32| {
                    let (from, to) = (lane::of2(a, axis), lane::of2(b, axis));
                    (from.min(to)..=from.max(to)).contains(&v)
                };
                let mut selected = keep.clone();
                let path = self.path(world)?;
                selected.extend(
                    path.nodes()
                        .iter()
                        .enumerate()
                        .filter(|(_, node)| inside(0, node.at[0]) && inside(1, node.at[1]))
                        .map(|(index, _)| index),
                );
                self.selected = selected;
                None
            }
            CurveDrag::Nodes {
                start,
                grabbed,
                from,
            } => {
                let (start, grabbed, from) = (start.clone(), *grabbed, *from);
                let origin = start.nodes().get(grabbed)?.at;
                let from = self.viewport.curve(self.rect, from);
                let mut to = [
                    origin[0] + pointer[0] - from[0],
                    origin[1] + pointer[1] - from[1],
                ];
                to = self.snapped(to);
                let mut delta = [to[0] - origin[0], to[1] - origin[1]];
                if keys.straight {
                    let px = self.viewport.screen(self.rect, to);
                    let o = self.viewport.screen(self.rect, origin);
                    let minor = usize::from((px[0] - o[0]).abs() > (px[1] - o[1]).abs());
                    if let Some(value) = delta.get_mut(minor) {
                        *value = 0.0;
                    }
                }
                let mut path = start;
                path.translate(&self.selected, delta);
                self.reshape(world, |current| *current = path)
            }
            CurveDrag::Handle { start, index, side } => {
                let (mut path, index, side) = (start.clone(), *index, *side);
                let origin = path.nodes().get(index)?.at;
                let tip = self.snapped(pointer);
                path.set_handle(
                    index,
                    side,
                    [tip[0] - origin[0], tip[1] - origin[1]],
                    keys.broken,
                );
                self.reshape(world, |current| *current = path)
            }
        }
    }
}
