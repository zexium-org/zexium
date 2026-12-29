zexium_effect_api::fragment_effect! {
    id: "repeat_rotate",
    name: "RepeatRotate",
    category: "Animation",
    shader: "repeat_rotate",
    params: [
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 30.0),
        ("span", "間隔（秒）", Float, 0.0, 100.0, 0.01, 1.0),
        ("easing_type", "イージング", Enum, 0.0, 11.0, 1.0, 1.0, "Linear\0Sine\0Quad\0Cubic\0Quart\0Quint\0Expo\0Circ\0Back\0Elastic\0Bounce\0Jump"),
        ("easing_mode", "イージング方向", Enum, 0.0, 3.0, 1.0, 2.0, "In\0Out\0InOut\0OutIn"),
        ("centering", "中心合わせ", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
