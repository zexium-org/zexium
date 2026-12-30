zexium_effect_api::fragment_effect! {
    id: "opacity",
    name: "Opacity",
    category: "Basic",
    shader: "opacity",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
