zexium_effect_api::host_effect! {
    id: "rt_light",
    name: "RtLight",
    category: "Ray Tracing",
    params: [
        ("type", "光源の種類", Enum, 0.0, 2.0, 1.0, 0.0, "点光源\0平行光源\0環境光"),
        ("color", "色", Color, [1.0, 1.0, 1.0, 1.0]),
        ("intensity", "強さ", Float, 0.0, 16.0, 0.01, 1.0),
        ("x", "位置X", Float, -100_000.0, 100_000.0, 1.0, -300.0),
        ("y", "位置Y", Float, -100_000.0, 100_000.0, 1.0, -300.0),
        ("z", "位置Z", Float, -100_000.0, 100_000.0, 1.0, -500.0),
        ("radius", "光源の大きさ", Float, 0.0, 2000.0, 1.0, 20.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
