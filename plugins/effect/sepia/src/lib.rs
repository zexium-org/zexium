zexium_effect_api::fragment_effect! {
    id: "sepia",
    name: "Sepia",
    category: "Color",
    shader: "sepia",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("intensity", "セピア度", Float, 0.0, 100.0, 0.1, 0.5),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
