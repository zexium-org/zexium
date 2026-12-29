zexium_effect_api::fragment_effect! {
    id: "monocolorization",
    name: "Monocolorization",
    category: "Color",
    shader: "monocolorization",
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
        ("keep_brightness", "輝度を保持する", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
