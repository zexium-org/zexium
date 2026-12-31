use zexium_effect_api::placement::{Placement, rotate, translate};

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<9>() else {
        return;
    };
    if params[7] > 0.5 {
        out.fov_deg = params[8].clamp(0.1, 179.9);
        out.keep_size = u32::from(params[7] < 1.5);
    }
    // 半径 1000 を基準に、回り込む中心を奥行き方向へずらす。
    let pivot = [0.0, 0.0, 1000.0 - params[3]];
    out.then(translate([-params[0], params[1], -params[2]]));
    out.then(translate(pivot));
    out.then(rotate(1, -params[5], pivot));
    out.then(rotate(0, params[4], pivot));
    out.then(rotate(2, -params[6], pivot));
}

zexium_effect_api::placement_effect! {
    id: "camera_wraparound",
    name: "CameraWraparound",
    category: "Camera",
    apply: apply,
    params: [
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("z", "Z", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("radius", "半径", Float, -100_000.0, 100_000.0, 0.1, 1000.0),
        ("rotation_x", "X軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("rotation_y", "Y軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("rotation_z", "Z軸回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("fov_mode", "画角の変更", Enum, 0.0, 2.0, 1.0, 0.0, "Keep\0Perspective\0FixedCamera"),
        ("fov", "画角", Float, 0.0, 179.9, 0.1, 45.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
