zexium_effect_api::fragment_effect! {
    id: "random_move",
    name: "RandomMove",
    category: "Animation",
    shader: "random_move",
    params: [
        ("x", "X", Float, 0.0, 500.0, 0.1, 100.0),
        ("y", "Y", Float, 0.0, 500.0, 0.1, 100.0),
        ("span", "間隔（秒）", Float, 0.0, 100.0, 0.01, 0.13),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
