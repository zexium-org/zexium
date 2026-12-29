zexium_effect_api::fragment_effect! {
    id: "in_out_transition_image",
    name: "InOutTransitionImage",
    category: "InOut",
    shader: "in_out_transition_image",
    texture: 0,
    params: [
        ("file", "画像ファイル", FilePath, 0.0, 0.0, 0.0, 0.0),
        ("tolerance", "ぼかし", Float, 0.0, 100.0, 0.1, 3.0),
        ("angle", "角度", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("keep_aspect", "縦横比を保持", Bool, 0.0, 1.0, 1.0, 1.0),
        ("fixed_scale", "回転しても拡大率を固定", Bool, 0.0, 1.0, 1.0, 0.0),
        ("in", "登場時", Bool, 0.0, 1.0, 1.0, 1.0),
        ("reversed_in", "登場を反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("out", "退場時", Bool, 0.0, 1.0, 1.0, 1.0),
        ("reversed_out", "退場を反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("time", "効果時間", Float, 0.0, 100000.0, 0.01, 0.5),
        ("easing", "補間", Enum, 0.0, 10.0, 1.0, 0.0, "Linear\0Sine\0Quad\0Cubic\0Quart\0Quint\0Expo\0Circ\0Back\0Elastic\0Bounce"),
        ("easing_mode", "緩急", Enum, 0.0, 3.0, 1.0, 2.0, "In\0Out\0InOut\0OutIn"),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
