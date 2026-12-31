use zexium_effect_api::audio::{AudioProcessor, Block, from_db};
use zexium_shared_abi::num;

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let input = from_db(block.param(1));
        let output = from_db(block.param(2));
        let mode = num::floor_u32(block.param(3));
        block.mix(wet, |_, x, _| {
            let v = x * input;
            let shaped = match mode {
                1 => v.clamp(-0.5, 0.5),
                2 => v.signum() * (1.0 - (-v.abs()).exp()),
                3 => v.abs(),
                4 => v.max(0.0),
                _ => v.tanh(),
            };
            shaped * output
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_distortion",
    name: "AudioDistortion",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("input_gain", "入力ゲイン(dB)", Float, -60.0, 60.0, 0.1, 12.0),
        ("output_gain", "出力ゲイン(dB)", Float, -60.0, 60.0, 0.1, -12.0),
        ("mode", "歪み方", Enum, 0.0, 4.0, 1.0, 0.0, "SoftClipping\0HardClipping\0Exponential\0FullWaveRectify\0HalfWaveRectify"),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
