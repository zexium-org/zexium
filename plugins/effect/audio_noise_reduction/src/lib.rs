use zexium_effect_api::audio::{AudioProcessor, Block, Spectral, from_db, side};

#[derive(Default)]
struct State {
    frames: [Spectral<1024, 512>; 2],
    /// チャンネルごと・周波数ごとの雑音の大きさの推定。
    noise: [Vec<f32>; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let floor = from_db(block.param(0));
        let sensitivity = block.param(1) / 100.0;
        block.map(|channel, x, _| {
            let noise = side(&mut self.noise, channel);
            side(&mut self.frames, channel).run(x, |re, im| {
                noise.resize(re.len(), f32::MAX);
                for ((re, im), noise) in re.iter_mut().zip(im.iter_mut()).zip(noise.iter_mut()) {
                    let level = re.hypot(*im);
                    // 最小値を追い、ゆっくり持ち上げる（最小統計法）。
                    *noise = (*noise * 1.01).min(level.max(1e-9));
                    let gain = (1.0 - 2.0 * sensitivity * *noise / level.max(1e-9)).max(floor);
                    *re *= gain;
                    *im *= gain;
                }
            })
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_noise_reduction",
    name: "AudioNoiseReduction",
    category: "Audio",
    processor: State,
    params: [
        ("attenuation", "抑圧量(dB)", Float, -40.0, 0.0, 0.1, -15.0),
        ("sensitivity", "感度", Float, 100.0, 300.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
