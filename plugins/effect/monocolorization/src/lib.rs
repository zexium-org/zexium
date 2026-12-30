zexium_effect_api::fragment_effect! {
    id: "monocolorization",
    name: "Monocolorization",
    category: "Color",
    shader: "monocolorization",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("color", "色", Color, [1.0, 1.0, 1.0, 1.0]),
        ("keep_brightness", "輝度を保持する", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
