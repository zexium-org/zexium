//! タイムライン構造操作のAction。UIはこれを生成するのみで、
//! 実際の状態変更はReducer側（現行はTimelineWindowのdispatch）が行う。
//! MCPからも同じ形で送れるよう、引数は全て所有値でSerialize可能。

use serde::{Deserialize, Serialize};

/// タイムライン構造操作。引数はフレーム・レイヤー・オブジェクトid等の所有値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimelineAction {
    /// オブジェクト追加（kindはレジストリ添字）。
    AddObject { frame: i32, layer: i32, kind: i32 },
    /// メディアファイルを種別判定してオブジェクトとして追加。
    AddMedia {
        frame: i32,
        layer: i32,
        path: String,
    },
    /// オブジェクト移動。ripple時は後続も連動する。
    MoveObject {
        id: usize,
        start_frame: i32,
        layer: i32,
        ripple: bool,
    },
    /// トリム（開始・終了フレーム変更）。ripple時は後続も連動する。
    TrimObject {
        id: usize,
        start_frame: i32,
        end_frame: i32,
        ripple: bool,
    },
    /// 範囲削除。pack時は後続を詰める。
    DeleteRange { start: i32, end: i32, pack: bool },
    /// 対象を左へ詰める。
    PackLeft { ids: Vec<usize> },
    /// 切り取って後続を詰める。
    CutAndPack { ids: Vec<usize> },
    /// 範囲外を切り落として抽出する。
    ExtractSelection { ids: Vec<usize>, range: (i32, i32) },
    /// レイヤー表示切替。
    ToggleLayerVisible { layer: i32 },
    /// レイヤーロック切替。
    ToggleLayerLocked { layer: i32 },
    /// 選択レイヤー変更。
    SelectLayer { layer: i32 },
    /// キーフレーム移動。
    MoveKeyframe {
        id: i32,
        old_frame: i32,
        new_frame: i32,
    },
    /// オブジェクト選択。additive時は既存選択へ追加する。
    SelectObject { id: i32, additive: bool },
    /// オブジェクト選択のトグル。
    ToggleObjectSelection { id: i32 },
    /// 選択解除。
    ClearSelection,
    /// 範囲選択の変更（Noneで解除）。
    SetSelectionRange { range: Option<(i32, i32)> },
    /// シーン切替。
    SwitchScene { id: i32 },
    /// シーンを閉じる。
    CloseScene { id: i32 },
}

/// 全TimelineAction種別名（18件）。操作カタログの網羅性確認に使う。
pub const ALL_TIMELINE_ACTION_KINDS: &[&str] = &[
    "AddObject",
    "AddMedia",
    "MoveObject",
    "TrimObject",
    "DeleteRange",
    "PackLeft",
    "CutAndPack",
    "ExtractSelection",
    "ToggleLayerVisible",
    "ToggleLayerLocked",
    "SelectLayer",
    "MoveKeyframe",
    "SelectObject",
    "ToggleObjectSelection",
    "ClearSelection",
    "SetSelectionRange",
    "SwitchScene",
    "CloseScene",
];

impl TimelineAction {
    /// 種別名を返す。
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::AddObject { .. } => "AddObject",
            Self::AddMedia { .. } => "AddMedia",
            Self::MoveObject { .. } => "MoveObject",
            Self::TrimObject { .. } => "TrimObject",
            Self::DeleteRange { .. } => "DeleteRange",
            Self::PackLeft { .. } => "PackLeft",
            Self::CutAndPack { .. } => "CutAndPack",
            Self::ExtractSelection { .. } => "ExtractSelection",
            Self::ToggleLayerVisible { .. } => "ToggleLayerVisible",
            Self::ToggleLayerLocked { .. } => "ToggleLayerLocked",
            Self::SelectLayer { .. } => "SelectLayer",
            Self::MoveKeyframe { .. } => "MoveKeyframe",
            Self::SelectObject { .. } => "SelectObject",
            Self::ToggleObjectSelection { .. } => "ToggleObjectSelection",
            Self::ClearSelection => "ClearSelection",
            Self::SetSelectionRange { .. } => "SetSelectionRange",
            Self::SwitchScene { .. } => "SwitchScene",
            Self::CloseScene { .. } => "CloseScene",
        }
    }

    /// 構造変更（履歴スナップショット対象）かどうか。
    #[must_use]
    pub const fn is_structural(&self) -> bool {
        matches!(
            self,
            Self::AddObject { .. }
                | Self::AddMedia { .. }
                | Self::MoveObject { .. }
                | Self::TrimObject { .. }
                | Self::DeleteRange { .. }
                | Self::PackLeft { .. }
                | Self::CutAndPack { .. }
                | Self::ExtractSelection { .. }
                | Self::MoveKeyframe { .. }
                | Self::CloseScene { .. }
        )
    }
}

