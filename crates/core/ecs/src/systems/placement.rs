//! 配置エフェクトを評価し、オブジェクトの行列を作る。

use super::types::{Anchor, LazyDraw};
use std::collections::HashMap;
use std::hash::BuildHasher;
use zexium_effect_api::placement::{
    BILLBOARD_CYLINDRICAL, BILLBOARD_NONE, IDENTITY, LAZY_CAMERA, LAZY_POSITION, LAZY_ROTATION,
    LAZY_ZOOM, Placement,
};
use zexium_foundation::transform::{
    Camera, GlobalMatrix, Transform, compute_perspective_matrix, compute_view_matrix, mat4_mul,
};
use zexium_foundation::types::Value;

pub(super) struct Placed {
    pub(super) mvp: [f32; 16],
    pub(super) view_projection: [f32; 16],
    pub(super) anchor: Anchor,
    pub(super) lazy: Option<LazyDraw>,
}

pub(super) struct Stage<'a> {
    pub(super) camera: Camera,
    pub(super) project: [f32; 2],
    /// 変換からグループ制御を含む世界行列を作る。第2引数が偽ならグループ制御を除く。
    pub(super) model: &'a dyn Fn(&Transform, bool) -> GlobalMatrix,
}

/// エフェクトの値のうち数値として扱えるもの。
#[must_use]
pub fn numeric_params<S: BuildHasher>(params: &HashMap<String, Value, S>) -> HashMap<String, f32> {
    params
        .iter()
        .filter_map(|(key, value)| {
            let number = match value {
                Value::Number(n) => *n,
                Value::Bool(b) => f32::from(u8::from(*b)),
                Value::Enum(e) => f32::from(u16::try_from(*e).unwrap_or(u16::MAX)),
                Value::Text(_) | Value::FilePath(_) | Value::TrackRef(_) => return None,
            };
            Some((key.clone(), number))
        })
        .collect()
}

/// 配置エフェクトを並び順に評価する。返すのは結果と、遅延描画の位置。
fn evaluate(effects: &[(String, HashMap<String, Value>)], camera: &Camera) -> (Placement, usize) {
    let distance = [
        camera.pos_x - camera.target_x,
        camera.pos_y - camera.target_y,
        camera.pos_z - camera.target_z,
    ];
    let distance = distance.iter().map(|v| v * v).sum::<f32>().sqrt();
    let mut placement = Placement::new(camera.fov_deg, distance);
    let mut lazy_at = 0;
    for (index, (id, params)) in effects.iter().enumerate() {
        let Some(source) = zexium_effects::loader::by_id(id) else {
            continue;
        };
        let lazy = placement.lazy;
        source.place(&numeric_params(params), &mut placement);
        if placement.lazy != lazy {
            lazy_at = index;
        }
    }
    (placement, lazy_at)
}

/// (MVP, ビュー射影) を作る。
fn matrices(
    model: &GlobalMatrix,
    camera: &Camera,
    placement: &Placement,
    [width, height]: [f32; 2],
) -> ([f32; 16], [f32; 16]) {
    let mut camera = *camera;
    if placement.keep_size != 0 && placement.fov_deg.to_bits() != camera.fov_deg.to_bits() {
        let ratio = (camera.fov_deg.to_radians() * 0.5).tan()
            / (placement.fov_deg.to_radians() * 0.5).tan();
        camera.pos_x = (camera.pos_x - camera.target_x).mul_add(ratio, camera.target_x);
        camera.pos_y = (camera.pos_y - camera.target_y).mul_add(ratio, camera.target_y);
        camera.pos_z = (camera.pos_z - camera.target_z).mul_add(ratio, camera.target_z);
        camera.near *= ratio;
        camera.far *= ratio.max(1.0);
    }
    let projection = compute_perspective_matrix(
        placement.fov_deg,
        width.max(1.0) / height.max(1.0),
        camera.near,
        camera.far,
    );
    let view = mat4_mul(&compute_view_matrix(&camera), &placement.world);
    let mut model = *model;
    for value in &mut model.0[..8] {
        *value *= placement.zoom;
    }
    let mut model_view = mat4_mul(&view, &model.0);
    if placement.billboard != BILLBOARD_NONE {
        // カメラの回転を打ち消し、位置だけをビューに従わせる。
        let facing = if placement.billboard == BILLBOARD_CYLINDRICAL {
            let yaw = (-view[8]).atan2(view[0]);
            let (sin, cos) = yaw.sin_cos();
            let mut turn = IDENTITY;
            (turn[0], turn[2], turn[8], turn[10]) = (cos, -sin, sin, cos);
            mat4_mul(&view, &mat4_mul(&turn, &model.0))
        } else {
            model.0
        };
        model_view[..12].copy_from_slice(&facing[..12]);
    }
    (
        mat4_mul(&projection, &model_view),
        mat4_mul(&projection, &view),
    )
}

