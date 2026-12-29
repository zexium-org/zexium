use zexium_effect_api::passes::{PassError, Passes, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    passes.blur(object(), output(), passes.param(0), passes.param(1) > 0.5)
}

zexium_effect_api::fragment_effect! {
    id: "gaussian_blur",
    name: "GaussianBlur",
    category: "Blur",
    shader: "gaussian_blur",
    render: render,
    params: [
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 10.0),
        ("hard_border", "端を固定", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
