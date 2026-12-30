use super::EcsWorld;

mod active_query;
mod audio;
mod camera;
mod curtain;
pub mod expression;
mod placement;
mod types;

pub use active_query::{
    get_active_objects_system, get_active_objects_system_at, parent_matrix, resolve_object_camera,
};
pub(crate) use active_query::{is_camera_kind, is_light_kind};
pub use audio::get_active_audio_system;
pub use expression::evaluate_expressions_for_world;
pub use placement::numeric_params;
pub use types::{
    ActiveObject, Anchor, CapturedObjects, ClipSpan, ClipTargetInfo, ComposeSource,
    FrameBufferKind, LazyDraw,
};

#[cfg(test)]
mod tests;
