use zexium_effect_api::audio::{AudioProcessor, Block, Delay, sine};

#[derive(Default)]
struct State {
    lines: [Delay; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let hz = block.param(1);
        let width = block.param(2) / 1000.0 * block.rate;
        let (rate, start) = (f64::from(block.rate), block.position);
        block.mix(wet, |channel, x, i| {
            let lfo = 0.5 + 0.5 * sine((start + i as u64) as f64 / rate, hz);
            let line = &mut self.lines[channel];
            line.write(x);
            line.read(1.0 + width * lfo)
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_vibrato",
    name: "AudioVibrato",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("lfo_frequency", "揺れの速さ", Float, 0.0, 100.0, 0.01, 1.0),
        ("width", "揺れ幅(ms)", Float, 0.0, 100000.0, 0.1, 10.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
