use zexium_effect_api::audio::{AudioProcessor, Block, Delay};

#[derive(Default)]
struct State {
    lines: [Delay; 2],
    /// 読み出し位置の位相。0..1。
    phase: [f32; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        /// 重ねて読む区間の長さ（秒）。
        const WINDOW: f32 = 0.05;
        let ratio = match block.param(0) as u32 {
            1 => block.param(2).exp2(),
            2 => (block.param(3) / 12.0).exp2(),
            _ => block.param(1) / 100.0,
        };
        let window = WINDOW * block.rate;
        let step = (1.0 - ratio) / window;
        if step == 0.0 {
            return;
        }
        block.map(|channel, x, _| {
            let line = &mut self.lines[channel];
            line.write(x);
            let phase = &mut self.phase[channel];
            *phase = (*phase + step).rem_euclid(1.0);
            [0.0, 0.5]
                .iter()
                .map(|offset| {
                    let at = (*phase + offset).fract();
                    line.read(1.0 + at * window) * (std::f32::consts::PI * at).sin().powi(2)
                })
                .sum()
        });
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

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
