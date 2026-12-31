use zexium_effect_api::audio::{AudioProcessor, Block, PitchShift};
use zexium_shared_abi::num;

#[derive(Default)]
struct State {
    shift: PitchShift,
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let ratio = match num::floor_u32(block.param(0)) {
            1 => block.param(2).exp2(),
            2 => (block.param(3) / 12.0).exp2(),
            _ => block.param(1) / 100.0,
        };
        self.shift.apply(block, ratio);
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_pitch",
    name: "AudioPitch",
    category: "Audio",
    processor: State,
    params: [
        ("pitch_type", "指定方法", Enum, 0.0, 2.0, 1.0, 0.0, "Percent\0Octaves\0Semitones"),
        ("percent", "音程(%)", Float, 25.0, 400.0, 0.1, 100.0),
        ("octaves", "オクターブ", Float, -2.0, 2.0, 0.01, 0.0),
        ("semitones", "半音", Float, -24.0, 24.0, 0.01, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
