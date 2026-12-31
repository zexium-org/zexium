use shipyard::EntityId;
use std::collections::HashMap;
use zexium_foundation::components::{BlendMode, ClipMode, MediaSource, ShapeParams, TextContent};
use zexium_foundation::types::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameBufferKind {
    Group,
}

#[derive(Clone, Copy, Debug)]
pub enum ComposeSource {
    NestedScene {
        target_scene: i32,
        local_frame: i32,
    },
    FrameBuffer {
        controller: EntityId,
        kind: FrameBufferKind,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct ClipTargetInfo {
    pub controller: EntityId,
    pub mode: ClipMode,
    pub chroma_hue: f32,
    pub chroma_tolerance: f32,
    pub blend_edge: bool,
}

/// クリップ内の時刻。登場退場・反復系エフェクトが参照する。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipSpan {
    /// クリップ先頭からのフレーム。
    pub local_frame: i32,
    /// クリップのフレーム数。
    pub duration: i32,
}

/// 回転・拡大の基準点。行列は外接矩形の大きさが分かる描画側で確定する。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchor {
    /// 中心を原点、幅と高さを 1 とする割合。
    pub unit: [f32; 2],
    /// 加える画素数。
    pub px: [f32; 2],
    /// 画像の見た目の位置を変えない。
    pub keep_position: bool,
}

impl Anchor {
    /// 大きさ `size`（画素）の外接矩形を持つ `mvp` へ基準点を反映する。
    pub fn apply(&self, mvp: &mut [f32; 16], view_projection: &[f32; 16], size: [f32; 2]) {
        if *self == Self::default() {
            return;
        }
        let [x, y] = [0, 1].map(|axis| {
            let pick = |v: [f32; 2]| v.into_iter().nth(axis).unwrap_or(0.0);
            let offset = f32::mul_add(pick(self.unit), pick(size), pick(self.px));
            (offset, offset / pick(size).max(1.0))
        });
        let keep = f32::from(u8::from(self.keep_position));
        let (columns, translation) = mvp.split_at_mut(12);
        let (column_x, rest) = columns.split_at(4);
        let (view_x, view_rest) = view_projection.split_at(4);
        for ((((moved, &ax), &ay), &px), &py) in translation
            .iter_mut()
            .zip(column_x)
            .zip(rest)
            .zip(view_x)
            .zip(view_rest)
        {
            *moved += f32::mul_add(
                keep,
                f32::mul_add(py, y.0, px * x.0),
                -f32::mul_add(ay, y.1, ax * x.1),
            );
        }
    }
}

/// 遅延描画。`at` より前のエフェクトは `source` の配置の画像へ掛け、
/// `baked` の配置へ写してから残りを掛け、最後に本来の配置へ写す。
#[derive(Clone, Copy, Debug)]
pub struct LazyDraw {
    pub at: usize,
    pub source: [f32; 16],
    pub baked: [f32; 16],
}

#[derive(Clone)]
pub struct ActiveObject {
    pub kind_id: u32,
    pub source_frame: i64,
    pub span: ClipSpan,
    pub clip_instance: u64,
    pub text_content: Option<TextContent>,
    pub shape_params: Option<ShapeParams>,
    pub media_source: Option<MediaSource>,
    pub mvp: [f32; 16],
    pub opacity: f32,
    pub effects: Vec<(String, HashMap<String, Value>)>,
    pub compose_source: Option<ComposeSource>,
    pub layer: i32,
    pub clip_target: Option<ClipTargetInfo>,
    pub zbuffer_depth: Option<f32>,
    pub blend_mode: BlendMode,
    /// 配置エフェクトの基準点と、そのオフセットを世界座標で戻すための行列。
    pub anchor: Anchor,
    pub view_projection: [f32; 16],
    pub lazy: Option<LazyDraw>,
}

pub type CapturedObjects = HashMap<EntityId, Vec<ActiveObject>>;
