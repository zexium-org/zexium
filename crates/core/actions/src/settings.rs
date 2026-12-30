//! 設定操作のAction（プロジェクト／シーン／システム／ショートカット）。
//! 確定ボタン押下時の全項目を1Actionで送る形に統一する。

use serde::{Deserialize, Serialize};

use crate::{CommandId, ExportSettings};

/// ショートカットのスコープ。数値は永続化形式と対応するため固定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum ShortcutScope {
    Unspecified = 0,
    Global = 1,
    Timeline = 2,
    Properties = 3,
    Preview = 4,
}

/// キー割当。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

/// システム設定値。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SystemSettingValue {
    Bool(bool),
    Int(i32),
    Text(String),
    TextList(Vec<String>),
}

/// 設定操作。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SettingsAction {
    /// プロジェクト設定確定（解像度・fps・音声形式）。
    SetProjectSettings {
        name: String,
        fps: u32,
        width: u32,
        height: u32,
        audio_sample_rate: u32,
        audio_channels: u32,
    },
    /// シーン設定確定。scene_idがNoneなら新規作成して切替。
    SetSceneSettings {
        scene_id: Option<i32>,
        name: String,
        width: u32,
        height: u32,
        fps: u32,
        grid_mode: i32,
        grid_bpm: f32,
        grid_offset: f32,
        grid_interval: i32,
        grid_subdivision: i32,
        enable_snap: bool,
        magnetic_snap_range: i32,
    },
    /// システム設定の単項目変更（keyはSystemSettingsResourceのフィールド名）。
    SetSystemSetting {
        key: String,
        value: SystemSettingValue,
    },
    /// ショートカット割当変更。
    SetKeybinding {
        command: CommandId,
        scope: ShortcutScope,
        binding: KeyBinding,
    },
    /// ショートカットを既定へ戻す。
    ResetKeybinding {
        command: CommandId,
    },
    /// 全ショートカットを既定へ戻す。
    ResetAllKeybindings,
    /// オブジェクト`id`のエフェクト`index`の値を、`name`のプリセットにする。
    SaveEffectPreset {
        id: usize,
        index: usize,
        name: String,
    },
    DeleteEffectPreset {
        effect_id: String,
        name: String,
    },
    /// `curve` は曲線の JSON。
    SaveCurvePreset {
        name: String,
        curve: String,
    },
    DeleteCurvePreset {
        name: String,
    },
    SaveExportPreset {
        name: String,
        settings: ExportSettings,
    },
    DeleteExportPreset {
        name: String,
    },
}

/// 全SettingsAction種別名（12件）。
pub const ALL_SETTINGS_ACTION_KINDS: &[&str] = &[
    "SetProjectSettings",
    "SetSceneSettings",
    "SetSystemSetting",
    "SetKeybinding",
    "ResetKeybinding",
    "ResetAllKeybindings",
    "SaveEffectPreset",
    "DeleteEffectPreset",
    "SaveCurvePreset",
    "DeleteCurvePreset",
    "SaveExportPreset",
    "DeleteExportPreset",
];

impl SettingsAction {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::SetProjectSettings { .. } => "SetProjectSettings",
            Self::SetSceneSettings { .. } => "SetSceneSettings",
            Self::SetSystemSetting { .. } => "SetSystemSetting",
            Self::SetKeybinding { .. } => "SetKeybinding",
            Self::ResetKeybinding { .. } => "ResetKeybinding",
            Self::ResetAllKeybindings => "ResetAllKeybindings",
            Self::SaveEffectPreset { .. } => "SaveEffectPreset",
            Self::DeleteEffectPreset { .. } => "DeleteEffectPreset",
            Self::SaveCurvePreset { .. } => "SaveCurvePreset",
            Self::DeleteCurvePreset { .. } => "DeleteCurvePreset",
            Self::SaveExportPreset { .. } => "SaveExportPreset",
            Self::DeleteExportPreset { .. } => "DeleteExportPreset",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ALL_SETTINGS_ACTION_KINDS, KeyBinding, SettingsAction, ShortcutScope, SystemSettingValue,
    };
    use crate::{CommandId, EncoderBackendKind, ExportCodecKind, ExportSettings};

    fn samples() -> Vec<SettingsAction> {
        vec![
            SettingsAction::SetProjectSettings {
                name: "proj".into(),
                fps: 30,
                width: 1920,
                height: 1080,
                audio_sample_rate: 48000,
                audio_channels: 2,
            },
            SettingsAction::SetSceneSettings {
                scene_id: None,
                name: "Scene 2".into(),
                width: 1280,
                height: 720,
                fps: 24,
                grid_mode: 0,
                grid_bpm: 120.0,
                grid_offset: 0.0,
                grid_interval: 4,
                grid_subdivision: 1,
                enable_snap: true,
                magnetic_snap_range: 10,
            },
            SettingsAction::SetSystemSetting {
                key: "autosave_enabled".into(),
                value: SystemSettingValue::Bool(true),
            },
            SettingsAction::SetKeybinding {
                command: CommandId::Undo,
                scope: ShortcutScope::Global,
                binding: KeyBinding {
                    ctrl: true,
                    shift: false,
                    alt: false,
                    key: "z".into(),
                },
            },
            SettingsAction::ResetKeybinding {
                command: CommandId::Undo,
            },
            SettingsAction::ResetAllKeybindings,
            SettingsAction::SaveEffectPreset {
                id: 1,
                index: 0,
                name: "a".into(),
            },
            SettingsAction::DeleteEffectPreset {
                effect_id: "e".into(),
                name: "a".into(),
            },
            SettingsAction::SaveCurvePreset {
                name: "a".into(),
                curve: "{}".into(),
            },
            SettingsAction::DeleteCurvePreset { name: "a".into() },
            SettingsAction::SaveExportPreset {
                name: "a".into(),
                settings: ExportSettings {
                    codec: ExportCodecKind::H264,
                    backend: EncoderBackendKind::Auto,
                    average_bitrate: 1,
                    max_bitrate: 2,
                },
            },
            SettingsAction::DeleteExportPreset { name: "a".into() },
        ]
    }

    #[test]
    fn catalog_covers_all_kinds() {
        let kinds: Vec<&str> = samples().iter().map(SettingsAction::kind).collect();
        assert_eq!(kinds, ALL_SETTINGS_ACTION_KINDS);
    }

    #[test]
    fn serde_roundtrip() {
        for action in samples() {
            let json = serde_json::to_string(&action).unwrap();
            let back: SettingsAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
    }
}
