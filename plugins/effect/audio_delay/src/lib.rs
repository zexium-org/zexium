use zexium_effect_api::audio::{AudioProcessor, Block, Delay, side};

#[derive(Default)]
struct State {
    lines: [Delay; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let delay = block.param(1) / 1000.0 * block.rate;
        let feedback = block.param(2) / 100.0;
        block.mix(wet, |channel, x, _| {
            let line = side(&mut self.lines, channel);
            let y = feedback.mul_add(line.read(delay), x);
            line.write(x);
            y
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_delay",
    name: "AudioDelay",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("delay", "遅延(ms)", Float, 0.0, 100_000.0, 0.1, 20.0),
        ("feedback", "減衰率", Float, 0.0, 100.0, 0.1, 50.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
