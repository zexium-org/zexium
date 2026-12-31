zexium_effect_api::fragment_effect! {
    id: "draw_position",
    name: "DrawPosition",
    category: "Utility",
    shader: "draw_position",
    params: [
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
