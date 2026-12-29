use zexium_effect_api::audio::{AudioProcessor, Block};

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let pan = block.param(0) / 100.0;
        block.map(|channel, x, _| {
            let side = if channel == 0 { -pan } else { pan };
            x * (1.0 + side).min(1.0)
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_pan",
    name: "AudioPan",
    category: "Audio",
    processor: State,
    params: [
        ("pan", "パン", Float, -100.0, 100.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
