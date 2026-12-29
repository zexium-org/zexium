zexium_effect_api::fragment_effect! {
    id: "directional_blur",
    name: "DirectionalBlur",
    category: "Blur",
    shader: "directional_blur",
    params: [
        ("standard_deviation", "ぼかし", Float, 0.0, 250.0, 0.1, 100.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("hard", "境界を固定", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
