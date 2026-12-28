//! 操作カタログ: GUI/MCP共通のActionとReducer骨格。
//!
//! 段4でGUIを剥離し、UIとMCPが同じActionを叩く形にするための基盤。
//! 現時点では従来のCommandId 38件をActionへ移行したもの。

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
pub use preview::{
    ALL_PREVIEW_ACTION_KINDS, CameraParams, FnPreviewReducer, PreviewAction, PreviewReducer,
};
pub use property::{
    ALL_PROPERTY_ACTION_KINDS, EffectValue, FnPropertyReducer, PropertyAction, PropertyReducer,
    TrackDragKind, TrackRef,
};
pub use session::{
    ALL_SESSION_ACTION_KINDS, EncoderBackendKind, ExportCodecKind, FnSessionReducer, SessionAction,
    SessionReducer,
};
pub use settings::{
    ALL_SETTINGS_ACTION_KINDS, FnSettingsReducer, KeyBinding, SettingsAction, SettingsReducer,
    ShortcutScope, SystemSettingValue,
};
pub use timeline::{ALL_TIMELINE_ACTION_KINDS, FnTimelineReducer, TimelineAction, TimelineReducer};

/// ショートカット等で識別されるコマンド。数値は永続化形式と対応するため固定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum CommandId {
    Unspecified = 0,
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

/// アプリケーション操作。UI・ショートカット・MCPは全てこれを生成する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    NewProject,
    OpenProject,
    SaveProject,
    SaveProjectAs,
    ExportMedia,
    Quit,
    Undo,
    Redo,
    TogglePlay,
    StepFrameFwd,
    StepFrameBack,
    SeekHome,
    SeekEnd,
    ShowTimeline,
    ShowProperties,
    ShowPreview,
    ShowSystemSettings,
    ShowProjectSettings,
    ShowSceneSettings,
    ShowKeybindings,
    NextProjectTab,
    PrevProjectTab,
    CloseProjectTab,
    NewScene,
    CloseScene,
    NextScene,
    PrevScene,
    DeleteSelected,
    SplitAtPlayhead,
    Duplicate,
    Cut,
    Copy,
    Paste,
    ToggleRipple,
    ZoomIn,
    ZoomOut,
    CutRange,
    CutRangeAndPack,
}

/// 全Action（38件）。操作カタログの網羅性確認に使う。
pub const ALL_ACTIONS: &[Action] = &[
    Action::NewProject,
    Action::OpenProject,
    Action::SaveProject,
    Action::SaveProjectAs,
    Action::ExportMedia,
    Action::Quit,
    Action::Undo,
    Action::Redo,
    Action::TogglePlay,
    Action::StepFrameFwd,
    Action::StepFrameBack,
    Action::SeekHome,
    Action::SeekEnd,
    Action::ShowTimeline,
    Action::ShowProperties,
    Action::ShowPreview,
    Action::ShowSystemSettings,
    Action::ShowProjectSettings,
    Action::ShowSceneSettings,
    Action::ShowKeybindings,
    Action::NextProjectTab,
    Action::PrevProjectTab,
    Action::CloseProjectTab,
    Action::NewScene,
    Action::CloseScene,
    Action::NextScene,
    Action::PrevScene,
    Action::DeleteSelected,
    Action::SplitAtPlayhead,
    Action::Duplicate,
    Action::Cut,
    Action::Copy,
    Action::Paste,
    Action::ToggleRipple,
    Action::ZoomIn,
    Action::ZoomOut,
    Action::CutRange,
    Action::CutRangeAndPack,
];

impl From<CommandId> for Action {
    fn from(command: CommandId) -> Self {
        match command {
            CommandId::Unspecified => Self::NewProject,
            CommandId::NewProject => Self::NewProject,
            CommandId::OpenProject => Self::OpenProject,
            CommandId::SaveProject => Self::SaveProject,
            CommandId::SaveProjectAs => Self::SaveProjectAs,
            CommandId::ExportMedia => Self::ExportMedia,
            CommandId::Quit => Self::Quit,
            CommandId::Undo => Self::Undo,
            CommandId::Redo => Self::Redo,
            CommandId::TogglePlay => Self::TogglePlay,
            CommandId::StepFrameFwd => Self::StepFrameFwd,
            CommandId::StepFrameBack => Self::StepFrameBack,
            CommandId::SeekHome => Self::SeekHome,
            CommandId::SeekEnd => Self::SeekEnd,
            CommandId::ShowTimeline => Self::ShowTimeline,
            CommandId::ShowProperties => Self::ShowProperties,
            CommandId::ShowPreview => Self::ShowPreview,
            CommandId::ShowSystemSettings => Self::ShowSystemSettings,
            CommandId::ShowProjectSettings => Self::ShowProjectSettings,
            CommandId::ShowSceneSettings => Self::ShowSceneSettings,
            CommandId::ShowKeybindings => Self::ShowKeybindings,
            CommandId::NextProjectTab => Self::NextProjectTab,
            CommandId::PrevProjectTab => Self::PrevProjectTab,
            CommandId::CloseProjectTab => Self::CloseProjectTab,
            CommandId::NewScene => Self::NewScene,
            CommandId::CloseScene => Self::CloseScene,
            CommandId::NextScene => Self::NextScene,
            CommandId::PrevScene => Self::PrevScene,
            CommandId::DeleteSelected => Self::DeleteSelected,
            CommandId::SplitAtPlayhead => Self::SplitAtPlayhead,
            CommandId::Duplicate => Self::Duplicate,
            CommandId::Cut => Self::Cut,
            CommandId::Copy => Self::Copy,
            CommandId::Paste => Self::Paste,
            CommandId::ToggleRipple => Self::ToggleRipple,
            CommandId::ZoomIn => Self::ZoomIn,
            CommandId::ZoomOut => Self::ZoomOut,
            CommandId::CutRange => Self::CutRange,
            CommandId::CutRangeAndPack => Self::CutRangeAndPack,
        }
    }
}

