zexium_effect_api::host_effect! {
    id: "rt_depth_of_field",
    name: "RtDepthOfField",
    category: "Ray Tracing",
    params: [
        ("focus", "ピント位置Z", Float, -100_000.0, 100_000.0, 1.0, 0.0),
        ("aperture", "絞り", Float, 0.0, 500.0, 0.1, 40.0),
        ("max_radius", "最大のぼけ", Float, 0.0, 64.0, 0.1, 24.0),
        ("blades", "絞り羽根", Float, 0.0, 12.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
