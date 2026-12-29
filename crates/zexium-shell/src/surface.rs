//! 描画面の項目と、押下が指すものの対応表。

use contixion::widget::WidgetId;
use zexium_actions::TrackRef;

use crate::app::Slot;
use crate::command::Command;
use crate::control::{Choice, NumberSpec, Target};

/// 描画面の項目が表すもの。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    /// 解放で実行するボタン。`secondary` は右クリックで開くメニュー。
    Button {
        command: Command,
        secondary: Option<Command>,
    },
    Number {
        target: Target,
        spec: NumberSpec,
    },
    Text {
        target: Target,
        value: String,
    },
    Choice {
        target: Target,
        choice: Choice,
    },
    /// 背面への操作を止める面。
    Backdrop,
    DialogBody,
    Preview,
    SeekBar,
    Ruler,
    Grid,
    Layer(i32),
    Clip(usize),
    ClipEdge {
        id: usize,
        end: bool,
    },
    TimelineBar(Axis),
    SplitTimeline,
    SplitProperties,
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
    /// 直前の画面でポインタが指していた項目。
    hot: Option<usize>,
}

impl Surface {
    pub(crate) const fn hovering(hot: Option<usize>) -> Self {
        Self {
            parts: Vec::new(),
            hot,
        }
    }

    /// 次に登録する項目をポインタが指しているか。
    pub(crate) fn hovers_next(&self) -> bool {
        self.hot == Some(self.parts.len())
    }

    /// `part` を登録し、`View::target` の `tag` を返す。
    pub(crate) fn tag(&mut self, part: Part) -> u32 {
        self.parts.push(part);
        WidgetId::new(Slot::Surface, Some(self.parts.len() - 1)).tag()
    }

    pub(crate) fn button(&mut self, command: Command) -> u32 {
        self.tag(Part::Button {
            command,
            secondary: None,
        })
    }

    pub(crate) fn part(&self, item: Option<usize>) -> Option<&Part> {
        self.parts.get(item?)
    }
}
