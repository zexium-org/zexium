use zexium_effect_api::placement::{Placement, translate};

/// `x` `y` `zoom` は解析が書き込む追跡結果。開始位置からの移動量（画素、y は下が正）と倍率。
fn apply(out: &mut Placement, params: &[f32]) {
    let Some(params) = params.first_chunk::<6>() else {
        return;
    };
    let sign = if params[3] > 0.5 { -1.0 } else { 1.0 };
    out.then(translate([sign * params[0], -sign * params[1], 0.0]));
    let zoom = params[2] / 100.0;
    if params[5] > 0.5 || zoom <= 0.0 {
        return;
    }
    out.zoom *= if params[4] > 0.5 { zoom.recip() } else { zoom };
}

zexium_effect_api::placement_effect! {
    id: "motion_tracking",
    name: "MotionTracking",
    category: "Composition",
    apply: apply,
    params: [
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("zoom", "拡大率", Float, 0.0, 10000.0, 0.1, 100.0),
        ("reverse", "反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("reverse_zoom", "拡大率を反転", Bool, 0.0, 1.0, 1.0, 0.0),
        ("fixed_size", "大きさを固定", Bool, 0.0, 1.0, 1.0, 0.0),
        ("target", "追跡対象", Enum, 0.0, 1.0, 1.0, 0.0, "Background\0CurrentItem"),
        ("rect_x", "追跡枠X", Float, -100_000.0, 100_000.0, 1.0, 0.0),
        ("rect_y", "追跡枠Y", Float, -100_000.0, 100_000.0, 1.0, 0.0),
        ("rect_width", "追跡枠の幅", Float, 1.0, 100_000.0, 1.0, 100.0),
        ("rect_height", "追跡枠の高さ", Float, 1.0, 100_000.0, 1.0, 100.0),
        ("smooth", "なめらかさ", Float, 0.0, 100.0, 1.0, 0.0),
        ("analyze", "解析", Button, 0.0, 0.0, 0.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
