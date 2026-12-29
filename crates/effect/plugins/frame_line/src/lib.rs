zexium_effect_api::fragment_effect! {
    id: "frame_line",
    name: "FrameLine",
    category: "Decoration",
    shader: "frame_line",
    params: [
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("thickness", "太さ", Float, 0.0, 500.0, 0.1, 10.0),
        ("placement", "配置", Enum, 0.0, 1.0, 1.0, 1.0, "Front\0Back"),
        ("kind", "種類", Enum, 0.0, 4.0, 1.0, 0.0, "All\0Top\0Bottom\0Left\0Right"),
        ("top", "上", Float, -500.0, 500.0, 0.1, 0.0),
        ("bottom", "下", Float, -500.0, 500.0, 0.1, 0.0),
        ("left", "左", Float, -500.0, 500.0, 0.1, 0.0),
        ("right", "右", Float, -500.0, 500.0, 0.1, 0.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
