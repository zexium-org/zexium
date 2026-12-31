//! パラメータ x, y, z と `rot_x`, `rot_y`, `rot_z` が場面内で指す向き。

use super::space::{Vector, cross, dot, normalize};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::parent_matrix;
use zexium_foundation::lane;

/// 親の座標系の 3 本の軸。長さはパラメータ 1 あたりの場面の長さ。
#[derive(Debug, Clone, Copy)]
pub(super) struct Basis(pub(super) [Vector; 3]);

impl Basis {
    pub(super) fn parent(world: &EcsWorld, id: usize) -> Self {
        parent_matrix(world, id).map_or(
            Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            |m| {
                let [ax, ay, az, _, bx, by, bz, _, cx, cy, cz, ..] = m.0;
                Self([[ax, ay, az], [bx, by, bz], [cx, cy, cz]])
            },
        )
    }

    fn apply(&self, vector: Vector) -> Vector {
        std::array::from_fn(|i| {
            let columns = self.0.iter().zip(vector);
            columns
                .map(|(column, value)| lane::of3(*column, i) * value)
                .sum()
        })
    }

    /// 場面内の移動量を、パラメータの移動量にする。軸が潰れていれば `None`。
    pub(super) fn solve(&self, delta: Vector) -> Option<Vector> {
        let [a, b, c] = self.0;
        let rows = [cross(b, c), cross(c, a), cross(a, b)];
        let determinant = dot(a, rows[0]);
        (determinant.abs() > 1e-6).then(|| rows.map(|row| dot(row, delta) / determinant))
    }

    /// `rot_x`, `rot_y`, `rot_z` の回転軸。回転は z, y, x の順に外側から掛かる。
    pub(super) fn rotation_axes(&self, world: &EcsWorld, id: usize) -> [Vector; 3] {
        let (ry, rz) = world
            .current_transform(id)
            .map_or((0.0, 0.0), |t| (t.rot_y.to_radians(), t.rot_z.to_radians()));
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();
        [[cz * cy, sz * cy, -sy], [-sz, cz, 0.0], [0.0, 0.0, 1.0]]
            .map(|axis| normalize(self.apply(axis)))
    }

    /// `axis` 軸の単位ベクトル。
    pub(super) fn unit(&self, axis: usize) -> Vector {
        normalize(lane::of3(self.0, axis))
    }
}
