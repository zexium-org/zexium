use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let prepared = buffer("prepared/0");
    passes.draw([0.0; 4], object(), object(), prepared)?;
    let blurred = buffer("blurred/0");
    passes.blur(prepared, blurred, passes.param(3), false)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), blurred, output())
}

zexium_effect_api::fragment_effect! {
    id: "inner_half_tone_shadow",
    name: "InnerHalfToneShadow",
    category: "Decoration",
    shader: "inner_half_tone_shadow",
    render: render,
    params: [
        ("x", "X", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("y", "Y", Float, -100000.0, 100000.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 20.0),
        ("blend_mode", "合成モード", Enum, 0.0, 32.0, 1.0, 0.0, "Normal\0Dissolve\0Darker\0Multiply\0ColorBurn\0LinearBurn\0Subtract\0Lighter\0Screen\0ColorDodge\0LinearDodge\0Add\0Overlay\0SoftLight\0HardLight\0Difference\0VividLight\0LinearLight\0PinLight\0HardMix\0Exclusion\0DarkerColor\0LighterColor\0Division\0Hue\0Saturation\0Color\0Luminosity\0DestinationOver\0DestinationOut\0SourceAtop\0XOR\0MaskInvert"),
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
