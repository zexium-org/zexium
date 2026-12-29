zexium_effect_api::fragment_effect! {
    id: "chromatic_aberration",
    name: "ChromaticAberration",
    category: "Color",
    shader: "chromatic_aberration",
    params: [
        ("strength", "強度", Float, 0.0, 100.0, 0.1, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
