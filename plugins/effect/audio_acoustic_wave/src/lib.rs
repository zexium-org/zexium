use zexium_effect_api::audio::{AudioProcessor, Block, sine};
use zexium_shared_abi::num;

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let kind = num::floor_u32(block.param(0));
        let amplitude = block.param(1) / 100.0;
        let wet = block.param(2) / 100.0;
        let hz = block.param(3).max(0.0);
        let (rate, start) = (f64::from(block.rate), block.position);
        block.map(|_, x, i| {
            let t = num::wide(start + i as u64) / rate;
            let phase = num::narrow((t * f64::from(hz)).fract());
            let wave = match kind {
                1 => {
                    if phase < 0.5 {
                        -1.0
                    } else {
                        1.0
                    }
                }
                2 => 4.0f32.mul_add(-((phase + 0.75).fract() - 0.5).abs(), 1.0),
                3 => phase.mul_add(2.0, -1.0),
                _ => sine(t, hz),
            };
            (wave * amplitude).mul_add(wet, x * (1.0 - wet))
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_acoustic_wave",
    name: "AudioAcousticWave",
    category: "Audio",
    processor: State,
    params: [
        ("wave_type", "波形", Enum, 0.0, 3.0, 1.0, 0.0, "Sine\0Square\0Triangle\0Sawtooth"),
        ("amplitude", "振幅", Float, 0.0, 10000.0, 0.1, 50.0),
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("frequency", "周波数", Float, 20.0, 20000.0, 0.1, 1000.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
