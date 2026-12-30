use crate::track::Track;
use crate::types::Keyframe;
use shipyard::Component;

#[derive(Clone, Debug, Default, Component)]
pub struct TimeRemap {
    pub keyframes: Vec<Keyframe>,
    pub freeze_frame: Option<i32>,
}

impl TimeRemap {
    #[must_use]
    pub fn resolve(&self, layer_frame: i32, fallback: i32) -> i32 {
        if let Some(frame) = self.freeze_frame {
            return frame;
        }
        if self.keyframes.is_empty() {
            return fallback;
        }
        f32_to_i32(self.keyframes.evaluate(layer_frame, i32_to_f32(fallback)))
    }

    pub fn move_key(&mut self, index: usize, frame: i32) -> Option<i32> {
        self.keyframes.move_key(index, frame).ok()
    }
}

fn i32_to_f32(value: i32) -> f32 {
    value.to_string().parse().unwrap_or_else(|_| {
        if value.is_negative() {
            f32::MIN
        } else {
            f32::MAX
        }
    })
}

fn f32_to_i32(value: f32) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.round().to_string().parse().unwrap_or_else(|_| {
        if value.is_sign_negative() {
            i32::MIN
        } else {
            i32::MAX
        }
    })
}
