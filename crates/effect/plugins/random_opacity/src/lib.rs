zexium_effect_api::fragment_effect! {
    id: "random_opacity",
    name: "RandomOpacity",
    category: "Animation",
    shader: "random_opacity",
    params: [
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 0.0),
        ("span", "間隔（秒）", Float, 0.0, 100.0, 0.01, 0.13),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
