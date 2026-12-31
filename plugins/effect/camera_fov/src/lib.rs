use zexium_effect_api::placement::Placement;

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<2>() else {
        return;
    };
    out.fov_deg = params[1].clamp(0.1, 179.9);
    out.keep_size = u32::from(params[0] < 0.5);
}

zexium_effect_api::placement_effect! {
    id: "camera_fov",
    name: "CameraFov",
    category: "Camera",
    apply: apply,
    params: [
        ("mode", "方式", Enum, 0.0, 1.0, 1.0, 0.0, "Perspective\0FixedCamera"),
        ("fov", "画角", Float, 0.0, 179.9, 0.1, 45.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
