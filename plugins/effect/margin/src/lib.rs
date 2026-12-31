use zexium_effect_api::Roi;

/// 後のエフェクトが使う外接矩形を広げる。
fn roi(bounds: Roi, params: &[f32]) -> Roi {
    let Some(params) = params.first_chunk::<4>() else {
        return bounds;
    };
    Roi {
        x: bounds.x - params[2],
        y: bounds.y - params[0],
        w: bounds.w + params[2] + params[3],
        h: bounds.h + params[0] + params[1],
    }
}

zexium_effect_api::placement_effect! {
    id: "margin",
    name: "Margin",
    category: "Drawing",
    roi: roi,
    params: [
        ("top", "上の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("bottom", "下の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("left", "左の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("right", "右の余白", Float, 0.0, 100_000.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
