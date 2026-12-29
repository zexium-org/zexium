zexium_effect_api::fragment_effect! {
    id: "chroma_key",
    name: "ChromaKey",
    category: "Color",
    shader: "chroma_key",
    params: [
        ("key_r", "キー色 R", Float, 0.0, 1.0, 0.01, 0.0),
        ("key_g", "キー色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("key_b", "キー色 B", Float, 0.0, 1.0, 0.01, 0.0),
        ("tolerance", "許容値", Float, 0.0, 100.0, 0.1, 10.0),
        ("feather", "境界をぼかす", Bool, 0.0, 1.0, 1.0, 0.0),
        ("invert", "反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
