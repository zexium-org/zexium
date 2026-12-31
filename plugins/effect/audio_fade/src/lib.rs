use zexium_effect_api::audio::{AudioProcessor, Block};
use zexium_shared_abi::num;

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let (fade_in, fade_out) = (block.param(0) > 0.5, block.param(1) > 0.5);
        let time = f64::from(block.param(2)).max(1e-4) * f64::from(block.rate);
        let floor = block.param(3) / 100.0;
        let easing = num::floor_u32(block.param(4));
        let (start, length) = (block.position, block.length);
        block.map(|_, x, i| {
            let at = start + i as u64;
            let rise = if fade_in { num::wide(at) / time } else { 1.0 };
            let fall = if fade_out {
                num::wide(length.saturating_sub(at)) / time
            } else {
                1.0
            };
            let t = num::narrow(rise.min(fall).clamp(0.0, 1.0));
            // 両端を緩める補間。
            let eased = match easing {
                1 => 0.5f32.mul_add(-(t * std::f32::consts::PI).cos(), 0.5),
                2 | 3 => {
                    let power = easing.cast_signed();
                    let half = if t < 0.5 { t } else { 1.0 - t };
                    let y = 0.5 * (2.0 * half).powi(power);
                    if t < 0.5 { y } else { 1.0 - y }
                }
                _ => t,
            };
            x * (1.0 - floor).mul_add(eased, floor)
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_fade",
    name: "AudioFade",
    category: "Audio",
    processor: State,
    params: [
        ("fade_in", "フェードイン", Bool, 0.0, 1.0, 1.0, 1.0),
        ("fade_out", "フェードアウト", Bool, 0.0, 1.0, 1.0, 1.0),
        ("time", "効果時間", Float, 0.0, 100.0, 0.01, 0.5),
        ("volume", "無音時の音量", Float, 0.0, 100.0, 0.1, 0.0),
        ("easing", "補間", Enum, 0.0, 3.0, 1.0, 0.0, "Linear\0Sine\0Quad\0Cubic"),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
