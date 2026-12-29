zexium_effect_api::fragment_effect! {
    id: "zoom",
    name: "Zoom",
    category: "Distortion",
    shader: "zoom",
    params: [
        ("zoom", "拡大率", Float, 0.0, 800.0, 0.1, 100.0),
        ("zoom_x", "拡大率X", Float, 0.0, 800.0, 0.1, 100.0),
        ("zoom_y", "拡大率Y", Float, 0.0, 800.0, 0.1, 100.0),
        ("nearest", "ドットを保つ", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
