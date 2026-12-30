zexium_effect_api::host_effect! {
    id: "color_wheels",
    name: "ColorWheels",
    category: "Color",
    params: [
        ("lift", "影の色", Color, [0.0, 0.0, 0.0, 1.0]),
        ("gamma", "中間の明るさ", Float, 0.1, 4.0, 0.01, 1.0),
        ("gain", "光の色", Color, [1.0, 1.0, 1.0, 1.0]),
        ("saturation", "彩度", Float, 0.0, 4.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