impl Action {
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

    /// 対応するCommandIdを返す。
    #[must_use]
    pub const fn command_id(self) -> CommandId {
        match self {
            Self::NewProject => CommandId::NewProject,
            Self::OpenProject => CommandId::OpenProject,
            Self::SaveProject => CommandId::SaveProject,
            Self::SaveProjectAs => CommandId::SaveProjectAs,
            Self::ExportMedia => CommandId::ExportMedia,
            Self::Quit => CommandId::Quit,
            Self::Undo => CommandId::Undo,
            Self::Redo => CommandId::Redo,
            Self::TogglePlay => CommandId::TogglePlay,
            Self::StepFrameFwd => CommandId::StepFrameFwd,
            Self::StepFrameBack => CommandId::StepFrameBack,
            Self::SeekHome => CommandId::SeekHome,
            Self::SeekEnd => CommandId::SeekEnd,
            Self::ShowTimeline => CommandId::ShowTimeline,
            Self::ShowProperties => CommandId::ShowProperties,
            Self::ShowPreview => CommandId::ShowPreview,
            Self::ShowSystemSettings => CommandId::ShowSystemSettings,
            Self::ShowProjectSettings => CommandId::ShowProjectSettings,
            Self::ShowSceneSettings => CommandId::ShowSceneSettings,
            Self::ShowKeybindings => CommandId::ShowKeybindings,
            Self::NextProjectTab => CommandId::NextProjectTab,
            Self::PrevProjectTab => CommandId::PrevProjectTab,
            Self::CloseProjectTab => CommandId::CloseProjectTab,
            Self::NewScene => CommandId::NewScene,
            Self::CloseScene => CommandId::CloseScene,
            Self::NextScene => CommandId::NextScene,
            Self::PrevScene => CommandId::PrevScene,
            Self::DeleteSelected => CommandId::DeleteSelected,
            Self::SplitAtPlayhead => CommandId::SplitAtPlayhead,
            Self::Duplicate => CommandId::Duplicate,
            Self::Cut => CommandId::Cut,
            Self::Copy => CommandId::Copy,
            Self::Paste => CommandId::Paste,
            Self::ToggleRipple => CommandId::ToggleRipple,
            Self::ZoomIn => CommandId::ZoomIn,
            Self::ZoomOut => CommandId::ZoomOut,
            Self::CutRange => CommandId::CutRange,
            Self::CutRangeAndPack => CommandId::CutRangeAndPack,
        }
    }
}

/// Actionを受けて状態を更新する側。GUI実装・MCP実装がこれを実装する。
pub trait Reducer {
    fn reduce(&mut self, action: Action);
}

/// クロージャをReducerとして使うためのアダプタ。
pub struct FnReducer<F>(pub F);

impl<F: FnMut(Action)> Reducer for FnReducer<F> {
    fn reduce(&mut self, action: Action) {
        (self.0)(action);
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL_ACTIONS, ALL_COMMANDS, Action, CommandId, FnReducer, Reducer};

    #[test]
    fn catalog_has_38_actions() {
        assert_eq!(ALL_COMMANDS.len(), 38);
        assert_eq!(ALL_ACTIONS.len(), 38);
    }

    #[test]
    fn command_action_roundtrip() {
        for command in ALL_COMMANDS {
            assert_eq!(Action::from(*command).command_id(), *command);
        }
    }

    #[test]
    fn fn_reducer_delegates() {
        let mut seen = Vec::new();
        let mut reducer = FnReducer(|action| seen.push(action));
        reducer.reduce(Action::Undo);
        assert_eq!(seen, vec![Action::Undo]);
        let _ = CommandId::Unspecified;
    }
}
