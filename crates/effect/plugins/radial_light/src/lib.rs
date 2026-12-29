zexium_effect_api::fragment_effect! {
    id: "radial_light",
    name: "RadialLight",
    category: "Light",
    shader: "radial_light",
    params: [
        ("value", "強さ", Float, 0.0, 100.0, 0.1, 10.0),
        ("x", "X", Float, -500.0, 500.0, 0.1, 0.0),
        ("y", "Y", Float, -500.0, 500.0, 0.1, 0.0),
        ("hard", "境界を固定", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
