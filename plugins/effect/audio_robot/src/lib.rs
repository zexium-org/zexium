use zexium_effect_api::audio::{AudioProcessor, Block, Spectral, side};

#[derive(Default)]
struct State {
    frames: [Spectral<1024, 140>; 2],
}

impl AudioProcessor for State {
    fn process(&mut self, block: &mut Block<'_>) {
        let wet = block.param(0) / 100.0;
        // 位相を揃えると、窓の間隔で決まる高さの声になる。
        block.mix(wet, |channel, x, _| {
            side(&mut self.frames, channel).run(x, |re, im| {
                for (re, im) in re.iter_mut().zip(im.iter_mut()) {
                    (*re, *im) = (re.hypot(*im), 0.0);
                }
            })
        });
    }
}

zexium_effect_api::audio_effect! {
    id: "audio_robot",
    name: "AudioRobot",
    category: "Audio",
    processor: State,
    params: [
        ("strength", "強さ", Float, 0.0, 100.0, 0.1, 100.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
