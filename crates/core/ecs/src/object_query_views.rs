use crate::effects::EffectStack;
use shipyard::{Borrow, BorrowInfo, View};
use zexium_foundation::audio_plugins::PluginChain;
use zexium_foundation::components::{
    AudioParams, BlendMode, ClipTarget, GroupControl, KeyframeTracks, KindId, Layer, MediaSource,
    ObjectId, ParentRef, PluginParams, SceneId, SceneObject, ShapeParams, TextContent, TimeRange,
    TimeRemap, TrackMatte,
};
use zexium_foundation::transform::{Camera, Transform};

#[derive(Borrow, BorrowInfo)]
pub struct ObjectQueryViews<'v> {
    pub object_ids: View<'v, ObjectId>,
    pub time_ranges: View<'v, TimeRange>,
    pub kind_ids: View<'v, KindId>,
    pub layers: View<'v, Layer>,
    pub scene_ids: View<'v, SceneId>,
    pub transforms: View<'v, Transform>,
    pub audio: View<'v, AudioParams>,
    pub stacks: View<'v, EffectStack>,
    pub texts: View<'v, TextContent>,
    pub shapes: View<'v, ShapeParams>,
    pub plugins: View<'v, PluginParams>,
    pub media: View<'v, MediaSource>,
    pub keyframes: View<'v, KeyframeTracks>,
    pub plugin_chains: View<'v, PluginChain>,
    pub scene_objects: View<'v, SceneObject>,
    pub group_controls: View<'v, GroupControl>,
    pub clip_targets: View<'v, ClipTarget>,
    pub parent_refs: View<'v, ParentRef>,
    pub track_mattes: View<'v, TrackMatte>,
    pub blend_modes: View<'v, BlendMode>,
    pub time_remaps: View<'v, TimeRemap>,
    pub cameras: View<'v, Camera>,
}