/// TimelineActionを受けて状態を更新する側。
pub trait TimelineReducer {
    fn reduce_timeline(&mut self, action: TimelineAction);
}

/// クロージャをTimelineReducerとして使うためのアダプタ。
pub struct FnTimelineReducer<F>(pub F);

impl<F: FnMut(TimelineAction)> TimelineReducer for FnTimelineReducer<F> {
    fn reduce_timeline(&mut self, action: TimelineAction) {
        (self.0)(action);
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL_TIMELINE_ACTION_KINDS, FnTimelineReducer, TimelineAction, TimelineReducer};

    fn samples() -> Vec<TimelineAction> {
        vec![
            TimelineAction::AddObject {
                frame: 10,
                layer: 1,
                kind: 2,
            },
            TimelineAction::AddMedia {
                frame: 0,
                layer: 0,
                path: "clip.mp4".into(),
            },
            TimelineAction::MoveObject {
                id: 3,
                start_frame: 20,
                layer: 0,
                ripple: true,
            },
            TimelineAction::TrimObject {
                id: 3,
                start_frame: 20,
                end_frame: 50,
                ripple: false,
            },
            TimelineAction::DeleteRange {
                start: 0,
                end: 30,
                pack: true,
            },
            TimelineAction::PackLeft { ids: vec![1, 2] },
            TimelineAction::CutAndPack { ids: vec![1] },
            TimelineAction::ExtractSelection {
                ids: vec![1],
                range: (5, 25),
            },
            TimelineAction::ToggleLayerVisible { layer: 0 },
            TimelineAction::ToggleLayerLocked { layer: 1 },
            TimelineAction::SelectLayer { layer: 2 },
            TimelineAction::MoveKeyframe {
                id: 3,
                old_frame: 10,
                new_frame: 15,
            },
            TimelineAction::SelectObject {
                id: 3,
                additive: true,
            },
            TimelineAction::ToggleObjectSelection { id: 3 },
            TimelineAction::ClearSelection,
            TimelineAction::SetSelectionRange {
                range: Some((0, 10)),
            },
            TimelineAction::SwitchScene { id: 1 },
            TimelineAction::CloseScene { id: 1 },
        ]
    }

    #[test]
    fn catalog_covers_all_kinds() {
        let kinds: Vec<&str> = samples().iter().map(TimelineAction::kind).collect();
        assert_eq!(kinds, ALL_TIMELINE_ACTION_KINDS);
    }

    #[test]
    fn serde_roundtrip() {
        for action in samples() {
            let json = serde_json::to_string(&action).unwrap();
            let back: TimelineAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
    }

    #[test]
    fn structural_classification() {
        assert!(samples()[0].is_structural());
        assert!(!TimelineAction::ClearSelection.is_structural());
        assert!(!TimelineAction::ToggleLayerVisible { layer: 0 }.is_structural());
    }

    #[test]
    fn fn_reducer_delegates() {
        let mut seen = Vec::new();
        let mut reducer = FnTimelineReducer(|action| seen.push(action));
        reducer.reduce_timeline(TimelineAction::ClearSelection);
        assert_eq!(seen, vec![TimelineAction::ClearSelection]);
    }
}
