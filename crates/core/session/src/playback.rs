use std::time::Instant;
use zexium_foundation::num;

use zexium_audio::AudioMixer;

use crate::project::Project;

const SPEED_RANGE: (i32, i32) = (10, 400);

/// 経過時間から再生位置を求める起点。
struct Anchor {
    time: Instant,
    frame: i32,
    /// 直前に進めた再生位置。外部のシークを検出する。
    shown: i32,
}

/// 再生の時間進行と音声出力。
pub struct Playback {
    speed_percent: i32,
    anchor: Option<Anchor>,
    /// 初回の再生で開く。開けなければ無音で続行する。
    mixer: Option<AudioMixer>,
}

impl Playback {
    pub(crate) const fn new() -> Self {
        Self {
            speed_percent: 100,
            anchor: None,
            mixer: None,
        }
    }

    pub(crate) const fn speed_percent(&self) -> i32 {
        self.speed_percent
    }

    pub(crate) fn set_speed(&mut self, percent: i32) {
        let (min, max) = SPEED_RANGE;
        self.speed_percent = percent.clamp(min, max);
        self.anchor = None;
    }

    pub(crate) fn stop(&mut self) {
        self.anchor = None;
        if let Some(mixer) = &mut self.mixer {
            mixer.reset();
        }
    }

    /// `now`の再生位置へ進める。末尾へ達したら`false`。
    pub(crate) fn advance(&mut self, project: &mut Project, now: Instant) -> bool {
        let current = project.world.current_frame();
        let mixer = self.mixer.get_or_insert_with(|| {
            let rate = project.world.get_project().audio_sample_rate;
            AudioMixer::new(rate).unwrap_or_else(|e| {
                eprintln!("[Zexium] 音声出力を開けません: {e}");
                AudioMixer::silent()
            })
        });
        let anchor = match &mut self.anchor {
            Some(anchor) if anchor.shown == current => anchor,
            slot => {
                mixer.reset();
                slot.insert(Anchor {
                    time: now,
                    frame: current,
                    shown: current,
                })
            }
        };
        let world = &project.world;
        let fps = world
            .get_scene(world.active_scene())
            .map_or(30, |scene| scene.fps);
        let speed = f64::from(self.speed_percent) / 100.0;
        let elapsed = now.duration_since(anchor.time).as_secs_f64();
        let frame = anchor
            .frame
            .saturating_add(num::trunc_i32(elapsed * f64::from(fps) * speed));
        let running = frame < world.total_frames();
        if frame != current {
            project.seek(frame);
            anchor.shown = project.world.current_frame();
        }
        mixer.process_frame(&project.world, anchor.shown, speed);
        running
    }
}
