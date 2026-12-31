zexium_effect_api::host_effect! {
    id: "tone_curve",
    name: "ToneCurve",
    category: "Color",
    params: [
        ("channel", "対象", Enum, 0.0, 3.0, 1.0, 0.0, "全色\0赤\0緑\0青"),
        ("black", "黒", Float, -1.0, 2.0, 0.01, 0.0),
        ("shadow", "暗部", Float, -1.0, 2.0, 0.01, 0.333_333_3),
        ("highlight", "明部", Float, -1.0, 2.0, 0.01, 0.666_666_7),
        ("white", "白", Float, -1.0, 2.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
