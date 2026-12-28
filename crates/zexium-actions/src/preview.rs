//! プレビュー直接操作のAction。ドラッグの連続量はUI側で解決し、
//! 確定値（絶対値）をActionとして送る。MCPからも同じ形で送れる。

use serde::{Deserialize, Serialize};

/// カメラパラメータ（確定値）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraParams {
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub near: f32,
    pub far: f32,
    pub tilt_deg: f32,
    pub fov_deg: f32,
    pub focus_distance: f32,
    pub depth_blur_strength: f32,
}

/// プレビュー直接操作。値は全て確定後の絶対値。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PreviewAction {
    /// オブジェクト群の平行移動確定（id, x, y）。
    MoveObjects { moves: Vec<(usize, f32, f32)> },
    /// 拡縮確定。
    ScaleObject {
        id: usize,
        scale_x: f32,
        scale_y: f32,
    },
    /// Z回転確定（度）。
    RotateObject { id: usize, rot_z: f32 },
    /// 中心座標確定。
    SetCenterOffset {
        id: usize,
        center_x: f32,
        center_y: f32,
    },
    /// カメラ確定（orbit/dolly/pan共通）。
    SetCamera { id: usize, camera: CameraParams },
    /// クリック選択。
    SelectObject { id: usize },
    /// 空白クリックによる選択解除。
    ClearSelection,
}

/// 全PreviewAction種別名（7件）。
pub const ALL_PREVIEW_ACTION_KINDS: &[&str] = &[
    "MoveObjects",
    "ScaleObject",
    "RotateObject",
    "SetCenterOffset",
    "SetCamera",
    "SelectObject",
    "ClearSelection",
];

impl PreviewAction {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::MoveObjects { .. } => "MoveObjects",
            Self::ScaleObject { .. } => "ScaleObject",
            Self::RotateObject { .. } => "RotateObject",
            Self::SetCenterOffset { .. } => "SetCenterOffset",
            Self::SetCamera { .. } => "SetCamera",
            Self::SelectObject { .. } => "SelectObject",
            Self::ClearSelection => "ClearSelection",
        }
    }

    /// 履歴対象（transform/camera変更）かどうか。
    #[must_use]
    pub const fn is_structural(&self) -> bool {
        !matches!(self, Self::SelectObject { .. } | Self::ClearSelection)
    }
}

pub trait PreviewReducer {
    fn reduce_preview(&mut self, action: PreviewAction);
}

pub struct FnPreviewReducer<F>(pub F);

impl<F: FnMut(PreviewAction)> PreviewReducer for FnPreviewReducer<F> {
    fn reduce_preview(&mut self, action: PreviewAction) {
        (self.0)(action);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ALL_PREVIEW_ACTION_KINDS, CameraParams, FnPreviewReducer, PreviewAction, PreviewReducer,
    };

    fn samples() -> Vec<PreviewAction> {
        vec![
            PreviewAction::MoveObjects {
                moves: vec![(1, 10.0, 20.0), (2, 30.0, 40.0)],
            },
            PreviewAction::ScaleObject {
                id: 1,
                scale_x: 1.5,
                scale_y: 1.5,
            },
            PreviewAction::RotateObject { id: 1, rot_z: 45.0 },
            PreviewAction::SetCenterOffset {
                id: 1,
                center_x: 0.5,
                center_y: -0.5,
            },
            PreviewAction::SetCamera {
                id: 2,
                camera: CameraParams {
                    pos: [0.0, 0.0, 1000.0],
                    target: [0.0, 0.0, 0.0],
                    near: 1.0,
                    far: 10000.0,
                    tilt_deg: 0.0,
                    fov_deg: 30.0,
                    focus_distance: 1000.0,
                    depth_blur_strength: 0.0,
                },
            },
            PreviewAction::SelectObject { id: 1 },
            PreviewAction::ClearSelection,
        ]
    }

    #[test]
    fn catalog_covers_all_kinds() {
        let kinds: Vec<&str> = samples().iter().map(PreviewAction::kind).collect();
        assert_eq!(kinds, ALL_PREVIEW_ACTION_KINDS);
    }

    #[test]
    fn serde_roundtrip() {
        for action in samples() {
            let json = serde_json::to_string(&action).unwrap();
            let back: PreviewAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
    }

    #[test]
    fn structural_classification() {
        assert!(samples()[0].is_structural());
        assert!(!PreviewAction::ClearSelection.is_structural());
    }

    #[test]
    fn fn_reducer_delegates() {
        let mut seen = Vec::new();
        let mut reducer = FnPreviewReducer(|action| seen.push(action));
        reducer.reduce_preview(PreviewAction::ClearSelection);
        assert_eq!(seen, vec![PreviewAction::ClearSelection]);
    }
}
