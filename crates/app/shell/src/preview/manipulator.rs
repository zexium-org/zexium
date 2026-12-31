//! 3 次元の移動軸と回転の輪の、画面上の形。

use super::outline::Outline;
use super::pose::Basis;
use super::space::{Stage, Vector, add, cross, dot, minus, normalize, scaled, segment_distance};
use super::{HANDLE_RADIUS, Point, length, sub};
use zexium_ecs::EcsWorld;
use zexium_foundation::lane;

/// 画面上の大きさ。カメラからの距離によらない。
const ARROW_PX: f32 = 80.0;
const RING_PX: f32 = 64.0;
/// 軸がこれより短く写るときは、視線方向とみなして斜めに描く。
const FLAT_PX: f32 = 20.0;
const SEGMENTS: u8 = 48;
/// 中心の近くは本体の移動に残す。
const CENTER_PX: f32 = 12.0;

/// 編集に使う操作子の種類。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    /// 枠の拡大と回転。
    #[default]
    Frame,
    /// X, Y, Z の移動軸。
    Move,
    /// X, Y, Z の回転の輪。
    Rotate,
}

impl Tool {
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Frame => Self::Move,
            Self::Move => Self::Rotate,
            Self::Rotate => Self::Frame,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Arrow {
    pub(super) line: [Point; 2],
    /// 視線にほぼ平行な軸。
    pub(super) depth: bool,
}

/// `axis` 軸の矢印。`outline` の中心から伸びる。
pub(super) fn arrow(stage: &Stage, shape: &Outline, basis: &Basis, axis: usize) -> Arrow {
    let pivot = shape.pivot;
    let reach = ARROW_PX * stage.units_per_pixel(shape.center);
    let tip = stage
        .project(add(shape.center, scaled(basis.unit(axis), reach)))
        .filter(|&tip| length(sub(tip, pivot)) >= FLAT_PX);
    Arrow {
        line: [pivot, tip.unwrap_or([pivot[0] - 45.0, pivot[1] + 45.0])],
        depth: tip.is_none(),
    }
}

/// `normal` 軸まわりの輪。カメラより後ろの点は除く。
pub(super) fn ring(stage: &Stage, shape: &Outline, normal: Vector) -> Vec<[Point; 2]> {
    let radius = RING_PX * stage.units_per_pixel(shape.center);
    let [u, v] = plane(normal);
    let at = |step: u8| {
        let angle = f32::from(step) / f32::from(SEGMENTS) * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        stage.project(add(
            shape.center,
            add(scaled(u, cos * radius), scaled(v, sin * radius)),
        ))
    };
    (0..SEGMENTS)
        .filter_map(|step| Some([at(step)?, at(step + 1)?]))
        .collect()
}

/// `normal` に垂直な面の、右手系の 2 軸。
pub(super) fn plane(normal: Vector) -> [Vector; 2] {
    let seed = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize(minus(seed, scaled(normal, dot(seed, normal))));
    [u, cross(normal, u)]
}

/// `at` にある軸か輪の番号。
pub(super) fn pick(
    world: &EcsWorld,
    stage: &Stage,
    shape: &Outline,
    basis: &Basis,
    id: usize,
    tool: Tool,
    at: Point,
) -> Option<usize> {
    if length(sub(at, shape.pivot)) <= CENTER_PX {
        return None;
    }
    let distance = |axis: usize| match tool {
        Tool::Frame => f32::MAX,
        Tool::Move => segment_distance(at, arrow(stage, shape, basis, axis).line),
        Tool::Rotate => ring(
            stage,
            shape,
            lane::of3(basis.rotation_axes(world, id), axis),
        )
        .into_iter()
        .map(|segment| segment_distance(at, segment))
        .fold(f32::MAX, f32::min),
    };
    (0..3)
        .map(|axis| (axis, distance(axis)))
        .filter(|&(_, distance)| distance <= HANDLE_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(axis, _)| axis)
}
