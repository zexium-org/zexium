use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let blurred = buffer("blurred/0");
    passes.blur(
        object(),
        blurred,
        passes.param(1) / 3.0,
        passes.param(2) > 0.5,
    )?;
    passes.draw([0.0; 4], object(), blurred, output())
}

zexium_effect_api::fragment_effect! {
    id: "diffusion_light",
    name: "DiffusionLight",
    category: "Light",
    shader: "diffusion_light",
    render: render,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 50.0),
        ("diffusion", "拡散", Float, 0.0, 500.0, 0.1, 12.0),
        ("hard", "境界を固定", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
