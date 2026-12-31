use zexium_effect_api::audio::{AudioProcessor, Block, sine};
use zexium_shared_abi::num;

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let hz = block.param(1);
        let swing = block.param(2) / 100.0 * block.param(3);
        let (rate, start) = (f64::from(block.rate), block.position);
        block.mix(wet, |_, x, i| {
            x * swing.mul_add(sine(num::wide(start + i as u64) / rate, hz), 1.0)
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_tremolo",
    name: "AudioTremolo",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("frequency", "周波数", Float, 0.0, 192_000.0, 0.1, 10.0),
        ("depth", "深さ", Float, 0.0, 100.0, 0.1, 50.0),
        ("index", "変調指数", Float, 0.0, 10.0, 0.01, 0.5),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
