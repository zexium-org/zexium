use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let blurred = buffer("blurred/0");
    passes.blur(object(), blurred, passes.param(3), false)?;
    passes.draw([0.0; 4], blurred, object(), output())
}

zexium_effect_api::fragment_effect! {
    id: "inner_shadow",
    name: "InnerShadow",
    category: "Decoration",
    shader: "inner_shadow",
    render: render,
    params: [
        ("x", "X", Float, -500.0, 500.0, 0.1, 0.0),
        ("y", "Y", Float, -500.0, 500.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 50.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 3.0),
        ("color_r", "色 R", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_g", "色 G", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_b", "色 B", Float, 0.0, 1.0, 0.01, 0.0),
        ("color_a", "色 A", Float, 0.0, 1.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
