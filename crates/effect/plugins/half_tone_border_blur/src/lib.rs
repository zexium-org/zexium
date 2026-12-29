use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let blurred = buffer("blurred/0");
    passes.blur(object(), blurred, passes.param(0), false)?;
    let mask = buffer("mask/0");
    passes.draw([0.0; 4], object(), blurred, mask)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), mask, output())
}

zexium_effect_api::fragment_effect! {
    id: "half_tone_border_blur",
    name: "HalfToneBorderBlur",
    category: "Decoration",
    shader: "half_tone_border_blur",
    render: render,
    params: [
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 10.0),
        ("layout", "配置", Enum, 0.0, 2.0, 1.0, 2.0, "Triangle\0Rectangle\0Rhombus"),
        ("distance", "網点の間隔", Float, 0.1, 500.0, 0.1, 5.0),
        ("size", "網点の大きさ", Float, 0.0, 100.0, 0.1, 100.0),
        ("strength", "色の強さ", Float, 0.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
