zexium_effect_api::fragment_effect! {
    id: "fill_background",
    name: "FillBackground",
    category: "Decoration",
    shader: "fill_background",
    params: [
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("radius", "角の丸み", Float, 0.0, 500.0, 0.1, 0.0),
        ("background_only", "背景のみ", Bool, 0.0, 1.0, 1.0, 0.0),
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
