//! プロパティ編集のAction。UIはこれを生成するのみで、
//! 実際の状態変更はReducer側（現行はPropertiesPanelのdispatch）が行う。
//! MCPからも同じ形で送れるよう、引数は全て所有値でSerialize可能。

use serde::{Deserialize, Serialize};

/// トラックマットが型から読む値。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatteMode {
    #[default]
    Alpha,
    AlphaInvert,
    Luminance,
    LuminanceInvert,
}

impl MatteMode {
    pub const ALL: [Self; 4] = [
        Self::Alpha,
        Self::AlphaInvert,
        Self::Luminance,
        Self::LuminanceInvert,
    ];
}

/// キーフレームトラックの対象。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackRef {
    Object {
        id: usize,
        key: String,
    },
    Effect {
        id: usize,
        index: usize,
        key: String,
    },
}

/// トラックドラッグの種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackDragKind {
    Single,
    Suffix,
    Prefix,
}

/// エフェクトパラメータ値。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectValue {
    Number(f32),
    Bool(bool),
    Text(String),
    FilePath(String),
    Enum(u32),
    TrackRef(i32),
}

/// プロパティ編集操作。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropertyAction {
    // transform
    SetTransformParam {
        id: usize,
        key: String,
        value: f32,
    },
    // text
    SetText {
        id: usize,
        text: String,
        font_size: f32,
    },
    SetTextParam {
        id: usize,
        key: String,
        value: f32,
    },
    SetTextFontStack {
        id: usize,
        stack: Vec<String>,
    },
    // shape（静的パラメータ。キーフレームはSetKeyframe経由）
    SetShapeParam {
        id: usize,
        key: String,
        value: f32,
    },
    // audio
    SetAudioParams {
        id: usize,
        volume: f32,
        pan: f32,
        mute: bool,
    },
    // group / clip_target（key/value形式）
    SetGroupControlParam {
        id: usize,
        key: String,
        value: f32,
    },
    SetClipTargetParam {
        id: usize,
        key: String,
        value: f32,
    },
    // compositing（modeはBlendMode名）
    /// `parent`の移動・回転・拡大を引き継ぐ。`None`で解除。
    SetParent {
        id: usize,
        parent: Option<usize>,
    },
    /// `source`の絵を型にして切り抜く。`None`で解除。
    SetTrackMatte {
        id: usize,
        source: Option<usize>,
        mode: MatteMode,
    },
    SetBlendMode {
        id: usize,
        mode: String,
    },
    // source（長さは素材に合わせる）
    SetMediaSource {
        id: usize,
        path: String,
    },
    SetSceneSource {
        id: usize,
        scene_id: i32,
    },
    // time_remap（keyframesは(frame, value)列）
    SetTimeRemap {
        id: usize,
        freeze_frame: Option<i32>,
        keyframes: Vec<(i32, f32)>,
    },
    // keyframes
    SetKeyframe {
        target: TrackRef,
        frame: i32,
        value: f32,
        engine_id: String,
        engine_payload: Vec<u8>,
    },
    RemoveKeyframe {
        target: TrackRef,
        frame: i32,
    },
    SeedKeyframeTrack {
        target: TrackRef,
        clip_start: i32,
        base_value: f32,
    },
    InsertKeyframePoint {
        target: TrackRef,
        frame: i32,
    },
    DragKeyframeTrack {
        target: TrackRef,
        from: i32,
        to: i32,
        kind: TrackDragKind,
    },
    EqualizeKeyframeTrack {
        target: TrackRef,
    },
    // effects
    AddEffect {
        id: usize,
        effect_id: String,
    },
    RemoveEffect {
        id: usize,
        index: usize,
    },
    ReorderEffect {
        id: usize,
        from: usize,
        to: usize,
    },
    SetEffectEnabled {
        id: usize,
        index: usize,
        enabled: bool,
    },
    SetEffectParam {
        id: usize,
        index: usize,
        key: String,
        value: EffectValue,
    },
    /// 保存した値をエフェクトへ戻す。
    ApplyEffectPreset {
        id: usize,
        index: usize,
        name: String,
    },
    // audio plugins
    AddAudioPlugin {
        id: usize,
        selected_id: String,
    },
    RemoveAudioPlugin {
        id: usize,
        index: usize,
    },
    ReorderAudioPlugin {
        id: usize,
        from: usize,
        to: usize,
    },
    SetAudioPluginBypass {
        id: usize,
        index: usize,
        bypass: bool,
    },
    SetAudioPluginParam {
        id: usize,
        index: usize,
        param_id: u32,
        value: f64,
    },
}

