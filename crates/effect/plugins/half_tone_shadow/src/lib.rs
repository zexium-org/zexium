use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let prepared = buffer("prepared/0");
    passes.draw([0.0; 4], object(), object(), prepared)?;
    let blurred = buffer("blurred/0");
    passes.blur(prepared, blurred, passes.param(4), false)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), blurred, output())
}

zexium_effect_api::fragment_effect! {
    id: "half_tone_shadow",
    name: "HalfToneShadow",
    category: "Decoration",
    shader: "half_tone_shadow",
    render: render,
    params: [
        ("x", "X", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("y", "Y", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 3.0),
        ("layout", "配置", Enum, 0.0, 2.0, 1.0, 2.0, "Triangle\0Rectangle\0Rhombus"),
        ("distance", "網点の間隔", Float, 0.1, 500.0, 0.1, 5.0),
        ("size", "網点の大きさ", Float, 0.0, 100.0, 0.1, 100.0),
        ("strength", "色の強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
