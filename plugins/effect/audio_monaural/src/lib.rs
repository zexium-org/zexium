use zexium_effect_api::audio::{AudioProcessor, Block};

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let ratio = block.param(0) / 100.0;
        for (l, r) in block.left.iter_mut().zip(block.right.iter_mut()) {
            let mono = f32::mul_add(*r, 1.0 + ratio, *l * (1.0 - ratio)) / 2.0;
            (*l, *r) = (mono, mono);
        }
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_monaural",
    name: "AudioMonaural",
    category: "Audio",
    processor: State,
    params: [
        ("lr_ratio", "左右の比率", Float, -100.0, 100.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
