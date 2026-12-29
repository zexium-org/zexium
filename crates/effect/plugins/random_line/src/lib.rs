zexium_effect_api::fragment_effect! {
    id: "random_line",
    name: "RandomLine",
    category: "Distortion",
    shader: "random_line",
    params: [
        ("progress", "進行", Float, 0.0, 100.0, 0.1, 50.0),
        ("direction", "方向", Enum, 0.0, 1.0, 1.0, 0.0, "Horizontal\0Vertical"),
        ("lines", "本数", Float, 1.0, 10000.0, 1.0, 4000.0),
        ("randomness", "ランダム度", Float, 0.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
