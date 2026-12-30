zexium_effect_api::fragment_effect! {
    id: "exposure",
    name: "Exposure",
    category: "Color",
    shader: "exposure",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("exposure", "露出", Float, -200.0, 200.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
