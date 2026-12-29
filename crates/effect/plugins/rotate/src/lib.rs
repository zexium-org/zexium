zexium_effect_api::fragment_effect! {
    id: "rotate",
    name: "Rotate",
    category: "Distortion",
    shader: "rotate",
    params: [
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
