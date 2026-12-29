zexium_effect_api::fragment_effect! {
    id: "polar_draw_position",
    name: "PolarDrawPosition",
    category: "Utility",
    shader: "polar_draw_position",
    params: [
        ("radius", "半径", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("sync_rotation", "回転を同期", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
