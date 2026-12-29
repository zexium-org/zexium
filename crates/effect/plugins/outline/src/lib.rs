use zexium_effect_api::ResourceRef;
use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

/// パス番号（`step_info.x`）。
const DILATE: f32 = 0.0;
const COLORIZE: f32 = 1.0;
const COMPOSITE: f32 = 2.0;

/// 正方形の膨張。窓を3倍ずつ広げ、半径 `radius` まで正確に求める。
fn dilate_square(passes: &Passes<'_>, radius: u32) -> Result<ResourceRef, PassError> {
    let buffers = [buffer("dilate_a/0"), buffer("dilate_b/0")];
    let mut targets = buffers.into_iter().cycle();
    let mut input = object();
    for axis in [[1.0, 0.0], [0.0, 1.0]] {
        let mut covered = 0;
        while covered < radius {
            let step = (2 * covered + 1).min(radius - covered);
            let Some(target) = targets.next() else { break };
            let [x, y] = axis.map(|direction: f32| direction * step as f32);
            passes.draw([DILATE, x, y, 0.0], input, object(), target)?;
            input = target;
            covered += step;
        }
    }
    Ok(input)
}

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let thickness = passes.param(0);
    let angular = passes.param(8) > 0.5;
    // 丸い縁はぼかしを二値化する。直線の縁が距離 thickness になるのは、sigma = thickness / 2 で閾値 Φ(-2)。
    let (mask, threshold) = if angular {
        (dilate_square(passes, thickness.round() as u32)?, false)
    } else if thickness > 0.0 {
        let blurred = buffer("blurred/0");
        passes.blur(object(), blurred, thickness / 2.0, false)?;
        (blurred, true)
    } else {
        (object(), false)
    };
    let mut edge = buffer("edge/0");
    passes.draw(
        [COLORIZE, f32::from(u8::from(threshold)), 0.0, 0.0],
        mask,
        object(),
        edge,
    )?;
    if passes.param(1) > 0.0 {
        let softened = buffer("softened/0");
        passes.blur(edge, softened, passes.param(1), false)?;
        edge = softened;
    }
    passes.draw([COMPOSITE, 0.0, 0.0, 0.0], edge, object(), output())
}

zexium_effect_api::fragment_effect! {
    id: "outline",
    name: "Outline",
    category: "Decoration",
    shader: "outline",
    render: render,
    params: [
        ("thickness", "太さ", Float, 0.0, 500.0, 0.1, 3.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 0.0),
        ("x", "X", Float, -500.0, 500.0, 0.1, 0.0),
        ("y", "Y", Float, -500.0, 500.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("zoom", "拡大率", Float, 0.0, 800.0, 0.1, 100.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("outline_only", "縁のみ", Bool, 0.0, 1.0, 1.0, 0.0),
        ("angular", "角を立てる", Bool, 0.0, 1.0, 1.0, 0.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
        ("smoothness", "滑らかさ", Float, 0.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
