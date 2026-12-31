mod audio;
mod clip_target;
mod expression;
mod group_control;
mod hierarchy;
mod param_access;
mod shape_misc;
mod text;
mod time_remap;

pub use audio::AudioParams;
pub use clip_target::{ClipMode, ClipTarget};
pub use expression::{ExpressionBinding, PropertyExpressions};
pub use group_control::{GroupControl, SceneObject};
pub use hierarchy::{ParentRef, TrackMatte};
pub use param_access::{KindId, Layer, ObjectId, ParamAccess, SceneId, TimeRange};
pub use shape_misc::{FIGURE_SPECTRUM, KeyframeTracks, MediaSource, PluginParams, ShapeParams};
pub use text::{TextAlign, TextContent};
pub use time_remap::TimeRemap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, shipyard::Component, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Add,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Difference,
    Exclusion,
}

impl BlendMode {
    #[must_use]
    pub const fn pipeline_index(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Add => 1,
            Self::Multiply => 2,
            Self::Screen => 3,
            Self::Overlay => 4,
            Self::Darken => 5,
            Self::Lighten => 6,
            Self::Difference => 7,
            Self::Exclusion => 8,
        }
    }

    #[must_use]
    pub const fn from_pipeline_index(index: u32) -> Self {
        match index {
            1 => Self::Add,
            2 => Self::Multiply,
            3 => Self::Screen,
            4 => Self::Overlay,
            5 => Self::Darken,
            6 => Self::Lighten,
            7 => Self::Difference,
            8 => Self::Exclusion,
            _ => Self::Normal,
        }
    }
}
