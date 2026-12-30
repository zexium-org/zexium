zexium_effect_api::host_effect! {
    id: "rt_material",
    name: "RtMaterial",
    category: "Ray Tracing",
    params: [
        ("emissive", "発光", Float, 0.0, 16.0, 0.01, 0.0),
        ("reflectivity", "反射", Float, 0.0, 1.0, 0.01, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
