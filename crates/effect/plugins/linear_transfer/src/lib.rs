zexium_effect_api::fragment_effect! {
    id: "linear_transfer",
    name: "LinearTransfer",
    category: "Color",
    shader: "linear_transfer",
    params: [
        ("intercept_r", "切片 R", Float, -100.0, 100.0, 0.1, 0.0),
        ("slope_r", "傾き R", Float, -100.0, 100.0, 0.1, 100.0),
        ("intercept_g", "切片 G", Float, -100.0, 100.0, 0.1, 0.0),
        ("slope_g", "傾き G", Float, -100.0, 100.0, 0.1, 100.0),
        ("intercept_b", "切片 B", Float, -100.0, 100.0, 0.1, 0.0),
        ("slope_b", "傾き B", Float, -100.0, 100.0, 0.1, 100.0),
        ("intercept_a", "切片 A", Float, -100.0, 100.0, 0.1, 0.0),
        ("slope_a", "傾き A", Float, -100.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
