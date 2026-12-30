zexium_effect_api::fragment_effect! {
    id: "gamma_correction",
    name: "GammaCorrection",
    category: "Color",
    shader: "gamma_correction",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("gamma", "ガンマ", Float, 0.01, 10.0, 0.01, 1.0),
        ("gamma_r", "ガンマ R", Float, 0.01, 10.0, 0.01, 1.0),
        ("gamma_g", "ガンマ G", Float, 0.01, 10.0, 0.01, 1.0),
        ("gamma_b", "ガンマ B", Float, 0.01, 10.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
