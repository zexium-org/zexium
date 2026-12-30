zexium_effect_api::fragment_effect! {
    id: "chroma_key2",
    name: "ChromaKey2",
    category: "Color",
    shader: "chroma_key2",
    roi: zexium_effect_api::keep_bounds,
    params: [
        ("key", "キー色", Color, [0.0, 1.0, 0.0, 1.0]),
        ("distance_mode", "距離の計算", Enum, 0.0, 4.0, 1.0, 2.0, "RGB\0YUV\0UV\0CIEDE2000\0ColorDifference"),
        ("threshold", "しきい値", Float, 0.0, 100.0, 0.1, 30.0),
        ("smoothness", "滑らかさ", Float, 0.0, 100.0, 0.1, 2.0),
        ("despill", "色かぶり除去", Float, 0.0, 200.0, 0.1, 0.0),
        ("invert", "反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
