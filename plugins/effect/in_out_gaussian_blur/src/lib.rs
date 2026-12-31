use zexium_effect_api::passes::{PassError, Passes, ease, in_out_rate, object, output};
use zexium_shared_abi::num;

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let rate = in_out_rate(
        passes.frame(),
        passes.param(1) > 0.5,
        passes.param(2) > 0.5,
        passes.param(3),
    );
    let amount = ease(
        num::floor_u32(passes.param(4)),
        num::floor_u32(passes.param(5)),
        rate,
    );
    passes.blur(object(), output(), passes.param(0) * (1.0 - amount), false)
}

zexium_effect_api::fragment_effect! {
    id: "in_out_gaussian_blur",
    name: "InOutGaussianBlur",
    category: "Transition",
    shader: "in_out_gaussian_blur",
    render: render,
    params: [
        ("value", "ぼかし", Float, 0.0, 250.0, 0.1, 3.0),
        ("is_in", "登場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_out", "退場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("seconds", "効果時間（秒）", Float, 0.0, 10.0, 0.01, 0.3),
        ("easing_type", "イージング", Enum, 0.0, 11.0, 1.0, 6.0, "Linear\0Sine\0Quad\0Cubic\0Quart\0Quint\0Expo\0Circ\0Back\0Elastic\0Bounce\0Jump"),
        ("easing_mode", "イージング方向", Enum, 0.0, 3.0, 1.0, 1.0, "In\0Out\0InOut\0OutIn"),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
