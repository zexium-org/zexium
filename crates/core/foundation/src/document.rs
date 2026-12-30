use crate::audio_plugins::PluginInstanceRef;
use crate::components::{
    AudioParams, BlendMode, ClipTarget, GroupControl, MediaSource, ShapeParams, TextContent,
    TimeRemap, TrackMatte,
};
use crate::scene::SceneMeta;
use crate::transform::{Camera, Transform};
use crate::types::{EffectInstance, Keyframe};
use std::collections::HashMap;
use std::path::PathBuf;
use zexium_media_runtime::MediaKind;

/// 保存形式の番号をオブジェクト番号にする。
fn object_id(value: u64) -> Result<usize, String> {
    usize::try_from(value).map_err(|_| format!("範囲外のオブジェクトIDです: {value}"))
}

#[derive(Clone, Debug)]
pub struct MediaSourceDoc {
    pub path: PathBuf,
    pub kind: MediaKind,
    pub trim_in_frame: i64,
}

impl From<&MediaSource> for MediaSourceDoc {
    fn from(m: &MediaSource) -> Self {
        Self {
            path: m.path.clone(),
            kind: m.kind,
            trim_in_frame: m.trim_in_frame,
        }
    }
}

impl From<&MediaSourceDoc> for MediaSource {
    fn from(m: &MediaSourceDoc) -> Self {
        Self {
            path: m.path.clone(),
            kind: m.kind,
            trim_in_frame: m.trim_in_frame,
        }
    }
}

impl From<&MediaSourceDoc> for zexium_schema::MediaSourceDoc {
    fn from(m: &MediaSourceDoc) -> Self {
        Self {
            path: m.path.to_string_lossy().to_string(),
            kind: match m.kind {
                MediaKind::Video => zexium_schema::MediaKind::Video as i32,
                MediaKind::Image => zexium_schema::MediaKind::Image as i32,
                MediaKind::Audio => zexium_schema::MediaKind::Audio as i32,
            },
            trim_in_frame: m.trim_in_frame,
        }
    }
}

impl TryFrom<&zexium_schema::MediaSourceDoc> for MediaSourceDoc {
    type Error = String;

