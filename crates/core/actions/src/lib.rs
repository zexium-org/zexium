//! 操作カタログ: GUI/MCP共通のActionとReducer骨格。
//!
//! GUI と MCP は同じ操作を実行する。

use serde::{Deserialize, Serialize};

mod catalog;
mod preview;
mod property;
mod session;
mod settings;
mod timeline;

pub use catalog::{
    ActionCategory, AnyAction, CatalogEntry, catalog, input_schema, parse_action, parse_tool_call,
    tool_name,
};
pub use preview::{ALL_PREVIEW_ACTION_KINDS, CameraParams, PreviewAction};
pub use property::{
    ALL_PROPERTY_ACTION_KINDS, EffectValue, MatteMode, PropertyAction, TrackDragKind, TrackRef,
};
pub use session::{
    ALL_SESSION_ACTION_KINDS, EncoderBackendKind, ExportCodecKind, ExportSettings, SessionAction,
};
pub use settings::{
    ALL_SETTINGS_ACTION_KINDS, KeyBinding, SettingsAction, ShortcutScope, SystemSettingValue,
};
pub use timeline::{ALL_TIMELINE_ACTION_KINDS, TimelineAction};

/// アプリケーション操作。UI・ショートカット・MCP は全てこれを生成する。番号は永続化形式のため固定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum CommandId {
    NewProject = 1,
    OpenProject = 2,
    SaveProject = 3,
    SaveProjectAs = 4,
    ExportMedia = 5,
    Quit = 6,
    Undo = 7,
    Redo = 8,
    TogglePlay = 9,
    StepFrameFwd = 10,
    StepFrameBack = 11,
    SeekHome = 12,
    SeekEnd = 13,
    ShowTimeline = 14,
    ShowProperties = 15,
    ShowPreview = 16,
    ShowSystemSettings = 17,
    ShowProjectSettings = 18,
    ShowSceneSettings = 19,
    ShowKeybindings = 20,
    NextProjectTab = 21,
    PrevProjectTab = 22,
    CloseProjectTab = 23,
    NewScene = 24,
    CloseScene = 25,
    NextScene = 26,
    PrevScene = 27,
    DeleteSelected = 28,
    SplitAtPlayhead = 29,
    Duplicate = 30,
    Cut = 31,
    Copy = 32,
    Paste = 33,
    ToggleRipple = 34,
    ZoomIn = 35,
    ZoomOut = 36,
    CutRange = 37,
    CutRangeAndPack = 38,
}

/// Unspecifiedを除く全コマンド（38件）。
pub const ALL_COMMANDS: &[CommandId] = &[
    CommandId::NewProject,
    CommandId::OpenProject,
    CommandId::SaveProject,
    CommandId::SaveProjectAs,
    CommandId::ExportMedia,
    CommandId::Quit,
    CommandId::Undo,
    CommandId::Redo,
    CommandId::TogglePlay,
    CommandId::StepFrameFwd,
    CommandId::StepFrameBack,
    CommandId::SeekHome,
    CommandId::SeekEnd,
    CommandId::ShowTimeline,
    CommandId::ShowProperties,
    CommandId::ShowPreview,
    CommandId::ShowSystemSettings,
    CommandId::ShowProjectSettings,
    CommandId::ShowSceneSettings,
    CommandId::ShowKeybindings,
    CommandId::NextProjectTab,
    CommandId::PrevProjectTab,
    CommandId::CloseProjectTab,
    CommandId::NewScene,
    CommandId::CloseScene,
    CommandId::NextScene,
    CommandId::PrevScene,
    CommandId::DeleteSelected,
    CommandId::SplitAtPlayhead,
    CommandId::Duplicate,
    CommandId::Cut,
    CommandId::Copy,
    CommandId::Paste,
    CommandId::ToggleRipple,
    CommandId::ZoomIn,
    CommandId::ZoomOut,
    CommandId::CutRange,
    CommandId::CutRangeAndPack,
];

impl CommandId {
    /// 種別名を返す。
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::NewProject => "NewProject",
            Self::OpenProject => "OpenProject",
            Self::SaveProject => "SaveProject",
            Self::SaveProjectAs => "SaveProjectAs",
            Self::ExportMedia => "ExportMedia",
            Self::Quit => "Quit",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::TogglePlay => "TogglePlay",
            Self::StepFrameFwd => "StepFrameFwd",
            Self::StepFrameBack => "StepFrameBack",
            Self::SeekHome => "SeekHome",
            Self::SeekEnd => "SeekEnd",
            Self::ShowTimeline => "ShowTimeline",
            Self::ShowProperties => "ShowProperties",
            Self::ShowPreview => "ShowPreview",
            Self::ShowSystemSettings => "ShowSystemSettings",
            Self::ShowProjectSettings => "ShowProjectSettings",
            Self::ShowSceneSettings => "ShowSceneSettings",
            Self::ShowKeybindings => "ShowKeybindings",
            Self::NextProjectTab => "NextProjectTab",
            Self::PrevProjectTab => "PrevProjectTab",
            Self::CloseProjectTab => "CloseProjectTab",
            Self::NewScene => "NewScene",
            Self::CloseScene => "CloseScene",
            Self::NextScene => "NextScene",
            Self::PrevScene => "PrevScene",
            Self::DeleteSelected => "DeleteSelected",
            Self::SplitAtPlayhead => "SplitAtPlayhead",
            Self::Duplicate => "Duplicate",
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::ToggleRipple => "ToggleRipple",
            Self::ZoomIn => "ZoomIn",
            Self::ZoomOut => "ZoomOut",
            Self::CutRange => "CutRange",
            Self::CutRangeAndPack => "CutRangeAndPack",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ALL_COMMANDS;

    #[test]
    fn commands_are_numbered_without_gaps() {
        let numbers: Vec<i32> = ALL_COMMANDS.iter().map(|&command| command as i32).collect();
        assert_eq!(numbers, (1..=38).collect::<Vec<_>>());
    }
}
