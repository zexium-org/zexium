zexium_effect_api::fragment_effect! {
    id: "random_zoom",
    name: "RandomZoom",
    category: "Animation",
    shader: "random_zoom",
    params: [
        ("zoom", "拡大率", Float, 0.0, 800.0, 0.1, 0.0),
        ("zoom_x", "拡大率X", Float, 0.0, 800.0, 0.1, 100.0),
        ("zoom_y", "拡大率Y", Float, 0.0, 800.0, 0.1, 100.0),
        ("span", "間隔（秒）", Float, 0.0, 100.0, 0.01, 0.13),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
