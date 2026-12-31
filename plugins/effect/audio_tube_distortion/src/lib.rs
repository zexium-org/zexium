use zexium_effect_api::audio::{AudioProcessor, Block, from_db, side};

#[derive(Default)]
struct State {
    /// チャンネルごとの (直前の入力, 高域通過の出力, 低域通過の出力)。
    filters: [(f32, f32, f32); 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        const HIGH_POLE: f32 = 0.995;
        const LOW_POLE: f32 = 0.5;
        let wet = block.param(0) / 100.0;
        let input = from_db(block.param(1));
        let output = from_db(block.param(2));
        let bias = block.param(3);
        let dist = block.param(4).max(0.01);
        // 非対称の真空管特性（DAFX, Zölzer）。
        let curve = |v: f32| {
            let d = v - bias;
            let main = if d.abs() < 1e-4 {
                1.0 / dist
            } else {
                d / (1.0 - (-dist * d).exp())
            };
            if bias.abs() < 1e-4 {
                main
            } else {
                main + bias / (1.0 - (dist * bias).exp())
            }
        };
        block.mix(wet, |channel, x, _| {
            let (last, high, low) = side(&mut self.filters, channel);
            let shaped = curve(x * input);
            *high = HIGH_POLE.mul_add(*high, shaped - *last);
            *last = shaped;
            *low = LOW_POLE.mul_add(*low, (1.0 - LOW_POLE) * *high);
            *low * output
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_tube_distortion",
    name: "AudioTubeDistortion",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("input_gain", "入力ゲイン(dB)", Float, -60.0, 60.0, 0.1, 12.0),
        ("output_gain", "出力ゲイン(dB)", Float, -60.0, 60.0, 0.1, -12.0),
        ("q", "動作点", Float, -1.0, 1.0, 0.01, 0.5),
        ("dist", "歪み量", Float, 0.0, 60.0, 0.1, 5.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
