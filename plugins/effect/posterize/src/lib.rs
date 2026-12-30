zexium_effect_api::fragment_effect! {
    id: "posterize",
    name: "Posterize",
    category: "Color",
    shader: "posterize",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("levels_r", "階調 R", Float, 2.0, 16.0, 1.0, 4.0),
        ("levels_g", "階調 G", Float, 2.0, 16.0, 1.0, 4.0),
        ("levels_b", "階調 B", Float, 2.0, 16.0, 1.0, 4.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
