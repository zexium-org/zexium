use serde::{Deserialize, Serialize};

mod modifier;
mod shape;

pub(crate) use modifier::fbm_noise1;
pub use modifier::{Modifier, apply_modifiers};
use shape::{bezier_ease, bounce_ease, elastic_ease};
pub use shape::{
    bounce_handle, bounce_set_handle, elastic_amp_handle_y, elastic_freq_decay_handle,
    elastic_set_amp, elastic_set_freq_decay,
};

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
    Normal {
        segments: Vec<CurveSegment>,
    },
    Script {
        source: String,
    },
}

impl CurveKind {
    pub fn label(&self) -> &'static str {
        match self {
            CurveKind::Linear => "Linear",
            CurveKind::Bezier { .. } => "Bezier",
            CurveKind::Bounce { .. } => "Bounce",
            CurveKind::Elastic { .. } => "Elastic",
            CurveKind::Standard { .. } => "Standard",
            CurveKind::Normal { .. } => "Normal",
            CurveKind::Script { .. } => "Script",
        }
    }

    pub fn default_bezier() -> Self {
        CurveKind::Bezier {
            handle_left: [0.42, 0.0],
            handle_right: [0.58, 1.0],
        }
    }

    pub fn default_bounce() -> Self {
        CurveKind::Bounce {
            cor: 0.6,
            period: 0.5,
            reversed: false,
        }
    }

    pub fn default_elastic() -> Self {
        CurveKind::Elastic {
            amplitude: 1.0,
            frequency: 5.0,
            decay: 6.0,
            reversed: false,
        }
    }

    pub fn default_normal() -> Self {
        CurveKind::Normal {
            segments: vec![CurveSegment {
                anchor_start: [0.0, 0.0],
                anchor_end: [1.0, 1.0],
                kind: SegmentCurveKind::Linear,
                modifiers: Vec::new(),
            }],
        }
    }

    pub fn default_script() -> Self {
        CurveKind::Script {
            source: "return t".to_owned(),
        }
    }

    pub fn standard(name: impl Into<String>) -> Self {
        CurveKind::Standard { name: name.into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SegmentCurveKind {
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
}

impl SegmentCurveKind {
    pub fn label(&self) -> &'static str {
        match self {
            SegmentCurveKind::Linear => "Linear",
            SegmentCurveKind::Bezier { .. } => "Bezier",
            SegmentCurveKind::Bounce { .. } => "Bounce",
            SegmentCurveKind::Elastic { .. } => "Elastic",
        }
    }

    pub fn evaluate(&self, t: f32) -> f32 {
        match self {
            SegmentCurveKind::Linear => t,
            SegmentCurveKind::Bezier {
                handle_left,
                handle_right,
            } => bezier_ease(t, *handle_left, *handle_right),
            SegmentCurveKind::Bounce {
                cor,
                period,
                reversed,
            } => bounce_ease(t, *cor, *period, *reversed),
            SegmentCurveKind::Elastic {
                amplitude,
                frequency,
                decay,
                reversed,
            } => elastic_ease(t, *amplitude, *frequency, *decay, *reversed),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurveSegment {
    pub anchor_start: [f32; 2],
    pub anchor_end: [f32; 2],
    pub kind: SegmentCurveKind,
    pub modifiers: Vec<Modifier>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApplyMode {
    #[default]
    Normal,
    IgnoreMidPoint,
    Interpolate,
}

impl ApplyMode {
    pub fn label(self) -> &'static str {
        match self {
            ApplyMode::Normal => "通常",
            ApplyMode::IgnoreMidPoint => "中間点を無視",
            ApplyMode::Interpolate => "中間点を補間",
        }
    }
}

fn default_true() -> bool {
    true
}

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
        CurveKind::Normal { segments } => evaluate_normal(segments, t),
        CurveKind::Script { source } => crate::script::evaluate(source, t).unwrap_or(t),
    }
}

fn evaluate_standard(name: &str, t: f32) -> f32 {
    if name == "linear" {
        return t;
    }
    let family = if name.contains("Sine") {
        1
    } else if name.contains("Quad") {
        2
    } else if name.contains("Cubic") {
        3
    } else if name.contains("Quart") {
        4
    } else if name.contains("Quint") {
        5
    } else if name.contains("Expo") {
        6
    } else if name.contains("Circ") {
        7
    } else {
        8
    };
    let base = |x: f32| match family {
        1 => 1.0 - (x * std::f32::consts::FRAC_PI_2).cos(),
        2 => x * x,
        3 => x * x * x,
        4 => x.powi(4),
        5 => x.powi(5),
        6 => {
            if x == 0.0 {
                0.0
            } else {
                (2.0_f32).powf(10.0 * x - 10.0)
            }
        }
        7 => 1.0 - (1.0 - x * x).sqrt(),
        _ => 2.70158 * x * x * x - 1.70158 * x * x,
    };
    if name.starts_with("easeInOut") {
        if t < 0.5 {
            base(t * 2.0) / 2.0
        } else {
            1.0 - base(2.0 - 2.0 * t) / 2.0
        }
    } else if name.starts_with("easeOutIn") {
        if t < 0.5 {
            (1.0 - base(1.0 - 2.0 * t)) / 2.0
        } else {
            base(2.0 * t - 1.0) / 2.0 + 0.5
        }
    } else if name.starts_with("easeOut") {
        1.0 - base(1.0 - t)
    } else {
        base(t)
    }
}

pub fn evaluate_kind_with_modifiers(kind: &CurveKind, mods: &[Modifier], t: f32) -> f32 {
    let base_t = t.clamp(0.0, 1.0);
    if mods.is_empty() {
        return evaluate_kind(kind, base_t);
    }
    let kind = kind.clone();
    apply_modifiers(move |u| evaluate_kind(&kind, u), mods)(base_t)
}

fn evaluate_normal(segments: &[CurveSegment], t: f32) -> f32 {
    if segments.is_empty() {
        return t;
    }
    if segments.len() == 1 {
        return evaluate_segment(&segments[0], t);
    }
    let idx = segments.partition_point(|s| s.anchor_end[0] < t);
    let idx = idx.min(segments.len() - 1);
    evaluate_segment(&segments[idx], t)
}

fn evaluate_segment(seg: &CurveSegment, t: f32) -> f32 {
    let x0 = seg.anchor_start[0];
    let x1 = seg.anchor_end[0];
    let span = (x1 - x0).max(1e-6);
    let local_t = ((t - x0) / span).clamp(0.0, 1.0);
    let y0 = seg.anchor_start[1];
    let y1 = seg.anchor_end[1];
    let base_t = local_t.clamp(0.0, 1.0);
    let local_y = if seg.modifiers.is_empty() {
        seg.kind.evaluate(base_t)
    } else {
        let kind = seg.kind.clone();
        apply_modifiers(move |u| kind.evaluate(u), &seg.modifiers)(base_t)
    };
    y0 + (y1 - y0) * local_y
}

pub fn add_segment(segments: &mut Vec<CurveSegment>, at_x: f32) {
    let insert_at = segments.partition_point(|s| s.anchor_start[0] < at_x);
    let (start, end) = if insert_at == 0 {
        (0.0, segments.first().map_or(1.0, |s| s.anchor_start[0]))
    } else if insert_at >= segments.len() {
        (segments.last().map_or(0.0, |s| s.anchor_end[0]), 1.0)
    } else {
        (
            segments[insert_at - 1].anchor_end[0],
            segments[insert_at].anchor_start[0],
        )
    };
    segments.insert(
        insert_at,
        CurveSegment {
            anchor_start: [start, 0.0],
            anchor_end: [end, 1.0],
            kind: SegmentCurveKind::Linear,
            modifiers: Vec::new(),
        },
    );
}

pub fn drag_anchor_x(segments: &mut [CurveSegment], boundary_index: usize, new_x: f32) {
    if boundary_index == 0 || boundary_index >= segments.len() {
        return;
    }
    let lower = segments[boundary_index - 1].anchor_start[0] + 1e-3;
    let upper = segments
        .get(boundary_index + 1)
        .map_or(1.0, |s| s.anchor_end[0] - 1e-3);
    let clamped = new_x.clamp(lower, upper);
    segments[boundary_index - 1].anchor_end[0] = clamped;
    segments[boundary_index].anchor_start[0] = clamped;
}

pub fn remove_segment(segments: &mut Vec<CurveSegment>, index: usize) {
    if segments.len() > 1 && index < segments.len() {
        segments.remove(index);
    }
}

pub fn replace_segment_kind(segments: &mut [CurveSegment], index: usize, kind: SegmentCurveKind) {
    if let Some(seg) = segments.get_mut(index) {
        seg.kind = kind;
    }
}
