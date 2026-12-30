use zexium_effect_api::placement::{
    LAZY_ACTIVE, LAZY_CAMERA, LAZY_POSITION, LAZY_ROTATION, LAZY_ZOOM, Placement,
};

fn apply(out: &mut Placement, params: &[f32]) {
    out.lazy = [LAZY_POSITION, LAZY_ZOOM, LAZY_ROTATION, LAZY_CAMERA]
        .iter()
        .zip(params)
        .filter(|(_, value)| **value > 0.5)
        .fold(LAZY_ACTIVE, |bits, (bit, _)| bits | bit);
}

zexium_effect_api::placement_effect! {
    id: "draw_lazy",
    name: "DrawLazy",
    category: "Drawing",
    apply: apply,
    params: [
        ("position", "座標を反映", Bool, 0.0, 1.0, 1.0, 0.0),
        ("zoom", "拡大率を反映", Bool, 0.0, 1.0, 1.0, 0.0),
        ("rotation", "回転を反映", Bool, 0.0, 1.0, 1.0, 0.0),
        ("camera", "カメラを反映", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
