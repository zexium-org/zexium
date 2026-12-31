use serde::{Deserialize, Serialize};

mod modifier;
mod params;
mod path;
mod shape;

pub use modifier::{Modifier, apply_modifiers};
pub use params::Param;
pub use path::{CurvePath, Joint, Node, Shape, Side, Y_RANGE};
use shape::{bezier_ease, bounce_ease, elastic_ease};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub enum CurveKind {
    #[default]
    Linear,
    Bezier {
        handle_left: [f32; 2],
        handle_right: [f32; 2],
    },
    Bounce {
        cor: f32,
        period: f32,
        reversed: bool,
    },
    Elastic {
        amplitude: f32,
        frequency: f32,
        decay: f32,
        reversed: bool,
    },
    Standard {
        name: String,
    },
    Path {
        path: CurvePath,
    },
}

impl CurveKind {
    pub fn standard(name: impl Into<String>) -> Self {
        Self::Standard { name: name.into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApplyMode {
    #[default]
    Normal,
    IgnoreMidPoint,
    Interpolate,
}

const fn default_true() -> bool {
    true
}

#[must_use]
pub fn evaluate_kind(kind: &CurveKind, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        CurveKind::Linear => t,
        CurveKind::Bezier {
            handle_left,
            handle_right,
        } => bezier_ease(t, *handle_left, *handle_right),
        CurveKind::Bounce {
            cor,
            period,
            reversed,
        } => bounce_ease(t, *cor, *period, *reversed),
        CurveKind::Elastic {
            amplitude,
            frequency,
            decay,
            reversed,
        } => elastic_ease(t, *amplitude, *frequency, *decay, *reversed),
        CurveKind::Standard { name } => evaluate_standard(name, t),
        CurveKind::Path { path } => path.evaluate(t),
    }
}

/// `Standard` の名前は `ease{WAYS}{FAMILIES}`。
pub const WAYS: [&str; 4] = ["In", "Out", "InOut", "OutIn"];
pub const FAMILIES: [&str; 10] = [
    "Sine", "Quad", "Cubic", "Quart", "Quint", "Expo", "Circ", "Back", "Elastic", "Bounce",
];

fn bounce_out(x: f32) -> f32 {
    const N: f32 = 7.5625;
    const D: f32 = 2.75;
    let (center, floor) = if x < 1.0 / D {
        (0.0, 0.0)
    } else if x < 2.0 / D {
        (1.5 / D, 0.75)
    } else if x < 2.5 / D {
        (2.25 / D, 0.9375)
    } else {
        (2.625 / D, 0.984_375)
    };
    (N * (x - center)).mul_add(x - center, floor)
}

fn evaluate_standard(name: &str, t: f32) -> f32 {
    let Some(family) = FAMILIES.iter().find(|family| name.ends_with(*family)) else {
        return t;
    };
    // 加速する向き (easeIn) の形。
    let base = |x: f32| match *family {
        "Sine" => 1.0 - (x * std::f32::consts::FRAC_PI_2).cos(),
        "Quad" => x * x,
        "Cubic" => x * x * x,
        "Quart" => x.powi(4),
        "Quint" => x.powi(5),
        "Expo" if x <= 0.0 => 0.0,
        "Expo" => 10.0f32.mul_add(x, -10.0).exp2(),
        "Circ" => 1.0 - x.mul_add(-x, 1.0).max(0.0).sqrt(),
        "Elastic" if x <= 0.0 || x >= 1.0 => x.clamp(0.0, 1.0),
        "Elastic" => {
            -10.0f32.mul_add(x, -10.0).exp2()
                * (x.mul_add(10.0, -10.75) * std::f32::consts::TAU / 3.0).sin()
        }
        "Bounce" => 1.0 - bounce_out(1.0 - x),
        _ => (1.70158 * x).mul_add(-x, 2.70158 * x * x * x),
    };
    if name.starts_with("easeInOut") {
        if t < 0.5 {
            base(t * 2.0) / 2.0
        } else {
            1.0 - base(2.0f32.mul_add(-t, 2.0)) / 2.0
        }
    } else if name.starts_with("easeOutIn") {
        if t < 0.5 {
            (1.0 - base(2.0f32.mul_add(-t, 1.0))) / 2.0
        } else {
            base(2.0f32.mul_add(t, -1.0)) / 2.0 + 0.5
        }
    } else if name.starts_with("easeOut") {
        1.0 - base(1.0 - t)
    } else {
        base(t)
    }
}

#[must_use]
pub fn evaluate_kind_with_modifiers(kind: &CurveKind, mods: &[Modifier], t: f32) -> f32 {
    apply_modifiers(|u| evaluate_kind(kind, u), mods)(t.clamp(0.0, 1.0))
}
