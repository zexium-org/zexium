zexium_effect_api::fragment_effect! {
    id: "polar_transform",
    name: "PolarTransform",
    category: "Distortion",
    shader: "polar_transform",
    params: [
        ("core_width", "中心幅", Float, 0.0, 2000.0, 0.1, 0.0),
        ("twist", "ねじれ角", Float, -2880.0, 2880.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
