use zexium_effect_api::audio::{AudioProcessor, Block, Dynamics, Follower};

#[derive(Default)]
struct State {
    follower: Follower,
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        Dynamics::Compressor.process(&mut self.follower, block);
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_compressor",
    name: "AudioCompressor",
    category: "Audio",
    processor: State,
    params: [
        ("ratio", "比率", Float, 0.0, 32.0, 0.1, 2.0),
        ("threshold", "しきい値(dB)", Float, -60.0, 0.0, 0.1, -12.0),
        ("makeup", "増幅(dB)", Float, -80.0, 80.0, 0.1, 0.0),
        ("attack", "立ち上がり(秒)", Float, 0.01, 5.0, 0.01, 0.03),
        ("release", "戻り(秒)", Float, 0.01, 30.0, 0.01, 0.12),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
