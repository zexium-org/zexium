zexium_effect_api::fragment_effect! {
    id: "circular_duplicator",
    name: "CircularDuplicator",
    category: "Utility",
    shader: "circular_duplicator",
    params: [
        ("count", "個数", Float, 1.0, 512.0, 1.0, 4.0),
        ("radius", "半径", Float, -100000.0, 100000.0, 0.1, 100.0),
        ("rate", "円周の割合", Float, 0.0, 100000.0, 0.1, 100.0),
        ("synced_angle", "角度を同期", Bool, 0.0, 1.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
