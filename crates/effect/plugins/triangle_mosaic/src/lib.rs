zexium_effect_api::fragment_effect! {
    id: "triangle_mosaic",
    name: "TriangleMosaic",
    category: "Blur",
    shader: "triangle_mosaic",
    params: [
        ("size", "セルサイズ", Float, 1.0, 500.0, 0.1, 10.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
