use zexium_effect_api::audio::{AudioProcessor, Block, Delay, side, sine};
use zexium_shared_abi::num;

#[derive(Default)]
struct State {
    lines: [Delay; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let hz = block.param(1);
        let width = block.param(2) / 1000.0 * block.rate;
        let depth = block.param(3) / 100.0 * if block.param(5) > 0.5 { -1.0 } else { 1.0 };
        let feedback = block.param(4) / 100.0;
        let (rate, start) = (f64::from(block.rate), block.position);
        block.mix(wet, |channel, x, i| {
            let lfo = 0.5f32.mul_add(sine(num::wide(start + i as u64) / rate, hz), 0.5);
            let line = side(&mut self.lines, channel);
            let delayed = line.read(width.mul_add(lfo, 1.0));
            line.write(feedback.mul_add(delayed, x));
            depth.mul_add(delayed, x)
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_flanger",
    name: "AudioFlanger",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("lfo_frequency", "揺れの速さ", Float, 0.0, 100.0, 0.01, 1.0),
        ("width", "揺れ幅(ms)", Float, 0.0, 100_000.0, 0.1, 3.0),
        ("depth", "深さ", Float, 0.0, 100.0, 0.1, 50.0),
        ("feedback", "帰還", Float, 0.0, 100.0, 0.1, 0.0),
        ("inverted", "位相反転", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
