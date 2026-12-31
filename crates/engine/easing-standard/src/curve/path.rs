//! アンカーと接線ハンドルで表す曲線と、その編集。
//!
//! 横軸は区間内の時刻、縦軸は開始値を 0、終了値を 1 とする割合。
//! 両端のアンカーは (0, 0) と (1, 1) に固定する。

use super::{CurveKind, bounce_ease, elastic_ease, evaluate_standard};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 隣り合うアンカーの最小の間隔。
const GAP: f32 = 0.001;
/// アンカーの縦位置の範囲。
pub const Y_RANGE: [f32; 2] = [-2.0, 3.0];

/// アンカーの両側のハンドルの結び方。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Joint {
    /// 左右を独立に動かす。
    #[default]
    Corner,
    /// 一直線に保つ。
    Smooth,
    /// 一直線に保ち、長さも揃える。
    Symmetric,
}

/// アンカーから次のアンカーまでの形。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Bezier,
    Linear,
    /// 次のアンカーまで値を保つ。
    Hold,
    Bounce {
        cor: f32,
        period: f32,
        reversed: bool,
    },
    Elastic {
        amplitude: f32,
        frequency: f32,
        decay: f32,
        reversed: bool,
    },
    Standard {
        name: String,
    },
}

impl Shape {
    /// 区間内の割合 `t` における、両端の値の間の割合。`Bezier` はハンドルが決めるため含まない。
    fn ratio(&self, t: f32) -> f32 {
        match self {
            Self::Bezier | Self::Linear => t,
            Self::Hold => f32::from(u8::from(t >= 1.0)),
            Self::Bounce {
                cor,
                period,
                reversed,
            } => bounce_ease(t, *cor, *period, *reversed),
            Self::Elastic {
                amplitude,
                frequency,
                decay,
                reversed,
            } => elastic_ease(t, *amplitude, *frequency, *decay, *reversed),
            Self::Standard { name } => evaluate_standard(name, t),
        }
    }

    /// 時間と値を反転した形。
    fn reversed(&self) -> Self {
        let mut shape = self.clone();
        match &mut shape {
            Self::Bounce { reversed, .. } | Self::Elastic { reversed, .. } => {
                *reversed = !*reversed;
            }
            Self::Standard { name } => {
                let (from, to) = if name.starts_with("easeInOut") || name.starts_with("easeOutIn") {
                    return shape;
                } else if name.starts_with("easeIn") {
                    ("easeIn", "easeOut")
                } else {
                    ("easeOut", "easeIn")
                };
                *name = name.replacen(from, to, 1);
            }
            Self::Bezier | Self::Linear | Self::Hold => {}
        }
        shape
    }
}

/// ハンドルの向き。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// 前の区間側。
    Arrive,
    /// 次の区間側。
    Leave,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub at: [f32; 2],
    /// 前の区間側のハンドル。`at` からの相対位置。
    pub arrive: [f32; 2],
    /// 次の区間側のハンドル。`at` からの相対位置。
    pub leave: [f32; 2],
    pub joint: Joint,
    pub shape: Shape,
}

impl Node {
    fn end(at: [f32; 2]) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }

    #[must_use]
    pub const fn handle(&self, side: Side) -> [f32; 2] {
        match side {
            Side::Arrive => self.arrive,
            Side::Leave => self.leave,
        }
    }
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn lerp(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [
        (b[0] - a[0]).mul_add(t, a[0]),
        (b[1] - a[1]).mul_add(t, a[1]),
    ]
}

