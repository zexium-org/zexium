use zexium_effect_api::audio::{AudioProcessor, Block, Follower, Swept, side, smoothing};

#[derive(Default)]
struct State {
    follower: Follower,
    filters: [Swept; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let (min, max, q) = (block.param(1), block.param(2), block.param(3));
        let rate = block.rate;
        let attack = smoothing(block.param(4), rate);
        let release = smoothing(block.param(5), rate);
        block.mix(wet, |channel, x, _| {
            let level = self.follower.run(channel, x, attack, release).min(1.0);
            side(&mut self.filters, channel)
                .run(x, f32::mul_add(max - min, level, min), q, rate)
                .0
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_auto_wah",
    name: "AudioAutoWah",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("min_frequency", "最低周波数", Float, 0.0, 192_000.0, 0.1, 30.0),
        ("max_frequency", "最高周波数", Float, 0.0, 192_000.0, 0.1, 2000.0),
        ("q", "Q", Float, 0.0, 100_000.0, 0.01, 0.5),
        ("attack", "立ち上がり(秒)", Float, 0.01, 5.0, 0.01, 0.01),
        ("release", "戻り(秒)", Float, 0.01, 5.0, 0.01, 0.05),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
