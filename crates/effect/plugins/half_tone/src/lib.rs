zexium_effect_api::fragment_effect! {
    id: "half_tone",
    name: "HalfTone",
    category: "Decoration",
    shader: "half_tone",
    params: [
        ("layout", "配置", Enum, 0.0, 2.0, 1.0, 2.0, "Triangle\0Rectangle\0Rhombus"),
        ("distance", "網点の間隔", Float, 0.1, 500.0, 0.1, 5.0),
        ("size", "網点の大きさ", Float, 0.0, 100.0, 0.1, 100.0),
        ("strength", "色の強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
