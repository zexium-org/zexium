use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let [.., width, height] = passes.frame();
    let sigma = passes.param(0).min(width.min(height)) * 2.0 / 3.0;
    let blurred = buffer("blurred/0");
    passes.blur(object(), blurred, sigma, false)?;
    passes.draw([0.0; 4], blurred, object(), output())
}

zexium_effect_api::fragment_effect! {
    id: "round_corner",
    name: "RoundCorner",
    category: "Distortion",
    shader: "round_corner",
    render: render,
    params: [
        ("radius", "半径", Float, 0.0, 250.0, 0.1, 10.0),
        ("softness", "ぼかし", Float, 0.0, 100.0, 0.1, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
