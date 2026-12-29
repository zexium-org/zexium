zexium_effect_api::fragment_effect! {
    id: "sharpen",
    name: "Sharpen",
    category: "Blur",
    shader: "sharpen",
    params: [
        ("sharpness", "鮮明度", Float, 0.0, 10.0, 0.1, 0.0),
        ("threshold", "しきい値", Float, 0.0, 100.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
