//! 曲線へ重ねる加工とノイズ。

use super::default_true;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Modifier {
    Discretization {
        #[serde(default)]
        name: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
        sampling_resolution: u32,
        quantization_resolution: u32,
    },
    Noise {
        #[serde(default)]
        name: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
        seed: i32,
        amplitude: f32,
        frequency: f32,
        phase: f32,
        octaves: i32,
        decay_sharpness: f32,
    },
    SineWave {
        #[serde(default)]
        name: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
        amplitude: f32,
        frequency: f32,
        phase: f32,
    },
    SquareWave {
        #[serde(default)]
        name: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
        amplitude: f32,
        frequency: f32,
        phase: f32,
        duty: f32,
    },
}

impl Modifier {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Modifier::Discretization { .. } => "Discretization",
            Modifier::Noise { .. } => "Noise",
            Modifier::SineWave { .. } => "SineWave",
            Modifier::SquareWave { .. } => "SquareWave",
        }
    }

    pub fn display_name(&self) -> &str {
        let named = match self {
            Modifier::Discretization { name, .. }
            | Modifier::Noise { name, .. }
            | Modifier::SineWave { name, .. }
            | Modifier::SquareWave { name, .. } => name.as_deref(),
        };
        named.filter(|n| !n.is_empty()).unwrap_or(self.kind_label())
    }

    pub fn is_enabled(&self) -> bool {
        match self {
            Modifier::Discretization { enabled, .. }
            | Modifier::Noise { enabled, .. }
            | Modifier::SineWave { enabled, .. }
            | Modifier::SquareWave { enabled, .. } => *enabled,
        }
    }

    pub fn set_enabled(&mut self, value: bool) {
        match self {
            Modifier::Discretization { enabled, .. }
            | Modifier::Noise { enabled, .. }
            | Modifier::SineWave { enabled, .. }
            | Modifier::SquareWave { enabled, .. } => *enabled = value,
        }
    }

    pub fn set_name(&mut self, value: Option<String>) {
        match self {
            Modifier::Discretization { name, .. }
            | Modifier::Noise { name, .. }
            | Modifier::SineWave { name, .. }
            | Modifier::SquareWave { name, .. } => *name = value,
        }
    }

    fn wrap(&self, base: &dyn Fn(f32) -> f32, t: f32) -> f32 {
        match self {
            Modifier::Discretization {
                sampling_resolution,
                quantization_resolution,
                ..
            } => {
                let s = (*sampling_resolution).max(1) as f32;
                let q = (*quantization_resolution).max(1) as f32;
                let sampled_t = (t * s).round() / s;
                let raw = base(sampled_t);
                (raw * q).round() / q
            }
            Modifier::Noise {
                seed,
                amplitude,
                frequency,
                phase,
                octaves,
                decay_sharpness,
                ..
            } => {
                let raw = base(t);
                let n = fbm_noise1(
                    *seed,
                    t * *frequency + *phase,
                    (*octaves).max(1) as u32,
                    *decay_sharpness,
                );
                raw + n * *amplitude
            }
            Modifier::SineWave {
                amplitude,
                frequency,
                phase,
                ..
            } => {
                let raw = base(t);
                raw + (std::f32::consts::TAU * (*frequency * t + *phase)).sin() * *amplitude
            }
            Modifier::SquareWave {
                amplitude,
                frequency,
                phase,
                duty,
                ..
            } => {
                let raw = base(t);
                let cycle = (*frequency * t + *phase).fract();
                let cycle = if cycle < 0.0 { cycle + 1.0 } else { cycle };
                let sq = if cycle < duty.clamp(0.0, 1.0) {
                    1.0
                } else {
                    -1.0
                };
                raw + sq * *amplitude
            }
        }
    }
}

pub fn apply_modifiers(
    base: impl Fn(f32) -> f32 + 'static,
    mods: &[Modifier],
) -> Box<dyn Fn(f32) -> f32> {
    mods.iter()
        .cloned()
        .fold(Box::new(base) as Box<dyn Fn(f32) -> f32>, |acc, m| {
            if !m.is_enabled() {
                return acc;
            }
            Box::new(move |t: f32| m.wrap(&acc, t))
        })
}

fn splitmix32(seed: u32) -> u32 {
    let mut z = seed.wrapping_add(0x9E3779B9);
    z = (z ^ (z >> 16)).wrapping_mul(0x85EBCA6B);
    z = (z ^ (z >> 13)).wrapping_mul(0xC2B2AE35);
    z ^ (z >> 16)
}

fn value_noise1(seed: i32, x: f32) -> f32 {
    let x0 = x.floor();
    let frac = x - x0;
    let hash = |i: i32| -> f32 {
        let combined = (seed as u32) ^ (i as u32).wrapping_mul(0x27D4_EB2F);
        (splitmix32(combined) as f64 / (u32::MAX as f64 + 1.0)) as f32 * 2.0 - 1.0
    };
    let a = hash(x0 as i32);
    let b = hash(x0 as i32 + 1);
    let u = frac * frac * (3.0 - 2.0 * frac);
    a + (b - a) * u
}

pub(crate) fn fbm_noise1(seed: i32, x: f32, octaves: u32, decay_sharpness: f32) -> f32 {
    let mut total = 0.0f32;
    let mut freq = 1.0f32;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for i in 0..octaves {
        total += value_noise1(seed.wrapping_add(i as i32), x * freq) * amp;
        norm += amp;
        freq *= 2.0;
        amp *= (0.5f32).powf(decay_sharpness.max(0.01));
    }
    if norm > 0.0 { total / norm } else { 0.0 }
}
