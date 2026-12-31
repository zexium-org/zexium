use zexium_effect_api::placement::{Placement, rotate, translate};

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<8>() else {
        return;
    };
    if params[6] > 0.5 {
        out.fov_deg = params[7].clamp(0.1, 179.9);
        out.keep_size = u32::from(params[6] < 1.5);
    }
    // カメラの位置を中心に向きを変える。
    let camera = [0.0, 0.0, out.camera_distance];
    out.then(translate([-params[0], params[1], params[2]]));
    out.then(rotate(1, params[4], camera));
    out.then(rotate(0, -params[3], camera));
    out.then(rotate(2, -params[5], camera));
}

zexium_effect_api::placement_effect! {
    id: "camera_position",
    name: "CameraPosition",
    category: "Camera",
    apply: apply,
    params: [
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("z", "Z", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("rotation_x", "X軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("rotation_y", "Y軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("rotation_z", "Z軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("fov_mode", "画角の変更", Enum, 0.0, 2.0, 1.0, 0.0, "Keep\0Perspective\0FixedCamera"),
        ("fov", "画角", Float, 0.0, 179.9, 0.1, 45.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
