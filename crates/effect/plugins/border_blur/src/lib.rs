use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let blurred = buffer("blurred/0");
    passes.blur(object(), blurred, passes.param(0), false)?;
    passes.draw([0.0; 4], object(), blurred, output())
}

zexium_effect_api::fragment_effect! {
    id: "border_blur",
    name: "BorderBlur",
    category: "Blur",
    shader: "border_blur",
    render: render,
    params: [
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 10.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
