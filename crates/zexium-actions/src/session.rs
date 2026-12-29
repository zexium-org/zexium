//! セッション操作のAction（タブ／クリップボード／書き出しキュー）。

use serde::{Deserialize, Serialize};

/// 書き出しコーデック。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportCodecKind {
    H264,
    H265,
}

/// 書き出しバックエンド。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncoderBackendKind {
    Auto,
    GpuVideo,
    Gstreamer,
}

/// セッション操作。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SessionAction {
    /// プロジェクトタブ切替（添字指定）。
    SwitchProjectTab { index: usize },
    /// プロジェクトタブ相対切替（+1/-1）。
    SwitchProjectTabRelative { delta: i32 },
    /// プロジェクトタブを閉じる（確認済み前提）。
    CloseProjectTab { index: usize },
    /// 保存済みプロジェクトを開く。開いていれば切替のみ。
    OpenProject { dir: String },
    /// アクティブプロジェクトを別名で新規ディレクトリへ保存。
    SaveProjectAs { name: String },
    /// クリップボードへオブジェクト群を格納（docはObjectDoc schemaの16進文字列）。
    SetClipboard { docs_json: Vec<String> },
    /// クリップボードを空にする。
    ClearClipboard,
    /// 書き出しジョブをキューへ追加。
    EnqueueExport {
        output_path: String,
        codec: ExportCodecKind,
        backend: EncoderBackendKind,
        average_bitrate: u32,
        max_bitrate: u32,
        start_frame: i32,
        end_frame: i32,
    },
    /// 以後の編集を`EndEditGroup`まで1件の履歴にまとめる。
    BeginEditGroup,
    /// 編集のまとまりを終える。
    EndEditGroup,
    /// 再生速度の変更（100で等速）。
    SetPlaybackSpeed { percent: i32 },
    /// 実行中書き出しをキャンセル。
    CancelExport,
}

/// 全SessionAction種別名（12件）。
pub const ALL_SESSION_ACTION_KINDS: &[&str] = &[
    "SwitchProjectTab",
    "SwitchProjectTabRelative",
    "CloseProjectTab",
    "OpenProject",
    "SaveProjectAs",
    "SetClipboard",
    "ClearClipboard",
    "EnqueueExport",
    "BeginEditGroup",
    "EndEditGroup",
    "SetPlaybackSpeed",
    "CancelExport",
];

impl SessionAction {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::SwitchProjectTab { .. } => "SwitchProjectTab",
            Self::SwitchProjectTabRelative { .. } => "SwitchProjectTabRelative",
            Self::CloseProjectTab { .. } => "CloseProjectTab",
            Self::OpenProject { .. } => "OpenProject",
            Self::SaveProjectAs { .. } => "SaveProjectAs",
            Self::SetClipboard { .. } => "SetClipboard",
            Self::ClearClipboard => "ClearClipboard",
            Self::EnqueueExport { .. } => "EnqueueExport",
            Self::BeginEditGroup => "BeginEditGroup",
            Self::EndEditGroup => "EndEditGroup",
            Self::SetPlaybackSpeed { .. } => "SetPlaybackSpeed",
            Self::CancelExport => "CancelExport",
        }
    }
}

pub trait SessionReducer {
    fn reduce_session(&mut self, action: SessionAction);
}

pub struct FnSessionReducer<F>(pub F);

impl<F: FnMut(SessionAction)> SessionReducer for FnSessionReducer<F> {
    fn reduce_session(&mut self, action: SessionAction) {
        (self.0)(action);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ALL_SESSION_ACTION_KINDS, EncoderBackendKind, ExportCodecKind, FnSessionReducer,
        SessionAction, SessionReducer,
    };

    fn samples() -> Vec<SessionAction> {
        vec![
            SessionAction::SwitchProjectTab { index: 1 },
            SessionAction::SwitchProjectTabRelative { delta: -1 },
            SessionAction::CloseProjectTab { index: 0 },
            SessionAction::OpenProject {
                dir: "/tmp/project".into(),
            },
            SessionAction::SaveProjectAs {
                name: "copy".into(),
            },
            SessionAction::SetClipboard {
                docs_json: vec!["{}".into()],
            },
            SessionAction::ClearClipboard,
            SessionAction::EnqueueExport {
                output_path: "/tmp/out.mp4".into(),
                codec: ExportCodecKind::H264,
                backend: EncoderBackendKind::Auto,
                average_bitrate: 8_000_000,
                max_bitrate: 12_000_000,
                start_frame: 0,
                end_frame: 300,
            },
            SessionAction::BeginEditGroup,
            SessionAction::EndEditGroup,
            SessionAction::SetPlaybackSpeed { percent: 150 },
            SessionAction::CancelExport,
        ]
    }

    #[test]
    fn catalog_covers_all_kinds() {
        let kinds: Vec<&str> = samples().iter().map(SessionAction::kind).collect();
        assert_eq!(kinds, ALL_SESSION_ACTION_KINDS);
    }

    #[test]
    fn serde_roundtrip() {
        for action in samples() {
            let json = serde_json::to_string(&action).unwrap();
            let back: SessionAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
    }

    #[test]
    fn fn_reducer_delegates() {
        let mut seen = Vec::new();
        let mut reducer = FnSessionReducer(|action| seen.push(action));
        reducer.reduce_session(SessionAction::CancelExport);
        assert_eq!(seen, vec![SessionAction::CancelExport]);
    }
}
