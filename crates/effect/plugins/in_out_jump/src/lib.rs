zexium_effect_api::fragment_effect! {
    id: "in_out_jump",
    name: "InOutJump",
    category: "Transition",
    shader: "in_out_jump",
    params: [
        ("jump_height", "跳躍の高さ", Float, 0.0, 500.0, 0.1, 100.0),
        ("stretch", "伸び", Float, 0.0, 30.0, 0.1, 10.0),
        ("period", "跳躍時間（秒）", Float, 0.0, 1.0, 0.01, 0.5),
        ("distortion", "潰れ", Float, 0.0, 30.0, 0.1, 25.0),
        ("interval", "間隔（秒）", Float, 0.0, 1.0, 0.01, 0.3),
        ("x", "X", Float, -2000.0, 2000.0, 0.1, 1000.0),
        ("y", "Y", Float, -500.0, 500.0, 0.1, 0.0),
        ("reverse_in", "登場時に反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("reverse_out", "退場時に反転", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_in", "登場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_out", "退場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("seconds", "効果時間（秒）", Float, 0.0, 10.0, 0.01, 3.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
