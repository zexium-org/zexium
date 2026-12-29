zexium_effect_api::fragment_effect! {
    id: "in_out_get_up",
    name: "InOutGetUp",
    category: "Animation",
    shader: "in_out_get_up",
    params: [
        ("base", "基準辺", Enum, 0.0, 7.0, 1.0, 1.0, "Top\0Bottom\0Left\0Right\0CenterX\0CenterY\0TrueCenterX\0TrueCenterY"),
        ("direction", "向き", Enum, 0.0, 1.0, 1.0, 0.0, "Back\0Front"),
        ("is_3d", "立体", Bool, 0.0, 1.0, 1.0, 0.0),
        ("is_in", "登場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_out", "退場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("seconds", "効果時間（秒）", Float, 0.0, 10.0, 0.01, 0.5),
        ("easing", "補間", Enum, 0.0, 11.0, 1.0, 0.0, "Linear\0Sine\0Quad\0Cubic\0Quart\0Quint\0Expo\0Circ\0Back\0Elastic\0Bounce\0Jump"),
        ("ease_mode", "補間の向き", Enum, 0.0, 3.0, 1.0, 1.0, "In\0Out\0InOut\0OutIn"),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
