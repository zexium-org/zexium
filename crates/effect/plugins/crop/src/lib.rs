zexium_effect_api::fragment_effect! {
    id: "crop",
    name: "Crop",
    category: "Distortion",
    shader: "crop",
    params: [
        ("top", "上", Float, 0.0, 500.0, 0.1, 0.0),
        ("bottom", "下", Float, 0.0, 500.0, 0.1, 0.0),
        ("left", "左", Float, 0.0, 500.0, 0.1, 0.0),
        ("right", "右", Float, 0.0, 500.0, 0.1, 0.0),
        ("centering", "中心合わせ", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