pub(super) fn place(
    stage: &Stage<'_>,
    transform: &Transform,
    effects: &[(String, HashMap<String, Value>)],
) -> Placed {
    let (placement, at) = evaluate(effects, &stage.camera);
    let model = (stage.model)(transform, true);
    let (mvp, view_projection) = matrices(&model, &stage.camera, &placement, stage.project);
    // 押し出しは、正面向きの画像から立体を作る。その位置で全ての配置を遅らせる。
    let extrude = effects.iter().position(|(id, _)| id == "extrude");
    let deferred = if extrude.is_some() {
        LAZY_POSITION | LAZY_ZOOM | LAZY_ROTATION | LAZY_CAMERA
    } else {
        placement.lazy
    };
    let lazy = (deferred != 0).then(|| {
        let plain = Placement::new(stage.camera.fov_deg, placement.camera_distance);
        let default_camera = Camera::for_resolution(stage.project[0], stage.project[1]);
        let has = |bit| deferred & bit != 0;
        let stage_matrix = |bits: u32| {
            let keep = |bit| bits & bit != 0;
            let mut t = Transform {
                center_x: transform.center_x,
                center_y: transform.center_y,
                center_z: transform.center_z,
                ..Transform::default()
            };
            if keep(LAZY_POSITION) {
                (t.x, t.y, t.z) = (transform.x, transform.y, transform.z);
            }
            if keep(LAZY_ZOOM) {
                (t.scale_x, t.scale_y) = (transform.scale_x, transform.scale_y);
            }
            if keep(LAZY_ROTATION) {
                (t.rot_x, t.rot_y, t.rot_z) = (transform.rot_x, transform.rot_y, transform.rot_z);
            }
            let model = (stage.model)(&t, keep(LAZY_POSITION));
            let (camera, placement) = if keep(LAZY_CAMERA) {
                (&stage.camera, &placement)
            } else {
                (&default_camera, &plain)
            };
            matrices(&model, camera, placement, stage.project).0
        };
        let all = [LAZY_POSITION, LAZY_ZOOM, LAZY_ROTATION, LAZY_CAMERA]
            .into_iter()
            .filter(|&bit| has(bit))
            .fold(0, |bits, bit| bits | bit);
        LazyDraw {
            at: extrude.unwrap_or(at),
            source: stage_matrix(0),
            baked: stage_matrix(all),
        }
    });
    Placed {
        mvp,
        view_projection,
        anchor: Anchor {
            unit: placement.anchor_unit,
            px: placement.anchor_px,
            keep_position: placement.keep_position != 0,
        },
        lazy,
    }
}

#[cfg(test)]
mod tests {
    use super::{Placed, Stage, place};
    use std::collections::HashMap;
    use std::path::Path;
    use zexium_foundation::transform::{Camera, GlobalMatrix, Transform, compute_global_matrix};
    use zexium_foundation::types::Value;

    const PROJECT: [f32; 2] = [1920.0, 1080.0];

    fn run(effects: &[(&str, &[(&str, f32)])], transform: Transform) -> Placed {
        let chain: Vec<(String, HashMap<String, Value>)> = effects
            .iter()
            .map(|(id, params)| {
                let params = params
                    .iter()
                    .map(|&(key, value)| (key.to_owned(), Value::Number(value)))
                    .collect();
                ((*id).to_owned(), params)
            })
            .collect();
        let model = |t: &Transform, _: bool| -> GlobalMatrix { compute_global_matrix(t) };
        let stage = Stage {
            camera: Camera::for_resolution(PROJECT[0], PROJECT[1]),
            project: PROJECT,
            model: &model,
        };
        place(&stage, &transform, &chain)
    }

    /// 単位矩形の中の点の NDC。
    fn ndc(m: &[f32; 16], x: f32, y: f32) -> [f32; 2] {
        let w = m[7].mul_add(y, m[3] * x) + m[15];
        [
            (m[4].mul_add(y, m[0] * x) + m[12]) / w,
            (m[5].mul_add(y, m[1] * x) + m[13]) / w,
        ]
    }

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
    }

    #[test]
    fn placement_plugins_change_only_the_geometry_they_own() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&built.join("effects"));
        let transform = Transform {
            x: 100.0,
            y: 50.0,
            ..Transform::default()
        };
        let plain = run(&[], transform);
        let corner = ndc(&plain.mvp, 0.5, 0.5);
        for id in [
            "camera_fov",
            "camera_look_at",
            "camera_position",
            "camera_wraparound",
            "billboard",
            "center_point",
        ] {
            let placed = run(&[(id, &[])], transform);
            assert!(near(ndc(&placed.mvp, 0.5, 0.5), corner), "{id}");
        }
        // 画角を変えても、大きさを保つ方式では z = 0 の見た目が変わらない。
        let narrow = run(&[("camera_fov", &[("fov", 20.0)])], transform);
        assert!(near(ndc(&narrow.mvp, 0.5, 0.5), corner));
        let fixed = run(
            &[("camera_fov", &[("fov", 20.0), ("mode", 1.0)])],
            transform,
        );
        assert!(!near(ndc(&fixed.mvp, 0.5, 0.5), corner));
        // カメラを右へ動かすと、画像は左へ映る。
        let moved = run(&[("camera_position", &[("x", 100.0)])], transform);
        assert!(ndc(&moved.mvp, 0.5, 0.5)[0] < corner[0]);

        let pivot = run(
            &[("center_point", &[("horizontal", 1.0), ("vertical", 1.0)])],
            transform,
        );
        assert_eq!(pivot.anchor.unit, [-0.5, 0.5]);
        let mut anchored = pivot.mvp;
        pivot
            .anchor
            .apply(&mut anchored, &pivot.view_projection, [200.0, 200.0]);
        // 左上が、元の中心の位置に来る。
        assert!(near(ndc(&anchored, -0.5, 0.5), ndc(&plain.mvp, 0.0, 0.0)));

        let lazy = run(
            &[("invert", &[]), ("draw_lazy", &[("position", 1.0)])],
            transform,
        );
        let lazy = lazy.lazy.expect("lazy");
        assert_eq!(lazy.at, 1);
        assert!(near(ndc(&lazy.source, 0.0, 0.0), [0.0, 0.0]));
        assert!(near(ndc(&lazy.baked, 0.0, 0.0), ndc(&plain.mvp, 0.0, 0.0)));
    }
}
