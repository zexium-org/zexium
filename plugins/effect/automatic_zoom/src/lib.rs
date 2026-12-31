zexium_effect_api::fragment_effect! {
    id: "automatic_zoom",
    name: "AutomaticZoom",
    category: "Utility",
    shader: "automatic_zoom",
    params: [
        ("mode", "方向", Enum, 0.0, 2.0, 1.0, 0.0, "DownOnly\0UpOnly\0Both"),
        ("target", "基準", Enum, 0.0, 2.0, 1.0, 0.0, "WidthHeight\0Width\0Height"),
        ("margin_top", "上下の余白", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("margin_left", "左右の余白", Float, -100_000.0, 100_000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
