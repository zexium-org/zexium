zexium_effect_api::fragment_effect! {
    id: "background_image",
    name: "BackgroundImage",
    category: "Decoration",
    shader: "background_image",
    texture: 0,
    params: [
        ("file", "画像ファイル", FilePath, 0.0, 0.0, 0.0, 0.0),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("zoom", "拡大率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("top", "上の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("bottom", "下の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("left", "左の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("right", "右の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
