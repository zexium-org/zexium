zexium_effect_api::host_effect! {
    id: "bloom",
    name: "Bloom",
    category: "Light",
    params: [
        ("threshold", "しきい値", Float, 0.0, 4.0, 0.01, 0.8),
        ("knee", "しきい値の幅", Float, 0.0, 2.0, 0.01, 0.5),
        ("strength", "強さ", Float, 0.0, 8.0, 0.01, 1.0),
        ("levels", "広がり", Float, 1.0, 8.0, 1.0, 5.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