/// 横が `x` となる 3 次ベジェの媒介変数。制御点の横位置は両端の間にあり、単調に増える。
fn solve(points: &[[f32; 2]; 4], x: f32) -> f32 {
    let [mut low, mut high] = [0.0f32, 1.0];
    for _ in 0..32 {
        let middle = f32::midpoint(low, high);
        if split(points, middle).3[0] < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    f32::midpoint(low, high)
}

/// 媒介変数 `u` での分割。順に左の制御点 2 つ、分割点の左右、分割点、右の制御点。
type Split = ([f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]);

fn split(&[p0, p1, p2, p3]: &[[f32; 2]; 4], u: f32) -> Split {
    let [q0, q1, q2] = [lerp(p0, p1, u), lerp(p1, p2, u), lerp(p2, p3, u)];
    let [r0, r1] = [lerp(q0, q1, u), lerp(q1, q2, u)];
    (q0, q2, r0, lerp(r0, r1, u), r1, q1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawPath")]
pub struct CurvePath {
    nodes: Vec<Node>,
}

/// 検査前のパス。
#[derive(Deserialize)]
struct RawPath {
    nodes: Vec<Node>,
}

impl TryFrom<RawPath> for CurvePath {
    type Error = &'static str;

    fn try_from(RawPath { nodes }: RawPath) -> Result<Self, Self::Error> {
        let ends = nodes.first().map(|n| n.at) == Some([0.0, 0.0])
            && nodes.last().map(|n| n.at) == Some([1.0, 1.0]);
        let ordered = nodes
            .iter()
            .zip(nodes.iter().skip(1))
            .all(|(before, after)| before.at[0] < after.at[0]);
        if ends && ordered {
            Ok(Self { nodes })
        } else {
            Err("曲線のアンカーが不正です")
        }
    }
}

impl Default for CurvePath {
    fn default() -> Self {
        Self::single(Shape::Linear)
    }
}

impl CurvePath {
    fn single(shape: Shape) -> Self {
        Self {
            nodes: vec![
                Node {
                    shape,
                    ..Node::end([0.0, 0.0])
                },
                Node::end([1.0, 1.0]),
            ],
        }
    }

    /// どの種類の曲線も、同じ形のパスにする。
    #[must_use]
    pub fn from_kind(kind: &CurveKind) -> Self {
        match kind {
            CurveKind::Linear => Self::single(Shape::Linear),
            CurveKind::Bezier {
                handle_left,
                handle_right,
            } => {
                let mut path = Self::single(Shape::Bezier);
                if let [first, second] = path.nodes.as_mut_slice() {
                    first.leave = *handle_left;
                    second.arrive = sub(*handle_right, [1.0, 1.0]);
                }
                path
            }
            CurveKind::Bounce {
                cor,
                period,
                reversed,
            } => Self::single(Shape::Bounce {
                cor: *cor,
                period: *period,
                reversed: *reversed,
            }),
            CurveKind::Elastic {
                amplitude,
                frequency,
                decay,
                reversed,
            } => Self::single(Shape::Elastic {
                amplitude: *amplitude,
                frequency: *frequency,
                decay: *decay,
                reversed: *reversed,
            }),
            CurveKind::Standard { name } => Self::single(Shape::Standard { name: name.clone() }),
            CurveKind::Path { path } => path.clone(),
        }
    }

    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    const fn interior(&self, index: usize) -> bool {
        index > 0 && index + 1 < self.nodes.len()
    }

    /// `segment` 番目の区間の制御点。ハンドルの横位置は区間内に収める。
    #[must_use]
    pub fn controls(&self, segment: usize) -> Option<[[f32; 2]; 4]> {
        let [from, to] = [self.nodes.get(segment)?, self.nodes.get(segment + 1)?];
        let inside = |[x, y]: [f32; 2]| [x.clamp(from.at[0], to.at[0].max(from.at[0])), y];
        Some([
            from.at,
            inside(add(from.at, from.leave)),
            inside(add(to.at, to.arrive)),
            to.at,
        ])
    }

    fn segment_at(&self, x: f32) -> usize {
        self.nodes
            .partition_point(|node| node.at[0] <= x)
            .clamp(1, self.nodes.len().saturating_sub(1).max(1))
            - 1
    }

    #[must_use]
    pub fn evaluate(&self, t: f32) -> f32 {
        let segment = self.segment_at(t);
        let Some(points) = self.controls(segment) else {
            return t;
        };
        let [from, _, _, to] = points;
        let Some(shape) = self.nodes.get(segment).map(|node| &node.shape) else {
            return t;
        };
        if *shape == Shape::Bezier {
            return split(&points, solve(&points, t)).3[1];
        }
        let local = ((t - from[0]) / (to[0] - from[0]).max(1e-6)).clamp(0.0, 1.0);
        f32::mul_add(to[1] - from[1], shape.ratio(local), from[1])
    }

    /// 横位置 `x` へアンカーを足す。ベジェ区間は形を変えずに分ける。
    pub fn insert(&mut self, x: f32) -> Option<usize> {
        let segment = self.segment_at(x);
        let points = self.controls(segment)?;
        let [from, _, _, to] = points;
        if x < from[0] + GAP || x > to[0] - GAP {
            return None;
        }
        let shape = self.nodes.get(segment)?.shape.clone();
        let mut node = Node {
            at: [x, self.evaluate(x)],
            joint: Joint::Smooth,
            shape: shape.clone(),
            ..Node::default()
        };
        if shape == Shape::Bezier {
            let (q0, q2, r0, on, r1, _) = split(&points, solve(&points, x));
            node.at = [x, on[1]];
            node.arrive = sub(r0, on);
            node.leave = sub(r1, on);
            if let Some([before, after, ..]) = self.nodes.get_mut(segment..) {
                before.leave = sub(q0, from);
                after.arrive = sub(q2, to);
                // 片側のハンドルが縮むため、長さは揃わなくなる。
                for node in [before, after] {
                    if node.joint == Joint::Symmetric {
                        node.joint = Joint::Smooth;
                    }
                }
            }
        }
        self.nodes.insert(segment + 1, node);
        Some(segment + 1)
    }

    /// 両端を除く `selected` を消す。
    pub fn remove(&mut self, selected: &BTreeSet<usize>) {
        let last = self.nodes.len() - 1;
        let mut index = 0;
        self.nodes.retain(|_| {
            let keep = index == 0 || index == last || !selected.contains(&index);
            index += 1;
            keep
        });
    }

    /// 両端を除く `selected` をまとめて動かす。隣を追い越さない範囲に留める。
    pub fn translate(&mut self, selected: &BTreeSet<usize>, [dx, dy]: [f32; 2]) {
        let moving: Vec<usize> = selected
            .iter()
            .copied()
            .filter(|&index| self.interior(index))
            .collect();
        let held = |index: usize| moving.contains(&index);
        let [mut low, mut high] = [f32::NEG_INFINITY, f32::INFINITY];
        let [mut down, mut up] = [f32::NEG_INFINITY, f32::INFINITY];
        for &index in &moving {
            let Some([before, node, after, ..]) = self.nodes.get(index - 1..) else {
                continue;
            };
            let [x, y] = node.at;
            if !held(index - 1) {
                low = low.max(before.at[0] + GAP - x);
            }
            if !held(index + 1) {
                high = high.min(after.at[0] - GAP - x);
            }
            down = down.max(Y_RANGE[0] - y);
            up = up.min(Y_RANGE[1] - y);
        }
        let dx = dx.max(low).min(high);
        let dy = dy.max(down).min(up);
        for index in moving {
            if let Some(node) = self.nodes.get_mut(index) {
                node.at = add(node.at, [dx, dy]);
            }
        }
    }

    /// ハンドルを `offset` にする。`broken` は左右の結びを解く。
    pub fn set_handle(&mut self, index: usize, side: Side, offset: [f32; 2], broken: bool) {
        let Some(node) = self.nodes.get_mut(index) else {
            return;
        };
        if broken {
            node.joint = Joint::Corner;
        }
        let x = match side {
            Side::Arrive => offset[0].min(0.0),
            Side::Leave => offset[0].max(0.0),
        };
        let offset = [x, offset[1]];
        let other = match side {
            Side::Arrive => &mut node.leave,
            Side::Leave => &mut node.arrive,
        };
        let length = offset[0].hypot(offset[1]);
        match node.joint {
            Joint::Smooth if length > 1e-6 => {
                let scale = -other[0].hypot(other[1]) / length;
                *other = [offset[0] * scale, offset[1] * scale];
            }
            Joint::Corner | Joint::Smooth => {}
            Joint::Symmetric => *other = [-offset[0], -offset[1]],
        }
        match side {
            Side::Arrive => node.arrive = offset,
            Side::Leave => node.leave = offset,
        }
    }

    /// 結び方を変え、左右のハンドルをその条件に合わせる。
    pub fn set_joint(&mut self, index: usize, joint: Joint) {
        let Some(node) = self.nodes.get_mut(index) else {
            return;
        };
        node.joint = joint;
        if joint == Joint::Corner {
            return;
        }
        let tangent = sub(node.leave, node.arrive);
        let length = tangent[0].hypot(tangent[1]);
        let [before, after] = [node.arrive, node.leave].map(|h| h[0].hypot(h[1]));
        let [unit_x, unit_y] = if length > 1e-6 {
            [tangent[0] / length, tangent[1] / length]
        } else {
            [1.0, 0.0]
        };
        let [before, after] = if joint == Joint::Symmetric {
            [f32::midpoint(before, after); 2]
        } else {
            [before, after]
        };
        node.arrive = [-unit_x * before, -unit_y * before];
        node.leave = [unit_x * after, unit_y * after];
    }

    /// `selected` から始まる区間の形を変える。ハンドルの無いベジェには直線と同じハンドルを置く。
    pub fn set_shape(&mut self, selected: &BTreeSet<usize>, shape: &Shape) {
        for &index in selected {
            let Some([node, next, ..]) = self.nodes.get_mut(index..) else {
                continue;
            };
            node.shape = shape.clone();
            if *shape != Shape::Bezier {
                continue;
            }
            let third = sub(next.at, node.at).map(|v| v / 3.0);
            if node.leave.iter().all(|&v| v == 0.0) {
                node.leave = third;
            }
            if next.arrive.iter().all(|&v| v == 0.0) {
                next.arrive = third.map(|v| -v);
            }
        }
    }

    /// 時間と値の両方を反転する。加速で始まる曲線は減速で終わる曲線になる。
    pub fn reverse(&mut self) {
        // 区間の形は、末尾のアンカーを除く並びを逆順に割り当てる。
        let segments = self.nodes.len().saturating_sub(1);
        let mut shapes: Vec<Shape> = self
            .nodes
            .iter()
            .take(segments)
            .map(|node| node.shape.reversed())
            .collect();
        let flipped = |[x, y]: [f32; 2]| [-x, -y];
        self.nodes.reverse();
        for node in &mut self.nodes {
            node.at = node.at.map(|v| 1.0 - v);
            // 点対称に写すと、相対位置は符号が変わり、前後が入れ替わる。
            (node.arrive, node.leave) = (flipped(node.leave), flipped(node.arrive));
            node.shape = shapes.pop().unwrap_or_default();
        }
    }
}

#[cfg(test)]
mod tests;
