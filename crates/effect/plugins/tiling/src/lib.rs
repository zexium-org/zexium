zexium_effect_api::fragment_effect! {
    id: "tiling",
    name: "Tiling",
    category: "Distortion",
    shader: "tiling",
    params: [
        ("x", "X", Float, 1.0, 100.0, 1.0, 3.0),
        ("y", "Y", Float, 1.0, 100.0, 1.0, 3.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
