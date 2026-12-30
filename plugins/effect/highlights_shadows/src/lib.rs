zexium_effect_api::fragment_effect! {
    id: "highlights_shadows",
    name: "HighlightsAndShadows",
    category: "Color",
    shader: "highlights_shadows",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("highlights", "ハイライト", Float, -100.0, 100.0, 0.1, 0.0),
        ("shadows", "シャドウ", Float, -100.0, 100.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
