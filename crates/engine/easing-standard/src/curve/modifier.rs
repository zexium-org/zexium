//! 曲線へ重ねる加工とノイズ。

use super::default_true;
use serde::{Deserialize, Serialize};
use zexium_shared_abi::num;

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
    #[must_use]
    pub const fn kind_label(&self) -> &'static str {
        match self {
            Self::Discretization { .. } => "Discretization",
            Self::Noise { .. } => "Noise",
            Self::SineWave { .. } => "SineWave",
            Self::SquareWave { .. } => "SquareWave",
        }
    }

    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        match self {
            Self::Discretization { enabled, .. }
            | Self::Noise { enabled, .. }
            | Self::SineWave { enabled, .. }
            | Self::SquareWave { enabled, .. } => *enabled,
        }
    }

    pub const fn set_enabled(&mut self, value: bool) {
        match self {
            Self::Discretization { enabled, .. }
            | Self::Noise { enabled, .. }
            | Self::SineWave { enabled, .. }
            | Self::SquareWave { enabled, .. } => *enabled = value,
        }
    }

    pub fn set_name(&mut self, value: Option<String>) {
        match self {
            Self::Discretization { name, .. }
            | Self::Noise { name, .. }
            | Self::SineWave { name, .. }
            | Self::SquareWave { name, .. } => *name = value,
        }
    }

    fn wrap(&self, base: &dyn Fn(f32) -> f32, t: f32) -> f32 {
        match self {
            Self::Discretization {
                sampling_resolution,
                quantization_resolution,
                ..
            } => {
                let s = num::real_u32((*sampling_resolution).max(1));
                let q = num::real_u32((*quantization_resolution).max(1));
                let sampled_t = (t * s).round() / s;
                let raw = base(sampled_t);
                (raw * q).round() / q
            }
            Self::Noise {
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
                    t.mul_add(*frequency, *phase),
                    (*octaves).max(1).cast_unsigned(),
                    *decay_sharpness,
                );
                n.mul_add(*amplitude, raw)
            }
            Self::SineWave {
                amplitude,
                frequency,
                phase,
                ..
            } => {
                let raw = base(t);
                (std::f32::consts::TAU * f32::mul_add(*frequency, t, *phase))
                    .sin()
                    .mul_add(*amplitude, raw)
            }
            Self::SquareWave {
                amplitude,
                frequency,
                phase,
                duty,
                ..
            } => {
                let raw = base(t);
                let cycle = f32::mul_add(*frequency, t, *phase).fract();
                let cycle = if cycle < 0.0 { cycle + 1.0 } else { cycle };
                let sq = if cycle < duty.clamp(0.0, 1.0) {
                    1.0
                } else {
                    -1.0
                };
                f32::mul_add(sq, *amplitude, raw)
            }
        }
    }
}

pub fn apply_modifiers<'a>(
    base: impl Fn(f32) -> f32 + 'a,
    mods: &'a [Modifier],
) -> Box<dyn Fn(f32) -> f32 + 'a> {
    mods.iter()
        .fold(Box::new(base) as Box<dyn Fn(f32) -> f32 + 'a>, |acc, m| {
            if !m.is_enabled() {
                return acc;
            }
            Box::new(move |t: f32| m.wrap(&acc, t))
        })
}

const fn splitmix32(seed: u32) -> u32 {
    let mut z = seed.wrapping_add(0x9E37_79B9);
    z = (z ^ (z >> 16)).wrapping_mul(0x85EB_CA6B);
    z = (z ^ (z >> 13)).wrapping_mul(0xC2B2_AE35);
    z ^ (z >> 16)
}

fn value_noise1(seed: i32, x: f32) -> f32 {
    let x0 = x.floor();
    let frac = x - x0;
    let hash = |i: i32| -> f32 {
        let combined =
            u32::try_from(seed).unwrap_or(0) ^ i.cast_unsigned().wrapping_mul(0x27D4_EB2F);
        num::narrow(f64::from(splitmix32(combined)) / (f64::from(u32::MAX) + 1.0))
            .mul_add(2.0, -1.0)
    };
    let a = hash(num::trunc_i32(f64::from(x0)));
    let b = hash(num::trunc_i32(f64::from(x0)) + 1);
    let u = frac * frac * 2.0f32.mul_add(-frac, 3.0);
    f32::mul_add(b - a, u, a)
}

pub fn fbm_noise1(seed: i32, x: f32, octaves: u32, decay_sharpness: f32) -> f32 {
    let mut total = 0.0f32;
    let mut freq = 1.0f32;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for i in 0..octaves {
        total = value_noise1(seed.wrapping_add(i.cast_signed()), x * freq).mul_add(amp, total);
        norm += amp;
        freq *= 2.0;
        amp *= (0.5f32).powf(decay_sharpness.max(0.01));
    }
    if norm > 0.0 { total / norm } else { 0.0 }
}
