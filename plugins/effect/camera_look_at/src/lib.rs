use zexium_effect_api::placement::{Placement, look_at, rotate, translate};

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<9>() else {
        return;
    };
    if params[7] > 0.5 {
        out.fov_deg = params[8].clamp(0.1, 179.9);
        out.keep_size = u32::from(params[7] < 1.5);
    }
    let camera = [0.0, 0.0, out.camera_distance];
    // 入力は y が下、z が奥向き。
    let eye = [params[0], -params[1], -params[2]];
    let target = [params[3], -params[4], -params[5]];
    out.then(translate(camera.map(|v| -v)));
    out.then(look_at(eye, target));
    out.then(translate(camera));
    out.then(rotate(2, -params[6], camera));
}

zexium_effect_api::placement_effect! {
    id: "camera_look_at",
    name: "CameraLookAt",
    category: "Camera",
    apply: apply,
    params: [
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("z", "Z", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("look_x", "注視点X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("look_y", "注視点Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("look_z", "注視点Z", Float, -100_000.0, 100_000.0, 0.1, 1000.0),
        ("roll", "回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("fov_mode", "画角の変更", Enum, 0.0, 2.0, 1.0, 0.0, "Keep\0Perspective\0FixedCamera"),
        ("fov", "画角", Float, 0.0, 179.9, 0.1, 45.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
