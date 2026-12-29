zexium_effect_api::fragment_effect! {
    id: "noise_reduction",
    name: "NoiseReduction",
    category: "Color",
    shader: "noise_reduction",
    params: [
        ("strength", "強度", Float, 0.0, 100.0, 0.1, 100.0),
        ("range", "範囲", Float, 1.0, 8.0, 1.0, 2.0),
        ("threshold", "しきい値", Float, 0.0, 200.0, 1.0, 20.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
