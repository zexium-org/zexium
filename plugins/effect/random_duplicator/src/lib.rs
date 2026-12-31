zexium_effect_api::fragment_effect! {
    id: "random_duplicator",
    name: "RandomDuplicator",
    category: "Utility",
    shader: "random_duplicator",
    params: [
        ("count", "個数", Float, 1.0, 512.0, 1.0, 1.0),
        ("range", "範囲", Float, 0.0, 100_000.0, 0.1, 500.0),
        ("rotation", "回転", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("random_move", "ランダム移動", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("random_rotation", "ランダム回転", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("random_seed", "シード", Float, 0.0, 100_000.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
