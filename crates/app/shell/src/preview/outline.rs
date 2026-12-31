//! オブジェクトの画面上の形。

use super::space::{Stage, Vector, transform};
use super::{Point, length, sub};
use crate::properties;
use crate::style::Rect;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{ActiveObject, parent_matrix, resolve_object_camera};
use zexium_foundation::lane;
use zexium_foundation::num;
use zexium_foundation::transform::{
    Projection, compute_chained_matrix, compute_global_matrix, compute_mvp,
};

/// 枠の上端から回転のつまみまでの距離。
const ROTATE_GAP: f32 = 24.0;
/// これより短い辺には中点のつまみを置かない。
const EDGE_MIN: f32 = 36.0;

/// 拡大のつまみの向き。各軸は -1, 0, 1 で、y は上が正。
pub type Direction = [i8; 2];

pub(super) const DIRECTIONS: [Direction; 8] = [
    [-1, 1],
    [1, 1],
    [1, -1],
    [-1, -1],
    [0, 1],
    [1, 0],
    [0, -1],
    [-1, 0],
];

/// オブジェクトの画面上の形。
#[derive(Debug, Clone, Copy)]
pub(super) struct Outline {
    /// 拡大と回転の中心。
    pub(super) pivot: Point,
    /// 左上から時計回り。
    pub(super) corners: [Point; 4],
    /// 画像を描くオブジェクトか。
    pub(super) drawn: bool,
    /// 中心の場面内の位置。
    pub(super) center: Vector,
    /// 枠の横と縦の、場面内の向きと長さ。
    pub(super) sides: [Vector; 2],
}

impl Outline {
    /// 枠の上の、`direction` の位置。
    pub(super) fn at(&self, [x, y]: Direction) -> Point {
        let across = f32::midpoint(f32::from(x), 1.0);
        let down = (1.0 - f32::from(y)) / 2.0;
        std::array::from_fn(|axis| {
            let [top_left, top_right, bottom_right, bottom_left] =
                self.corners.map(|corner| lane::of2(corner, axis));
            let top = (top_right - top_left).mul_add(across, top_left);
            let bottom = (bottom_right - bottom_left).mul_add(across, bottom_left);
            (bottom - top).mul_add(down, top)
        })
    }

    pub(super) fn rotate_knob(&self) -> Point {
        let top = self.at([0, 1]);
        let up = sub(top, self.at([0, 0]));
        let reach = ROTATE_GAP / length(up).max(1.0);
        [up[0].mul_add(reach, top[0]), up[1].mul_add(reach, top[1])]
    }

    /// つまみを置く向き。小さな枠では移動の余地を残すため、辺の中点を省く。
    pub(super) fn handles(&self) -> impl Iterator<Item = (Direction, Point)> {
        let width = length(sub(self.at([1, 0]), self.at([-1, 0])));
        let height = length(sub(self.at([0, 1]), self.at([0, -1])));
        DIRECTIONS
            .into_iter()
            .filter(move |&[x, y]| (x != 0 || width >= EDGE_MIN) && (y != 0 || height >= EDGE_MIN))
            .map(|direction| (direction, self.at(direction)))
    }

    /// 外接矩形の左上と右下。
    pub(super) fn bounds(&self) -> [Point; 2] {
        let fold = |pick: fn(f32, f32) -> f32| {
            self.corners
                .into_iter()
                .reduce(|a, b| [pick(a[0], b[0]), pick(a[1], b[1])])
                .unwrap_or(self.pivot)
        };
        [fold(f32::min), fold(f32::max)]
    }

    pub(super) fn contains(&self, p: Point) -> bool {
        let side = |index: usize| {
            let a = lane::of4(self.corners, index);
            let b = lane::of4(self.corners, (index + 1) % 4);
            f32::mul_add(b[1] - a[1], -(p[0] - a[0]), (b[0] - a[0]) * (p[1] - a[1])) > 0.0
        };
        (1..4).all(|index| side(index) == side(0))
    }
}

/// 描画に使う行列。描かないもの (グループ制御など) は自身の変形から求める。
fn matrix(world: &EcsWorld, active: &[ActiveObject], id: usize) -> Option<([f32; 16], bool)> {
    if let Some(object) = active
        .iter()
        .find(|object| object.clip_instance == id as u64)
    {
        return Some((object.mvp, true));
    }
    let (start, end) = properties::span(world, id)?;
    if !(start..end).contains(&world.current_frame()) {
        return None;
    }
    let project = world.get_project();
    let camera = resolve_object_camera(world, id);
    let own = compute_global_matrix(&world.current_transform(id)?);
    let mvp = compute_mvp(
        &compute_chained_matrix(parent_matrix(world, id).as_slice(), &own),
        &camera,
        num::real_u32(project.width.max(1)),
        num::real_u32(project.height.max(1)),
        Projection::Perspective {
            fov_deg: camera.fov_deg,
        },
    );
    Some((mvp, false))
}

pub(super) fn outline(
    world: &EcsWorld,
    active: &[ActiveObject],
    id: usize,
    image: Rect,
) -> Option<Outline> {
    let stage = Stage::of(world, id, image);
    let (mvp, drawn) = matrix(world, active, id)?;
    let center = world
        .current_transform(id)
        .map_or([0.0; 3], |t| [t.center_x, t.center_y, t.center_z]);
    let matrix = stage.world_matrix(&mvp)?;
    let [clip_x, clip_y, clip_z, clip_w] =
        transform(&matrix, [center[0], center[1], center[2], 1.0]);
    if clip_w.abs() < 1e-6 {
        return None;
    }
    let center = [clip_x / clip_w, clip_y / clip_w, clip_z / clip_w];
    let [a, b, c, d] = [[-0.5, 0.5], [0.5, 0.5], [0.5, -0.5], [-0.5, -0.5]];
    Some(Outline {
        pivot: stage.project(center)?,
        corners: [
            stage.place(&mvp, a)?,
            stage.place(&mvp, b)?,
            stage.place(&mvp, c)?,
            stage.place(&mvp, d)?,
        ],
        drawn,
        center,
        sides: {
            let [ax, ay, az, _, bx, by, bz, ..] = matrix;
            [[ax, ay, az], [bx, by, bz]]
        },
    })
}
