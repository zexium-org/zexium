zexium_effect_api::host_effect! {
    id: "extrude",
    name: "Extrude",
    category: "3D",
    params: [
        ("depth", "厚み", Float, 0.0, 2000.0, 1.0, 50.0),
        ("side", "側面の明るさ", Float, 0.0, 1.0, 0.01, 0.6),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
