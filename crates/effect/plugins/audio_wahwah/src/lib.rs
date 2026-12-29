use zexium_effect_api::audio::{AudioProcessor, Block, Swept};

#[derive(Default)]
struct State {
    filters: [Swept; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        let lfo = f64::from(block.param(1));
        let (min, max, q) = (block.param(2), block.param(3), block.param(4));
        let (rate, start) = (block.rate, block.position);
        block.mix(wet, |channel, x, i| {
            let phase = ((start + i as u64) as f64 / f64::from(rate) * lfo).fract() as f32;
            let hz = min + (max - min) * (1.0 - (2.0 * phase - 1.0).abs());
            self.filters[channel].run(x, hz, q, rate).0
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_wahwah",
    name: "AudioWahWah",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("lfo_frequency", "揺れの速さ", Float, 0.0, 192000.0, 0.01, 1.0),
        ("min_frequency", "最低周波数", Float, 0.0, 192000.0, 0.1, 300.0),
        ("max_frequency", "最高周波数", Float, 0.0, 192000.0, 0.1, 1500.0),
        ("q", "Q", Float, 0.0, 100000.0, 0.01, 0.5),
    ],
}

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