/// 全PropertyAction種別名（31件）。
pub const ALL_PROPERTY_ACTION_KINDS: &[&str] = &[
    "SetTransformParam",
    "SetText",
    "SetTextParam",
    "SetTextFontStack",
    "SetShapeParam",
    "SetAudioParams",
    "SetGroupControlParam",
    "SetClipTargetParam",
    "SetParent",
    "SetTrackMatte",
    "SetBlendMode",
    "SetTimeRemap",
    "SetMediaSource",
    "SetSceneSource",
    "SetKeyframe",
    "RemoveKeyframe",
    "SeedKeyframeTrack",
    "InsertKeyframePoint",
    "DragKeyframeTrack",
    "EqualizeKeyframeTrack",
    "AddEffect",
    "RemoveEffect",
    "ReorderEffect",
    "SetEffectEnabled",
    "SetEffectParam",
    "ApplyEffectPreset",
    "AddAudioPlugin",
    "RemoveAudioPlugin",
    "ReorderAudioPlugin",
    "SetAudioPluginBypass",
    "SetAudioPluginParam",
];

impl PropertyAction {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::SetTransformParam { .. } => "SetTransformParam",
            Self::SetText { .. } => "SetText",
            Self::SetTextParam { .. } => "SetTextParam",
            Self::SetTextFontStack { .. } => "SetTextFontStack",
            Self::SetShapeParam { .. } => "SetShapeParam",
            Self::SetAudioParams { .. } => "SetAudioParams",
            Self::SetGroupControlParam { .. } => "SetGroupControlParam",
            Self::SetClipTargetParam { .. } => "SetClipTargetParam",
            Self::SetParent { .. } => "SetParent",
            Self::SetTrackMatte { .. } => "SetTrackMatte",
            Self::SetBlendMode { .. } => "SetBlendMode",
            Self::SetTimeRemap { .. } => "SetTimeRemap",
            Self::SetMediaSource { .. } => "SetMediaSource",
            Self::SetSceneSource { .. } => "SetSceneSource",
            Self::SetKeyframe { .. } => "SetKeyframe",
            Self::RemoveKeyframe { .. } => "RemoveKeyframe",
            Self::SeedKeyframeTrack { .. } => "SeedKeyframeTrack",
            Self::InsertKeyframePoint { .. } => "InsertKeyframePoint",
            Self::DragKeyframeTrack { .. } => "DragKeyframeTrack",
            Self::EqualizeKeyframeTrack { .. } => "EqualizeKeyframeTrack",
            Self::AddEffect { .. } => "AddEffect",
            Self::RemoveEffect { .. } => "RemoveEffect",
            Self::ReorderEffect { .. } => "ReorderEffect",
            Self::SetEffectEnabled { .. } => "SetEffectEnabled",
            Self::SetEffectParam { .. } => "SetEffectParam",
            Self::ApplyEffectPreset { .. } => "ApplyEffectPreset",
            Self::AddAudioPlugin { .. } => "AddAudioPlugin",
            Self::RemoveAudioPlugin { .. } => "RemoveAudioPlugin",
            Self::ReorderAudioPlugin { .. } => "ReorderAudioPlugin",
            Self::SetAudioPluginBypass { .. } => "SetAudioPluginBypass",
            Self::SetAudioPluginParam { .. } => "SetAudioPluginParam",
        }
    }

    /// 編集対象のオブジェクトid。
    #[must_use]
    pub const fn object_id(&self) -> usize {
        match self {
            Self::SetTransformParam { id, .. }
            | Self::SetText { id, .. }
            | Self::SetTextParam { id, .. }
            | Self::SetTextFontStack { id, .. }
            | Self::SetShapeParam { id, .. }
            | Self::SetAudioParams { id, .. }
            | Self::SetGroupControlParam { id, .. }
            | Self::SetClipTargetParam { id, .. }
            | Self::SetParent { id, .. }
            | Self::SetTrackMatte { id, .. }
            | Self::SetBlendMode { id, .. }
            | Self::SetTimeRemap { id, .. }
            | Self::SetMediaSource { id, .. }
            | Self::SetSceneSource { id, .. }
            | Self::AddEffect { id, .. }
            | Self::RemoveEffect { id, .. }
            | Self::ReorderEffect { id, .. }
            | Self::SetEffectEnabled { id, .. }
            | Self::SetEffectParam { id, .. }
            | Self::ApplyEffectPreset { id, .. }
            | Self::AddAudioPlugin { id, .. }
            | Self::RemoveAudioPlugin { id, .. }
            | Self::ReorderAudioPlugin { id, .. }
            | Self::SetAudioPluginBypass { id, .. }
            | Self::SetAudioPluginParam { id, .. } => *id,
            Self::SetKeyframe { target, .. }
            | Self::RemoveKeyframe { target, .. }
            | Self::SeedKeyframeTrack { target, .. }
            | Self::InsertKeyframePoint { target, .. }
            | Self::DragKeyframeTrack { target, .. }
            | Self::EqualizeKeyframeTrack { target } => match target {
                TrackRef::Object { id, .. } | TrackRef::Effect { id, .. } => *id,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ALL_PROPERTY_ACTION_KINDS, EffectValue, MatteMode, PropertyAction, TrackDragKind, TrackRef,
    };

    fn samples() -> Vec<PropertyAction> {
        [value_samples(), keyframe_samples(), stack_samples()].concat()
    }

    fn value_samples() -> Vec<PropertyAction> {
        vec![
            PropertyAction::SetTransformParam {
                id: 1,
                key: "x".into(),
                value: 1.0,
            },
            PropertyAction::SetText {
                id: 1,
                text: "hi".into(),
                font_size: 32.0,
            },
            PropertyAction::SetTextParam {
                id: 1,
                key: "size".into(),
                value: 2.0,
            },
            PropertyAction::SetTextFontStack {
                id: 1,
                stack: vec!["sans".into()],
            },
            PropertyAction::SetShapeParam {
                id: 1,
                key: "w".into(),
                value: 3.0,
            },
            PropertyAction::SetAudioParams {
                id: 1,
                volume: 0.5,
                pan: 0.0,
                mute: false,
            },
            PropertyAction::SetGroupControlParam {
                id: 1,
                key: "g".into(),
                value: 1.0,
            },
            PropertyAction::SetClipTargetParam {
                id: 1,
                key: "c".into(),
                value: 1.0,
            },
            PropertyAction::SetParent {
                id: 1,
                parent: Some(2),
            },
            PropertyAction::SetTrackMatte {
                id: 1,
                source: None,
                mode: MatteMode::Alpha,
            },
            PropertyAction::SetBlendMode {
                id: 1,
                mode: "Add".into(),
            },
            PropertyAction::SetTimeRemap {
                id: 1,
                freeze_frame: Some(0),
                keyframes: vec![(0, 0.0)],
            },
            PropertyAction::SetMediaSource {
                id: 1,
                path: "clip.mp4".into(),
            },
            PropertyAction::SetSceneSource { id: 1, scene_id: 2 },
        ]
    }

    fn keyframe_samples() -> Vec<PropertyAction> {
        let obj = || TrackRef::Object {
            id: 1,
            key: "x".into(),
        };
        vec![
            PropertyAction::SetKeyframe {
                target: obj(),
                frame: 10,
                value: 1.0,
                engine_id: "zexium-easing-standard".into(),
                engine_payload: vec![],
            },
            PropertyAction::RemoveKeyframe {
                target: obj(),
                frame: 10,
            },
            PropertyAction::SeedKeyframeTrack {
                target: obj(),
                clip_start: 0,
                base_value: 1.0,
            },
            PropertyAction::InsertKeyframePoint {
                target: obj(),
                frame: 5,
            },
            PropertyAction::DragKeyframeTrack {
                target: obj(),
                from: 5,
                to: 8,
                kind: TrackDragKind::Suffix,
            },
            PropertyAction::EqualizeKeyframeTrack {
                target: TrackRef::Effect {
                    id: 1,
                    index: 0,
                    key: "blur".into(),
                },
            },
        ]
    }

    fn stack_samples() -> Vec<PropertyAction> {
        vec![
            PropertyAction::AddEffect {
                id: 1,
                effect_id: "mask_shape".into(),
            },
            PropertyAction::RemoveEffect { id: 1, index: 0 },
            PropertyAction::ReorderEffect {
                id: 1,
                from: 0,
                to: 1,
            },
            PropertyAction::SetEffectEnabled {
                id: 1,
                index: 0,
                enabled: true,
            },
            PropertyAction::SetEffectParam {
                id: 1,
                index: 0,
                key: "radius".into(),
                value: EffectValue::Number(0.4),
            },
            PropertyAction::ApplyEffectPreset {
                id: 1,
                index: 0,
                name: "a".into(),
            },
            PropertyAction::AddAudioPlugin {
                id: 1,
                selected_id: "comp".into(),
            },
            PropertyAction::RemoveAudioPlugin { id: 1, index: 0 },
            PropertyAction::ReorderAudioPlugin {
                id: 1,
                from: 1,
                to: 0,
            },
            PropertyAction::SetAudioPluginBypass {
                id: 1,
                index: 0,
                bypass: true,
            },
            PropertyAction::SetAudioPluginParam {
                id: 1,
                index: 0,
                param_id: 3,
                value: 0.5,
            },
        ]
    }

    #[test]
    fn catalog_covers_all_kinds() {
        let kinds: Vec<&str> = samples().iter().map(PropertyAction::kind).collect();
        assert_eq!(kinds, ALL_PROPERTY_ACTION_KINDS);
    }

    #[test]
    fn serde_roundtrip() {
        for action in samples() {
            let json = serde_json::to_string(&action).unwrap();
            let back: PropertyAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
    }
}
