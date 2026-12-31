use zexium_effect_api::placement::Placement;
use zexium_shared_abi::num;

fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<5>() else {
        return;
    };
    // 回転と拡大の基準点を、外接矩形の端か指定の画素へ移す。
    match num::floor_u32(params[0]) {
        1 => out.anchor_unit[0] = -0.5,
        2 => out.anchor_unit[0] = 0.5,
        3 => out.anchor_px[0] = params[2],
        _ => {}
    }
    match num::floor_u32(params[1]) {
        1 => out.anchor_unit[1] = 0.5,
        2 => out.anchor_unit[1] = -0.5,
        3 => out.anchor_px[1] = -params[3],
        _ => {}
    }
    out.keep_position = u32::from(params[4] > 0.5);
}

zexium_effect_api::placement_effect! {
    id: "center_point",
    name: "CenterPoint",
    category: "Drawing",
    apply: apply,
    params: [
        ("horizontal", "横位置", Enum, 0.0, 3.0, 1.0, 0.0, "Center\0Left\0Right\0Custom"),
        ("vertical", "縦位置", Enum, 0.0, 3.0, 1.0, 0.0, "Center\0Top\0Bottom\0Custom"),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("keep_position", "見た目の位置を保つ", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
