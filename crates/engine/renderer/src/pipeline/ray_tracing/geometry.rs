//! 列優先の行列から、画面上の位置と奥行きを求める。

/// 画面の画素 `[x, y]` と、視点からの奥行き。視点より後ろは `None`。
pub(super) fn project(m: &[f32; 16], point: [f32; 3], screen: [f32; 2]) -> Option<[f32; 3]> {
    let [px, py, pz] = point;
    // 第 4 成分は斉次座標の除数。
    let [clip_x, clip_y, _, w] = std::array::from_fn(|row| {
        m.iter()
            .skip(row)
            .step_by(4)
            .zip([px, py, pz, 1.0])
            .map(|(cell, value)| cell * value)
            .sum::<f32>()
    });
    let [width, height] = screen;
    (w > 1e-6).then_some([
        f32::midpoint(clip_x / w, 1.0) * width,
        f32::midpoint(-clip_y / w, 1.0) * height,
        w,
    ])
}

/// 画面上の原点と、2 軸上の点へ向かう辺。
struct Corners {
    origin: [f32; 3],
    along_x: [f32; 3],
    along_y: [f32; 3],
}

impl Corners {
    fn new(mvp: &[f32; 16], screen: [f32; 2], unit: f32) -> Option<Self> {
        let origin = project(mvp, [0.0; 3], screen)?;
        let edge = |axis| {
            project(mvp, axis, screen).map(|point| {
                let [px, py, depth] = point;
                let [ox, oy, origin_depth] = origin;
                [px - ox, py - oy, depth - origin_depth]
            })
        };
        Some(Self {
            origin,
            along_x: edge([unit, 0.0, 0.0])?,
            along_y: edge([0.0, unit, 0.0])?,
        })
    }

    /// 2 本の辺に沿った変化 `[along_x, along_y]` を、画素あたりの勾配にする。
    fn gradient(&self, [change_x, change_y]: [f32; 2]) -> [f32; 2] {
        let [ax, ay, _] = self.along_x;
        let [bx, by, _] = self.along_y;
        let determinant = f32::mul_add(ay, -bx, ax * by);
        if determinant.abs() < 1e-6 {
            return [0.0; 2];
        }
        [
            f32::mul_add(change_y, -ay, change_x * by) / determinant,
            f32::mul_add(change_x, -bx, change_y * ax) / determinant,
        ]
    }
}

/// 画面中央での奥行きと、画素あたりの奥行きの変化。
pub(super) fn surface(mvp: &[f32; 16], screen: [f32; 2], unit: f32) -> (f32, [f32; 2]) {
    let Some(corners) = Corners::new(mvp, screen, unit) else {
        return (0.0, [0.0; 2]);
    };
    let [x, y, origin_depth] = corners.origin;
    let [_, _, depth_x] = corners.along_x;
    let [_, _, depth_y] = corners.along_y;
    let slope = corners.gradient([depth_x, depth_y]);
    let [slope_x, slope_y] = slope;
    let [width, height] = screen;
    let depth = f32::mul_add(
        slope_y,
        f32::mul_add(height, 0.5, -y),
        f32::mul_add(slope_x, f32::mul_add(width, 0.5, -x), origin_depth),
    );
    (depth, slope)
}

/// 画面の画素 `p` の 1 フレームの移動量 `matrix * p + offset`。
pub(super) fn velocity(
    before: &[f32; 16],
    now: &[f32; 16],
    screen: [f32; 2],
    unit: f32,
) -> ([[f32; 2]; 2], [f32; 2]) {
    let (Some(old), Some(new)) = (
        Corners::new(before, screen, unit),
        Corners::new(now, screen, unit),
    ) else {
        return ([[0.0; 2]; 2], [0.0; 2]);
    };
    let [x, y, _] = new.origin;
    let [old_x, old_y, _] = old.origin;
    let axis = |now_x: f32, now_y: f32, old_x: f32, old_y: f32| [now_x - old_x, now_y - old_y];
    // 原点と各辺の移動量。
    let [moved_x, moved_y] = axis(x, y, old_x, old_y);
    let moved =
        |[now_x, now_y, _]: [f32; 3], [was_x, was_y, _]: [f32; 3]| axis(now_x, now_y, was_x, was_y);
    let [first_x, first_y] = moved(new.along_x, old.along_x);
    let [second_x, second_y] = moved(new.along_y, old.along_y);
    let row_x = new.gradient([first_x, second_x]);
    let row_y = new.gradient([first_y, second_y]);
    let at_origin =
        |[gx, gy]: [f32; 2], moved: f32| f32::mul_add(gy, -y, f32::mul_add(gx, -x, moved));
    (
        [row_x, row_y],
        [at_origin(row_x, moved_x), at_origin(row_y, moved_y)],
    )
}

#[cfg(test)]
mod tests {
    use super::{project, surface, velocity};

    /// w = z + 100 の透視行列 (列優先)。
    const VIEW: [f32; 16] = [
        100.0, 0.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 100.0,
    ];

    #[test]
    fn depth_is_the_view_distance() {
        let screen = [200.0, 200.0];
        assert_eq!(
            project(&VIEW, [0.0; 3], screen),
            Some([100.0, 100.0, 100.0])
        );
        assert_eq!(project(&VIEW, [0.0, 0.0, -200.0], screen), None);
        assert_eq!(surface(&VIEW, screen, 1.0), (100.0, [0.0, 0.0]));
    }

    #[test]
    fn translation_gives_uniform_velocity() {
        let screen = [200.0, 200.0];
        let mut moved = VIEW;
        moved[12] += 500.0;
        let (matrix, offset) = velocity(&VIEW, &moved, screen, 1.0);
        assert!(
            matrix.iter().flatten().all(|v| v.abs() < 1e-3),
            "{matrix:?}"
        );
        assert!((offset[0] - 500.0).abs() < 1e-2, "{offset:?}");
    }
}
