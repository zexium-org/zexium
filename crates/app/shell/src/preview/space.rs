//! 場面の 3 次元座標と、画面の座標の対応。

use super::{Point, sub};
use crate::style::Rect;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::resolve_object_camera;
use zexium_foundation::lane;
use zexium_foundation::num;
use zexium_foundation::transform::{
    Camera, compute_perspective_matrix, compute_view_matrix, mat4_inverse, mat4_mul,
};

pub(super) type Vector = [f32; 3];

pub(super) fn add(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| lane::of3(a, i) + lane::of3(b, i))
}

pub(super) fn minus(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| lane::of3(a, i) - lane::of3(b, i))
}

pub(super) fn scaled(v: Vector, factor: f32) -> Vector {
    v.map(|axis| axis * factor)
}

pub(super) fn dot(a: Vector, b: Vector) -> f32 {
    a[2].mul_add(b[2], a[1].mul_add(b[1], a[0] * b[0]))
}

pub(super) fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[2].mul_add(-b[1], a[1] * b[2]),
        a[0].mul_add(-b[2], a[2] * b[0]),
        a[1].mul_add(-b[0], a[0] * b[1]),
    ]
}

pub(super) fn normalize(v: Vector) -> Vector {
    scaled(v, dot(v, v).sqrt().max(1e-6).recip())
}

/// 列優先の行列 `m` で同次座標を写す。
pub(super) fn transform(m: &[f32; 16], p: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|row| {
        let row_of_m = m.iter().skip(row).step_by(4);
        row_of_m.zip(p).map(|(a, b)| a * b).sum()
    })
}

fn divide([x, y, z, w]: [f32; 4]) -> Option<Vector> {
    (w.abs() > 1e-6).then_some([x / w, y / w, z / w])
}

/// 描画と同じ射影で、場面と画面を対応させる。
#[derive(Debug, Clone, Copy)]
pub(super) struct Stage {
    camera: Camera,
    image: Rect,
    view_projection: [f32; 16],
    inverse: Option<[f32; 16]>,
}

impl Stage {
    pub(super) fn of(world: &EcsWorld, id: usize, image: Rect) -> Self {
        let project = world.get_project();
        let camera = resolve_object_camera(world, id);
        let aspect = num::real_u32(project.width.max(1)) / num::real_u32(project.height.max(1));
        let projection =
            compute_perspective_matrix(camera.fov_deg, aspect, camera.near, camera.far);
        let view_projection = mat4_mul(&projection, &compute_view_matrix(&camera));
        Self {
            camera,
            image,
            view_projection,
            inverse: mat4_inverse(&view_projection),
        }
    }

    /// クリップ座標の画面上の位置。カメラより後ろなら `None`。
    fn screen(&self, [x, y, _, w]: [f32; 4]) -> Option<Point> {
        let [left, top, width, height] = self.image;
        (w > 1e-3).then(|| {
            [
                (x / w).mul_add(0.5, 0.5).mul_add(width, left),
                (y / w).mul_add(-0.5, 0.5).mul_add(height, top),
            ]
        })
    }

    /// 行列 `mvp` で写した `point` の画面上の位置。
    pub(super) fn place(&self, mvp: &[f32; 16], [x, y]: Point) -> Option<Point> {
        self.screen(transform(mvp, [x, y, 0.0, 1.0]))
    }

    pub(super) fn project(&self, [x, y, z]: Vector) -> Option<Point> {
        self.screen(transform(&self.view_projection, [x, y, z, 1.0]))
    }

    /// 描画の行列から、射影を除いた場面の行列を取り出す。
    pub(super) fn world_matrix(&self, mvp: &[f32; 16]) -> Option<[f32; 16]> {
        self.inverse.map(|inverse| mat4_mul(&inverse, mvp))
    }

    /// 画面上の点を通る視線の始点と向き。
    pub(super) fn ray(&self, at: Point) -> Option<(Vector, Vector)> {
        let inverse = self.inverse?;
        let [left, top, w, h] = self.image;
        let x = ((at[0] - left) / w.max(1.0)).mul_add(2.0, -1.0);
        let y = ((at[1] - top) / h.max(1.0)).mul_add(-2.0, 1.0);
        let near = divide(transform(&inverse, [x, y, -1.0, 1.0]))?;
        let far = divide(transform(&inverse, [x, y, 1.0, 1.0]))?;
        Some((near, normalize(minus(far, near))))
    }

    /// `origin` を通り `normal` に垂直な面と、視線の交点。
    pub(super) fn on_plane(&self, at: Point, origin: Vector, normal: Vector) -> Option<Vector> {
        let (from, direction) = self.ray(at)?;
        let slope = dot(direction, normal);
        (slope.abs() > 1e-4).then(|| {
            let t = dot(minus(origin, from), normal) / slope;
            add(from, scaled(direction, t))
        })
    }

    /// 直線 `origin + t * axis` のうち視線に最も近い点の `t`。
    pub(super) fn along(&self, at: Point, origin: Vector, axis: Vector) -> Option<f32> {
        let (from, direction) = self.ray(at)?;
        let offset = minus(origin, from);
        let (a, b) = (dot(axis, axis), dot(axis, direction));
        let denominator = f32::mul_add(b, -b, a);
        (denominator > a * 1e-4)
            .then(|| f32::mul_add(b, dot(direction, offset), -dot(axis, offset)) / denominator)
    }

    pub(super) fn forward(&self) -> Vector {
        let c = &self.camera;
        normalize(minus(
            [c.target_x, c.target_y, c.target_z],
            [c.pos_x, c.pos_y, c.pos_z],
        ))
    }

    /// `point` の奥行きで、画面の 1 px にあたる場面の長さ。
    pub(super) fn units_per_pixel(&self, point: Vector) -> f32 {
        let c = &self.camera;
        let depth = dot(minus(point, [c.pos_x, c.pos_y, c.pos_z]), self.forward()).abs();
        2.0 * depth * (c.fov_deg.to_radians() / 2.0).tan() / self.image[3].max(1.0)
    }

    /// 画像の端から端まで引く、`axis` の座標が `at` の直線。
    pub(super) fn guide(&self, axis: usize, at: f32) -> [Point; 2] {
        let [x, y, w, h] = self.image;
        if axis == 0 {
            [[at, y], [at, y + h]]
        } else {
            [[x, at], [x + w, at]]
        }
    }
}

/// 画面上の点と線分の距離。
pub(super) fn segment_distance(at: Point, [a, b]: [Point; 2]) -> f32 {
    let [dx, dy] = sub(b, a);
    let [px, py] = sub(at, a);
    let t = (f32::mul_add(py, dy, px * dx) / dx.mul_add(dx, dy * dy).max(1e-6)).clamp(0.0, 1.0);
    f32::mul_add(dx, -t, px).hypot(f32::mul_add(dy, -t, py))
}
