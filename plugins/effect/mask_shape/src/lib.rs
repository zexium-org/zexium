use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let shape = buffer("shape/0");
    passes.draw([0.0; 4], object(), object(), shape)?;
    let softened = buffer("softened/0");
    passes.blur(shape, softened, passes.param(7), false)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), softened, output())
}

zexium_effect_api::fragment_effect! {
    id: "mask_shape",
    name: "MaskShape",
    category: "Utility",
    shader: "mask_shape",
    render: render,
    params: [
        ("shape", "形状", Enum, 0.0, 5.0, 1.0, 0.0, "Rectangle\0Ellipse\0Triangle\0Pentagon\0Hexagon\0Star"),
        ("width", "幅", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("height", "高さ", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("angle", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 0.0),
        ("invert", "反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
