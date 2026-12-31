zexium_effect_api::fragment_effect! {
    id: "texture",
    name: "Texture",
    category: "Decoration",
    shader: "texture",
    texture: 0,
    params: [
        ("file", "画像ファイル", FilePath, 0.0, 0.0, 0.0, 0.0),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("zoom", "拡大率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("rotation", "回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("inverted", "左右反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
