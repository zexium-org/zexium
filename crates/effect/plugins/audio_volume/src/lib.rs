use zexium_effect_api::audio::{AudioProcessor, Block};

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let gain = block.param(0) / 100.0;
        block.map(|_, x, _| x * gain);
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_volume",
    name: "AudioVolume",
    category: "Audio",
    processor: State,
    params: [
        ("volume", "音量", Float, 0.0, 10000.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
