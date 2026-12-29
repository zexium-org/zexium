zexium_effect_api::fragment_effect! {
    id: "crop_by_angle",
    name: "CropByAngle",
    category: "Distortion",
    shader: "crop_by_angle",
    params: [
        ("x", "X", Float, -2000.0, 2000.0, 0.1, 0.0),
        ("y", "Y", Float, -2000.0, 2000.0, 0.1, 0.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 0.0),
        ("width", "幅", Float, -2000.0, 2000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
