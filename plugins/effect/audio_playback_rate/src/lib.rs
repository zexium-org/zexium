use zexium_effect_api::audio::{AudioProcessor, Block, PitchShift};

#[derive(Default)]
struct State {
    shift: PitchShift,
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let rate = block.param(0).abs() / 100.0;
        // 読み出しの速さで変わった音程を戻す。
        if block.param(1) > 0.5 && rate > 0.0 {
            self.shift.apply(block, rate.recip());
        }
    }

    fn rate(params: &[f32]) -> f32 {
        params.first().map_or(1.0, |rate| rate / 100.0)
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_playback_rate",
    name: "AudioPlaybackRate",
    category: "Audio",
    processor: State,
    params: [
        ("rate", "再生速度", Float, -10000.0, 10000.0, 0.1, 100.0),
        ("mode", "処理方式", Enum, 0.0, 1.0, 1.0, 0.0, "Resampling\0KeepPitch"),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