    fn try_from(m: &zexium_schema::MediaSourceDoc) -> Result<Self, Self::Error> {
        Ok(Self {
            path: PathBuf::from(&m.path),
            kind: match m.kind() {
                zexium_schema::MediaKind::Image => MediaKind::Image,
                zexium_schema::MediaKind::Audio => MediaKind::Audio,
                zexium_schema::MediaKind::Video | zexium_schema::MediaKind::Unspecified => {
                    MediaKind::Video
                }
            },
            trim_in_frame: m.trim_in_frame,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct TimeRemapDoc {
    pub keyframes: Vec<Keyframe>,
    pub freeze_frame: Option<i32>,
}

impl From<&TimeRemap> for TimeRemapDoc {
    fn from(value: &TimeRemap) -> Self {
        Self {
            keyframes: value.keyframes.clone(),
            freeze_frame: value.freeze_frame,
        }
    }
}

impl From<&TimeRemapDoc> for TimeRemap {
    fn from(value: &TimeRemapDoc) -> Self {
        Self {
            keyframes: value.keyframes.clone(),
            freeze_frame: value.freeze_frame,
        }
    }
}

impl From<&TimeRemapDoc> for zexium_schema::TimeRemapDoc {
    fn from(value: &TimeRemapDoc) -> Self {
        Self {
            keyframes: value
                .keyframes
                .iter()
                .map(zexium_schema::Keyframe::from)
                .collect(),
            freeze_frame: value.freeze_frame,
        }
    }
}

impl TryFrom<&zexium_schema::TimeRemapDoc> for TimeRemapDoc {
    type Error = String;

    fn try_from(value: &zexium_schema::TimeRemapDoc) -> Result<Self, Self::Error> {
        Ok(Self {
            keyframes: value
                .keyframes
                .iter()
                .map(Keyframe::try_from)
                .collect::<Result<Vec<_>, _>>()?,
            freeze_frame: value.freeze_frame,
        })
    }
}

fn blend_mode_to_i32(mode: BlendMode) -> i32 {
    i32::try_from(mode.pipeline_index()).unwrap_or(0)
}

fn blend_mode_from_i32(value: i32) -> BlendMode {
    BlendMode::from_pipeline_index(u32::try_from(value).unwrap_or(0))
}

#[derive(Clone, Debug, Default)]
pub struct ObjectPayload {
    pub text: Option<TextContent>,
    pub shape: Option<ShapeParams>,
    pub plugin_params: Option<HashMap<String, f32>>,
    pub media: Option<MediaSourceDoc>,
    pub plugin_chain: Option<Vec<PluginInstanceRef>>,
    pub scene: Option<i32>,
    pub group_control: Option<GroupControl>,
    pub clip_target: Option<ClipTarget>,
    pub parent_id: Option<usize>,
    pub track_matte: Option<TrackMatte>,
    pub blend_mode: Option<BlendMode>,
    pub time_remap: Option<TimeRemapDoc>,
    pub camera: Option<Camera>,
}

impl From<&ObjectPayload> for zexium_schema::ObjectPayload {
    fn from(p: &ObjectPayload) -> Self {
        Self {
            text: p.text.as_ref().map(zexium_schema::TextContent::from),
            shape: p.shape.as_ref().map(zexium_schema::ShapeParams::from),
            plugin_params: p.plugin_params.clone().unwrap_or_default(),
            media: p.media.as_ref().map(zexium_schema::MediaSourceDoc::from),
            plugin_chain: p
                .plugin_chain
                .clone()
                .unwrap_or_default()
                .iter()
                .map(zexium_schema::PluginInstanceRef::from)
                .collect(),
            scene: p.scene,
            group_control: p
                .group_control
                .as_ref()
                .map(zexium_schema::GroupControl::from),
            clip_target: p.clip_target.as_ref().map(zexium_schema::ClipTarget::from),
            parent_id: p.parent_id.map(|v| v as u64),
            track_matte: p.track_matte.map(zexium_schema::TrackMatte::from),
            blend_mode: p.blend_mode.map(blend_mode_to_i32),
            time_remap: p.time_remap.as_ref().map(zexium_schema::TimeRemapDoc::from),
        }
    }
}

impl TryFrom<&zexium_schema::ObjectPayload> for ObjectPayload {
    type Error = String;

    fn try_from(p: &zexium_schema::ObjectPayload) -> Result<Self, Self::Error> {
        Ok(Self {
            text: p.text.as_ref().map(TextContent::try_from).transpose()?,
            shape: p.shape.as_ref().map(ShapeParams::try_from).transpose()?,
            plugin_params: (!p.plugin_params.is_empty()).then(|| {
                p.plugin_params
                    .iter()
                    .map(|(k, v)| (k.clone(), *v))
                    .collect()
            }),
            media: p.media.as_ref().map(MediaSourceDoc::try_from).transpose()?,
            plugin_chain: (!p.plugin_chain.is_empty()).then(|| {
                p.plugin_chain
                    .iter()
                    .map(PluginInstanceRef::try_from)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap_or_default()
            }),
            scene: p.scene,
            group_control: p
                .group_control
                .as_ref()
                .map(GroupControl::try_from)
                .transpose()?,
            clip_target: p
                .clip_target
                .as_ref()
                .map(ClipTarget::try_from)
                .transpose()?,
            parent_id: p.parent_id.map(object_id).transpose()?,
            track_matte: p
                .track_matte
                .as_ref()
                .map(TrackMatte::try_from)
                .transpose()?,
            blend_mode: p.blend_mode.map(blend_mode_from_i32),
            time_remap: p
                .time_remap
                .as_ref()
                .map(TimeRemapDoc::try_from)
                .transpose()?,
            camera: None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ObjectDoc {
    pub id: usize,
    pub scene_id: i32,
    pub kind_stable_id: String,
    pub layer: i32,
    pub start_frame: i32,
    pub end_frame: i32,
    pub transform: Transform,
    pub audio: AudioParams,
    pub effects: Vec<EffectInstance>,
    pub payload: ObjectPayload,
    pub keyframes: HashMap<String, Vec<Keyframe>>,
}

impl From<&ObjectDoc> for zexium_schema::ObjectDoc {
    fn from(value: &ObjectDoc) -> Self {
        let mut keyframes = std::collections::HashMap::new();
        for (track, frames) in &value.keyframes {
            keyframes.insert(
                track.clone(),
                zexium_schema::KeyframeTrack {
                    keyframes: frames.iter().map(zexium_schema::Keyframe::from).collect(),
                },
            );
        }
        Self {
            id: value.id as u64,
            scene_id: value.scene_id,
            kind_stable_id: value.kind_stable_id.clone(),
            layer: value.layer,
            start_frame: value.start_frame,
            end_frame: value.end_frame,
            transform: Some(zexium_schema::Transform::from(&value.transform)),
            audio: Some(zexium_schema::AudioParams::from(&value.audio)),
            effects: value
                .effects
                .iter()
                .map(zexium_schema::EffectInstance::from)
                .collect(),
            payload: Some(zexium_schema::ObjectPayload::from(&value.payload)),
            keyframes,
        }
    }
}

impl TryFrom<&zexium_schema::ObjectDoc> for ObjectDoc {
    type Error = String;

    fn try_from(value: &zexium_schema::ObjectDoc) -> Result<Self, Self::Error> {
        Ok(Self {
            id: object_id(value.id)?,
            scene_id: value.scene_id,
            kind_stable_id: value.kind_stable_id.clone(),
            layer: value.layer,
            start_frame: value.start_frame,
            end_frame: value.end_frame,
            transform: Transform::try_from(
                value
                    .transform
                    .as_ref()
                    .unwrap_or(&zexium_schema::Transform::default()),
            )?,
            audio: AudioParams::try_from(
                value
                    .audio
                    .as_ref()
                    .unwrap_or(&zexium_schema::AudioParams::default()),
            )?,
            effects: value
                .effects
                .iter()
                .map(EffectInstance::try_from)
                .collect::<Result<Vec<_>, _>>()?,
            payload: ObjectPayload::try_from(
                value
                    .payload
                    .as_ref()
                    .unwrap_or(&zexium_schema::ObjectPayload::default()),
            )?,
            keyframes: value
                .keyframes
                .iter()
                .map(|(k, v)| {
                    Ok((
                        k.clone(),
                        v.keyframes
                            .iter()
                            .map(Keyframe::try_from)
                            .collect::<Result<Vec<_>, _>>()?,
                    ))
                })
                .collect::<Result<HashMap<_, _>, String>>()?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct DocumentModel {
    pub project_name: String,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
    pub active_scene: i32,
    pub next_object_id: usize,
    pub scenes: Vec<SceneMeta>,
    pub objects: Vec<ObjectDoc>,
}

impl From<&DocumentModel> for zexium_schema::DocumentModel {
    fn from(value: &DocumentModel) -> Self {
        Self {
            schema_version: 1,
            project_name: value.project_name.clone(),
            audio_sample_rate: value.audio_sample_rate,
            audio_channels: value.audio_channels,
            active_scene: value.active_scene,
            next_object_id: value.next_object_id as u64,
            scenes: value
                .scenes
                .iter()
                .map(zexium_schema::SceneMeta::from)
                .collect(),
            objects: value
                .objects
                .iter()
                .map(zexium_schema::ObjectDoc::from)
                .collect(),
        }
    }
}

impl TryFrom<&zexium_schema::DocumentModel> for DocumentModel {
    type Error = String;

    fn try_from(value: &zexium_schema::DocumentModel) -> Result<Self, Self::Error> {
        Ok(Self {
            project_name: value.project_name.clone(),
            audio_sample_rate: value.audio_sample_rate,
            audio_channels: value.audio_channels,
            active_scene: value.active_scene,
            next_object_id: object_id(value.next_object_id)?,
            scenes: value
                .scenes
                .iter()
                .map(SceneMeta::try_from)
                .collect::<Result<Vec<_>, _>>()?,
            objects: value
                .objects
                .iter()
                .map(ObjectDoc::try_from)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl TryFrom<zexium_schema::DocumentModel> for DocumentModel {
    type Error = String;

    fn try_from(value: zexium_schema::DocumentModel) -> Result<Self, Self::Error> {
        Self::try_from(&value)
    }
}
