zexium_effect_api::fragment_effect! {
    id: "arc_bend",
    name: "ArcBend",
    category: "Distortion",
    shader: "arc_bend",
    params: [
        ("bend_angle", "曲げ角", Float, -360.0, 360.0, 0.1, 0.0),
        ("axis_angle", "軸の角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("anchor", "基準位置", Float, 0.0, 100.0, 0.1, 50.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
