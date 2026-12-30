zexium_effect_api::fragment_effect! {
    id: "preview_only",
    name: "PreviewOnly",
    category: "Drawing",
    shader: "preview_only",
    params: [
        ("playing", "再生中", Bool, 0.0, 1.0, 1.0, 1.0),
        ("paused", "停止中", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
