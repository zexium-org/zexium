zexium_effect_api::fragment_effect! {
    id: "in_out_random_line",
    name: "InOutRandomLine",
    category: "Transition",
    shader: "in_out_random_line",
    params: [
        ("direction", "方向", Enum, 0.0, 1.0, 1.0, 0.0, "Horizontal\0Vertical"),
        ("lines", "本数", Float, 1.0, 10000.0, 1.0, 4000.0),
        ("randomness", "ランダム度", Float, 0.0, 100.0, 0.1, 100.0),
        ("is_in", "登場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_out", "退場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("seconds", "効果時間（秒）", Float, 0.0, 10.0, 0.01, 0.3),
        ("easing_type", "イージング", Enum, 0.0, 11.0, 1.0, 6.0, "Linear\0Sine\0Quad\0Cubic\0Quart\0Quint\0Expo\0Circ\0Back\0Elastic\0Bounce\0Jump"),
        ("easing_mode", "イージング方向", Enum, 0.0, 3.0, 1.0, 1.0, "In\0Out\0InOut\0OutIn"),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
