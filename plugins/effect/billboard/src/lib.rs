use zexium_effect_api::placement::{BILLBOARD_CYLINDRICAL, BILLBOARD_SPHERICAL, Placement};

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<1>() else {
        return;
    };
    out.billboard = if params[0] > 0.5 {
        BILLBOARD_CYLINDRICAL
    } else {
        BILLBOARD_SPHERICAL
    };
}

zexium_effect_api::placement_effect! {
    id: "billboard",
    name: "Billboard",
    category: "Camera",
    apply: apply,
    params: [
        ("mode", "向き", Enum, 0.0, 1.0, 1.0, 0.0, "Spherical\0Cylindrical"),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
