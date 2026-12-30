//! 場面の座標と画面の座標の対応、オブジェクトの画面上の形。

use super::{Point, length, sub};
use crate::properties;
use crate::style::Rect;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{ActiveObject, parent_matrix, resolve_object_camera};
use zexium_foundation::transform::{
    Camera, Projection, compute_chained_matrix, compute_global_matrix, compute_mvp,
    compute_perspective_matrix, compute_view_matrix, mat4_inverse, mat4_mul,
};

/// 枠の上端から回転のつまみまでの距離。
const ROTATE_GAP: f32 = 24.0;
/// これより短い辺には中点のつまみを置かない。
const EDGE_MIN: f32 = 36.0;

/// 拡大のつまみの向き。各軸は -1, 0, 1 で、y は上が正。
pub(crate) type Direction = [i8; 2];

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

/// 列優先の行列 `m` で同次座標を写す。
fn transform(m: &[f32; 16], p: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|row| (0..4).map(|column| m[column * 4 + row] * p[column]).sum())
}

fn divide([x, y, z, w]: [f32; 4]) -> Option<[f32; 3]> {
    (w.abs() > 1e-6).then_some([x / w, y / w, z / w])
}

/// 描画と同じ射影で、場面と画面を対応させる。
#[derive(Debug, Clone, Copy)]
pub(super) struct Stage {
    camera: Camera,
    size: [f32; 2],
    image: Rect,
}

impl Stage {
    pub(super) fn of(world: &EcsWorld, id: usize, image: Rect) -> Self {
        let project = world.get_project();
        Self {
            camera: resolve_object_camera(world, id),
            size: [project.width.max(1) as f32, project.height.max(1) as f32],
            image,
        }
    }

    fn to_screen(self, [x, y, _]: [f32; 3]) -> Point {
        let [left, top, w, h] = self.image;
        [
            x.mul_add(0.5, 0.5).mul_add(w, left),
            y.mul_add(-0.5, 0.5).mul_add(h, top),
        ]
    }

    /// 行列 `mvp` で写した `point` の画面上の位置。
    fn place(self, mvp: &[f32; 16], [x, y]: Point) -> Option<Point> {
        Some(self.to_screen(divide(transform(mvp, [x, y, 0.0, 1.0]))?))
    }

    /// 画面上の点を通る視線と z=0 の面の交点。
    fn unproject(self, inverse: &[f32; 16], at: Point) -> Option<Point> {
        let [left, top, w, h] = self.image;
        let x = (at[0] - left) / w.max(1.0) * 2.0 - 1.0;
        let y = 1.0 - (at[1] - top) / h.max(1.0) * 2.0;
        let near = divide(transform(inverse, [x, y, -1.0, 1.0]))?;
        let far = divide(transform(inverse, [x, y, 1.0, 1.0]))?;
        let depth = far[2] - near[2];
        (depth.abs() > 1e-6).then(|| {
            let t = -near[2] / depth;
            [
                t.mul_add(far[0] - near[0], near[0]),
                t.mul_add(far[1] - near[1], near[1]),
            ]
        })
    }

    /// 画像の端から端まで引く、`axis` の座標が `at` の直線。
    pub(super) fn guide(self, axis: usize, at: f32) -> [Point; 2] {
        let [x, y, w, h] = self.image;
        if axis == 0 {
            [[at, y], [at, y + h]]
        } else {
            [[x, at], [x + w, at]]
        }
    }

    /// 画面上の移動を、z=0 の面での移動へ変える。
    pub(super) fn delta(self, from: Point, to: Point) -> Point {
        let Camera {
            fov_deg, near, far, ..
        } = self.camera;
        let projection =
            compute_perspective_matrix(fov_deg, self.size[0] / self.size[1], near, far);
        let inverse = mat4_inverse(&mat4_mul(&projection, &compute_view_matrix(&self.camera)));
        let exact = inverse.and_then(|inverse| {
            Some(sub(
                self.unproject(&inverse, to)?,
                self.unproject(&inverse, from)?,
            ))
        });
        exact.unwrap_or_else(|| {
            let scale = self.size[0] / self.image[2].max(1.0);
            let [dx, dy] = sub(to, from);
            [dx * scale, -dy * scale]
        })
    }
}

/// オブジェクトの画面上の形。
#[derive(Debug, Clone, Copy)]
pub(super) struct Outline {
    /// 拡大と回転の中心。
    pub(super) pivot: Point,
    /// 左上から時計回り。
    pub(super) corners: [Point; 4],
    /// 画像を描くオブジェクトか。
    pub(super) drawn: bool,
}

impl Outline {
    /// 枠の上の、`direction` の位置。
    pub(super) fn at(&self, [x, y]: Direction) -> Point {
        let u = (f32::from(x) + 1.0) / 2.0;
        let v = (1.0 - f32::from(y)) / 2.0;
        let [a, b, c, d] = self.corners;
        std::array::from_fn(|axis| {
            let top = (b[axis] - a[axis]).mul_add(u, a[axis]);
            let bottom = (c[axis] - d[axis]).mul_add(u, d[axis]);
            (bottom - top).mul_add(v, top)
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

    /// 画面上の移動を、枠の幅と高さを 1 とする座標へ変える。
    pub(super) fn local(&self, at: Point) -> Point {
        let [px, py] = sub(at, self.pivot);
        let [ux, uy] = sub(self.at([1, 0]), self.at([-1, 0]));
        let [vx, vy] = sub(self.at([0, 1]), self.at([0, -1]));
        let determinant = ux * vy - uy * vx;
        if determinant.abs() < 1e-3 {
            return [0.0; 2];
        }
        [
            (px * vy - py * vx) / determinant,
            (ux * py - uy * px) / determinant,
        ]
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
            let (a, b) = (self.corners[index], self.corners[(index + 1) % 4]);
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0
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
    let own = compute_global_matrix(&world.get_transform(id)?);
    let mvp = compute_mvp(
        &compute_chained_matrix(parent_matrix(world, id).as_slice(), &own),
        &camera,
        project.width.max(1) as f32,
        project.height.max(1) as f32,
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
        .get_transform(id)
        .map_or([0.0; 2], |t| [t.center_x, t.center_y]);
    let [a, b, c, d] = [[-0.5, 0.5], [0.5, 0.5], [0.5, -0.5], [-0.5, -0.5]];
    Some(Outline {
        pivot: stage.place(&mvp, center)?,
        corners: [
            stage.place(&mvp, a)?,
            stage.place(&mvp, b)?,
            stage.place(&mvp, c)?,
            stage.place(&mvp, d)?,
        ],
        drawn,
    })
}
