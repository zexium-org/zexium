zexium_effect_api::fragment_effect! {
    id: "xy_to_polar_transform",
    name: "XYToPolarTransform",
    category: "Utility",
    shader: "xy_to_polar_transform",
    params: [
        ("x_range", "Xの周期", Float, 0.0, 100000.0, 0.1, 500.0),
        ("clockwise", "時計回り", Bool, 0.0, 1.0, 1.0, 1.0),
        ("sync_rotation", "回転を同期", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
