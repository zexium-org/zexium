//! 区間の形と加工が持つ、数値の設定項目。

use super::{Modifier, Shape};
use zexium_shared_abi::num;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    pub key: &'static str,
    pub value: f32,
    pub range: [f32; 2],
    pub decimals: usize,
}

const fn param(key: &'static str, value: f32, range: [f32; 2], decimals: usize) -> Param {
    Param {
        key,
        value,
        range,
        decimals,
    }
}

impl Shape {
    /// 選べる形。`Standard` の名前は呼び出し元が選び直す。
    #[must_use]
    pub fn choices() -> [Self; 6] {
        [
            Self::Bezier,
            Self::Linear,
            Self::Hold,
            Self::Bounce {
                cor: 0.6,
                period: 0.4,
                reversed: false,
            },
            Self::Elastic {
                amplitude: 1.0,
                frequency: 2.5,
                decay: 6.0,
                reversed: false,
            },
            Self::Standard {
                name: "easeInOutSine".to_owned(),
            },
        ]
    }

    #[must_use]
    pub fn params(&self) -> Vec<Param> {
        match self {
            Self::Bounce { cor, period, .. } => vec![
                param("cor", *cor, [0.001, 0.999], 3),
                param("period", *period, [0.001, 2.0], 3),
            ],
            Self::Elastic {
                amplitude,
                frequency,
                decay,
                ..
            } => vec![
                param("amplitude", *amplitude, [0.0, 1.0], 3),
                param("frequency", *frequency, [0.5, 20.0], 2),
                param("decay", *decay, [0.0, 20.0], 2),
            ],
            Self::Bezier | Self::Linear | Self::Hold | Self::Standard { .. } => Vec::new(),
        }
    }

    pub fn set_param(&mut self, key: &str, value: f32) {
        match self {
            Self::Bounce { cor, period, .. } => match key {
                "cor" => *cor = value,
                "period" => *period = value,
                _ => {}
            },
            Self::Elastic {
                amplitude,
                frequency,
                decay,
                ..
            } => match key {
                "amplitude" => *amplitude = value,
                "frequency" => *frequency = value,
                "decay" => *decay = value,
                _ => {}
            },
            Self::Bezier | Self::Linear | Self::Hold | Self::Standard { .. } => {}
        }
    }
}

impl Modifier {
    /// 追加できる加工。
    #[must_use]
    pub const fn choices() -> [Self; 4] {
        [
            Self::Discretization {
                name: None,
                enabled: true,
                sampling_resolution: 8,
                quantization_resolution: 8,
            },
            Self::Noise {
                name: None,
                enabled: true,
                seed: 0,
                amplitude: 0.1,
                frequency: 8.0,
                phase: 0.0,
                octaves: 2,
                decay_sharpness: 1.0,
            },
            Self::SineWave {
                name: None,
                enabled: true,
                amplitude: 0.1,
                frequency: 4.0,
                phase: 0.0,
            },
            Self::SquareWave {
                name: None,
                enabled: true,
                amplitude: 0.1,
                frequency: 4.0,
                phase: 0.0,
                duty: 0.5,
            },
        ]
    }

    #[must_use]
    pub fn params(&self) -> Vec<Param> {
        let whole = |key, value: u32| param(key, num::real_u32(value), [1.0, 1000.0], 0);
        let wave = |amplitude: f32, frequency: f32, phase: f32| {
            vec![
                param("amplitude", amplitude, [-2.0, 2.0], 3),
                param("frequency", frequency, [0.0, 100.0], 2),
                param("phase", phase, [-100.0, 100.0], 3),
            ]
        };
        match self {
            Self::Discretization {
                sampling_resolution,
                quantization_resolution,
                ..
            } => vec![
                whole("sampling", *sampling_resolution),
                whole("quantization", *quantization_resolution),
            ],
            Self::Noise {
                seed,
                amplitude,
                frequency,
                phase,
                octaves,
                decay_sharpness,
                ..
            } => {
                let mut params = wave(*amplitude, *frequency, *phase);
                params.extend([
                    param("octaves", num::real_signed(*octaves), [1.0, 8.0], 0),
                    param("sharpness", *decay_sharpness, [0.01, 8.0], 2),
                    param("seed", num::real_signed(*seed), [0.0, 9999.0], 0),
                ]);
                params
            }
            Self::SineWave {
                amplitude,
                frequency,
                phase,
                ..
            } => wave(*amplitude, *frequency, *phase),
            Self::SquareWave {
                amplitude,
                frequency,
                phase,
                duty,
                ..
            } => {
                let mut params = wave(*amplitude, *frequency, *phase);
                params.push(param("duty", *duty, [0.0, 1.0], 3));
                params
            }
        }
    }

    pub fn set_param(&mut self, key: &str, value: f32) {
        match self {
            Self::Discretization {
                sampling_resolution,
                quantization_resolution,
                ..
            } => match key {
                "sampling" => *sampling_resolution = num::floor_u32(value.max(1.0)),
                "quantization" => *quantization_resolution = num::floor_u32(value.max(1.0)),
                _ => {}
            },
            Self::Noise {
                seed,
                amplitude,
                frequency,
                phase,
                octaves,
                decay_sharpness,
                ..
            } => match key {
                "amplitude" => *amplitude = value,
                "frequency" => *frequency = value,
                "phase" => *phase = value,
                "octaves" => *octaves = num::trunc_i32(f64::from(value)),
                "sharpness" => *decay_sharpness = value,
                "seed" => *seed = num::trunc_i32(f64::from(value)),
                _ => {}
            },
            Self::SineWave {
                amplitude,
                frequency,
                phase,
                ..
            } => match key {
                "amplitude" => *amplitude = value,
                "frequency" => *frequency = value,
                "phase" => *phase = value,
                _ => {}
            },
            Self::SquareWave {
                amplitude,
                frequency,
                phase,
                duty,
                ..
            } => match key {
                "amplitude" => *amplitude = value,
                "frequency" => *frequency = value,
                "phase" => *phase = value,
                "duty" => *duty = value,
                _ => {}
            },
        }
    }
}
