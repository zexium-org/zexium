//! 描画面の項目と、押下が指すものの対応表。

use contixion::widget::WidgetId;
use zexium_actions::TrackRef;

use crate::app::Slot;
use crate::control::Target;
use crate::properties::Param;

/// 描画面の項目が表すもの。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    Text {
        target: Target,
        value: String,
    },
    /// 選択していない複数行の欄。
    Area(Param),
    /// 背面への操作を止める面。
    Backdrop,
    DialogBody,
    Preview,
    /// 曲線の編集画面のグラフ。
    CurveGraph,
    Ruler,
    Grid,
    Layer(i32),
    Clip(usize),
    ClipEdge {
        id: usize,
        end: bool,
    },
    TimelineBar(Axis),
    /// 区切った区画の内容のない位置。
    Pane,
    PropertiesBody,
    /// 中間点の帯。矩形は `[x, 幅]`。
    Track {
        target: TrackRef,
        span: (i32, i32),
        bar: [f32; 2],
    },
    Key {
        target: TrackRef,
        span: (i32, i32),
        bar: [f32; 2],
        frame: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    Horizontal,
    Vertical,
}

/// 直前に描いた画面の項目の表。描画のたびに作り直す。
#[derive(Default)]
pub(crate) struct Surface {
    parts: Vec<Part>,
}

impl Surface {
    /// `part` を登録し、`View::target` の `tag` を返す。
    pub(crate) fn tag(&mut self, part: Part) -> u32 {
        self.parts.push(part);
        WidgetId::new(Slot::Surface, Some(self.parts.len() - 1)).tag()
    }

    pub(crate) fn part(&self, item: Option<usize>) -> Option<&Part> {
        self.parts.get(item?)
    }
}
