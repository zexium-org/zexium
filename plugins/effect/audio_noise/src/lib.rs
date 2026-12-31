use zexium_effect_api::audio::{AudioProcessor, Block, side};
use zexium_shared_abi::num;

/// 白色雑音から色付きの雑音を作る状態。
#[derive(Default, Clone, Copy)]
struct Color {
    pink: [f32; 3],
    brown: f32,
    last: f32,
}

impl Color {
    fn shape(&mut self, kind: u32, white: f32) -> f32 {
        // Paul Kellet の 1/f 近似。
        for (state, (pole, gain)) in
            self.pink
                .iter_mut()
                .zip([(0.99765, 0.099_046), (0.963, 0.296_516), (0.57, 1.052_691)])
        {
            *state = white.mul_add(gain, *state * pole);
        }
        let pink = white.mul_add(0.1848, self.pink.iter().sum::<f32>()) * 0.2;
        match kind {
            1 => pink,
            2 => {
                self.brown = white.mul_add(0.02, self.brown) / 1.02;
                self.brown * 3.5
            }
            3 | 4 => {
                let source = if kind == 3 { pink } else { white };
                let out = source - self.last;
                self.last = source;
                out * if kind == 3 { 1.0 } else { 0.5 }
            }
            _ => white,
        }
    }
}

#[derive(Default)]
struct State {
    seed: u64,
    colors: [Color; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        if self.seed == 0 {
            self.seed = 0x9E37_79B9_7F4A_7C15 ^ block.position.wrapping_add(1);
        }
        let kind = num::floor_u32(block.param(0));
        let amplitude = block.param(1) / 100.0;
        let wet = block.param(2) / 100.0;
        let stereo = block.param(3) > 0.5;
        let mut shared = 0.0;
        block.map(|channel, x, _| {
            if channel == 0 || stereo {
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 7;
                self.seed ^= self.seed << 17;
                let white = num::narrow(num::wide(self.seed >> 40)) / 8_388_608.0 - 1.0;
                shared = side(&mut self.colors, channel).shape(kind, white);
            }
            (shared * amplitude).mul_add(wet, x * (1.0 - wet))
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_noise",
    name: "AudioNoise",
    category: "Audio",
    processor: State,
    params: [
        ("noise_type", "ノイズの種類", Enum, 0.0, 4.0, 1.0, 0.0, "White\0Pink\0Brown\0Blue\0Violet"),
        ("amplitude", "振幅", Float, 0.0, 10000.0, 0.1, 50.0),
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
        ("stereo", "ステレオ", Bool, 0.0, 1.0, 1.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
