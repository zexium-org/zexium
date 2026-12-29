use zexium_effect_api::audio::{AudioProcessor, Block};

#[derive(Default)]
struct State;

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let (fade_in, fade_out) = (block.param(0) > 0.5, block.param(1) > 0.5);
        let time = f64::from(block.param(2)).max(1e-4) * f64::from(block.rate);
        let floor = block.param(3) / 100.0;
        let easing = block.param(4) as u32;
        let (start, length) = (block.position, block.length);
        block.map(|_, x, i| {
            let at = start + i as u64;
            let rise = if fade_in { at as f64 / time } else { 1.0 };
            let fall = if fade_out {
                length.saturating_sub(at) as f64 / time
            } else {
                1.0
            };
            let t = rise.min(fall).clamp(0.0, 1.0) as f32;
            // 両端を緩める補間。
            let eased = match easing {
                1 => 0.5 - 0.5 * (t * std::f32::consts::PI).cos(),
                2 | 3 => {
                    let power = easing as i32;
                    let half = if t < 0.5 { t } else { 1.0 - t };
                    let y = 0.5 * (2.0 * half).powi(power);
                    if t < 0.5 { y } else { 1.0 - y }
                }
                _ => t,
            };
            x * (floor + (1.0 - floor) * eased)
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

rust_i18n::i18n!("../../../../i18n");
extern crate rust_i18n;
