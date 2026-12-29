zexium_effect_api::fragment_effect! {
    id: "fill_foreground",
    name: "FillForeground",
    category: "Decoration",
    shader: "fill_foreground",
    params: [
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("brush_only", "塗りのみ", Bool, 0.0, 1.0, 1.0, 0.0),
        ("color", "色", Color, [1.0, 1.0, 1.0, 1.0]),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
