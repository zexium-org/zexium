use zexium_effect_api::audio::{AudioProcessor, Biquad, Block, Coefficients, Shape, side};

#[derive(Default)]
struct State {
    filters: [Biquad; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let shape = Shape::HighPass;
        let c = Coefficients::new(shape, block.param(0), block.param(1), block.rate);
        block.map(|channel, x, _| side(&mut self.filters, channel).run(&c, x));
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_high_pass",
    name: "AudioHighPassFilter",
    category: "AudioFilter",
    processor: State,
    params: [
        ("frequency", "周波数", Float, 0.0, 192_000.0, 0.1, 1000.0),
        ("q", "Q", Float, 0.0, 100_000.0, 0.01, 1.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
