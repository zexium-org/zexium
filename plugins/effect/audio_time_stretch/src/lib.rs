use zexium_effect_api::audio::{AudioProcessor, Block, PitchShift};

#[derive(Default)]
struct State {
    shift: PitchShift,
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let rate = (block.param(0) / 100.0).max(0.1);
        self.shift.apply(block, rate.recip());
    }

    fn rate(params: &[f32]) -> f32 {
        params.first().map_or(1.0, |rate| rate / 100.0)
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_time_stretch",
    name: "AudioTimeStretch",
    category: "Audio",
    processor: State,
    params: [
        ("rate", "再生速度", Float, 10.0, 10000.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
