zexium_effect_api::fragment_effect! {
    id: "random_skew",
    name: "RandomSkew",
    category: "Animation",
    shader: "random_skew",
    params: [
        ("angle_x", "傾斜角X", Float, -90.0, 90.0, 0.1, 0.0),
        ("angle_y", "傾斜角Y", Float, -90.0, 90.0, 0.1, 0.0),
        ("center_point", "中心位置", Enum, 0.0, 5.0, 1.0, 0.0, "Center\0Top\0Bottom\0Left\0Right\0Custom"),
        ("center_x", "中心X", Float, -500.0, 500.0, 0.1, 0.0),
        ("center_y", "中心Y", Float, -500.0, 500.0, 0.1, 0.0),
        ("span", "間隔（秒）", Float, 0.0, 100.0, 0.01, 0.13),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
