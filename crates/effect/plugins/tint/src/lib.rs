zexium_effect_api::fragment_effect! {
    id: "tint",
    name: "Tint",
    category: "Color",
    shader: "tint",
    params: [
        ("color", "色", Color, [1.0, 1.0, 1.0, 1.0]),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
