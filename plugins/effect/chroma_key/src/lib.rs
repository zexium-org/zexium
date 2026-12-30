zexium_effect_api::fragment_effect! {
    id: "chroma_key",
    name: "ChromaKey",
    category: "Color",
    shader: "chroma_key",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("key", "キー色", Color, [0.0, 1.0, 0.0, 1.0]),
        ("tolerance", "許容値", Float, 0.0, 100.0, 0.1, 10.0),
        ("feather", "境界をぼかす", Bool, 0.0, 1.0, 1.0, 0.0),
        ("invert", "反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
