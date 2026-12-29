use zexium_effect_api::audio::{AudioProcessor, Block};

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let step = 2.0 / 2f32.powf(block.param(1));
        block.mix(wet, |_, x, _| (x / step).round() * step);
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_bit_crusher",
    name: "AudioBitCrusher",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("bit_depth", "ビット数", Float, 1.0, 16.0, 1.0, 4.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
