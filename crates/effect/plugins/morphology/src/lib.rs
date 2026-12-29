use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let horizontal = buffer("horizontal/0");
    passes.draw([0.0; 4], object(), object(), horizontal)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], horizontal, object(), output())
}

zexium_effect_api::fragment_effect! {
    id: "morphology",
    name: "Morphology",
    category: "Distortion",
    shader: "morphology",
    render: render,
    params: [
        ("mode", "種類", Enum, 0.0, 1.0, 1.0, 0.0, "Dilate\0Erode"),
        ("width", "幅", Float, 1.0, 100.0, 1.0, 1.0),
        ("height", "高さ", Float, 1.0, 100.0, 1.0, 1.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
