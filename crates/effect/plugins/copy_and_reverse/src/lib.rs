zexium_effect_api::fragment_effect! {
    id: "copy_and_reverse",
    name: "CopyAndReverse",
    category: "Distortion",
    shader: "copy_and_reverse",
    params: [
        ("side", "方向", Enum, 0.0, 3.0, 1.0, 1.0, "Top\0Bottom\0Left\0Right"),
        ("distance", "距離", Float, -500.0, 500.0, 0.1, 0.0),
        ("flip_vertical", "上下反転", Bool, 0.0, 1.0, 1.0, 1.0),
        ("flip_horizontal", "左右反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("centering", "中心合わせ", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
