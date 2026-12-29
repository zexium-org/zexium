use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let grown = buffer("grown/0");
    passes.blur(object(), grown, passes.param(0) / 2.0, false)?;
    let mask = buffer("mask/0");
    passes.draw([0.0; 4], object(), grown, mask)?;
    let softened = buffer("softened/0");
    passes.blur(mask, softened, passes.param(2), false)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), softened, output())
}

zexium_effect_api::fragment_effect! {
    id: "half_tone_outline",
    name: "HalfToneOutline",
    category: "Decoration",
    shader: "half_tone_outline",
    render: render,
    params: [
        ("stroke_thickness", "太さ", Float, 0.0, 500.0, 0.1, 20.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("blur", "ぼかし", Float, 0.0, 1000.0, 0.1, 10.0),
        ("outline_only", "縁のみ", Bool, 0.0, 1.0, 1.0, 0.0),
        ("layout", "配置", Enum, 0.0, 2.0, 1.0, 2.0, "Triangle\0Rectangle\0Rhombus"),
        ("distance", "網点の間隔", Float, 0.1, 500.0, 0.1, 15.0),
        ("size", "網点の大きさ", Float, 0.0, 100.0, 0.1, 100.0),
        ("strength", "色の強さ", Float, 0.0, 100.0, 0.1, 0.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 1.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
