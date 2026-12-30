zexium_effect_api::host_effect! {
    id: "rt_motion_blur",
    name: "RtMotionBlur",
    category: "Ray Tracing",
    params: [
        ("shutter", "シャッター開角", Float, 0.0, 720.0, 1.0, 180.0),
        ("samples", "サンプル数", Float, 2.0, 64.0, 1.0, 16.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
