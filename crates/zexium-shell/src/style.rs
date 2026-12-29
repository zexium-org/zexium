//! 配色と、寸法を固定した小さな部品。

use contixion::icons::IconName;
use contixion::tokens::{Scale, Theme};
use contixion::widgets::view::{self, View};

pub(crate) type Color = [f32; 4];
/// `[x, y, 幅, 高さ]`（論理 px）。
pub(crate) type Rect = [f32; 4];

pub(crate) const LABEL_SIZE: f32 = 12.0;
pub(crate) const ERROR: Color = [0.93, 0.35, 0.35, 1.0];

#[derive(Clone, Copy)]
pub(crate) struct Style {
    pub(crate) theme: Theme,
    pub(crate) scale: Scale,
}

impl Style {
    fn gray(self, step: u32) -> Color {
        view::gray(step, self.theme, self.scale)
    }

    /// 最も奥の面。
    pub(crate) fn base(self) -> Color {
        self.gray(50)
    }

    pub(crate) fn panel(self) -> Color {
        self.gray(100)
    }

    pub(crate) fn raised(self) -> Color {
        self.gray(200)
    }

    pub(crate) fn line(self) -> Color {
        self.gray(300)
    }

    pub(crate) fn hover(self) -> Color {
        self.gray(400)
    }

    pub(crate) fn text(self) -> Color {
        view::content_color(self.theme, self.scale, false)
    }

    pub(crate) fn sub(self) -> Color {
        view::subdued_color(self.theme, self.scale)
    }

    pub(crate) fn accent(self) -> Color {
        view::accent_color(self.theme, self.scale)
    }

    pub(crate) fn label(self, text: impl Into<String>, size: f32, color: Color) -> View {
        View::text(text, size, 400.0, color)
    }

    /// `w` × `h` に左揃えで収める文字。はみ出しは切り取る。
    pub(crate) fn cell(self, text: impl Into<String>, [w, h]: [f32; 2], color: Color) -> View {
        View::clip().size(w.max(0.0), h).with(
            View::row()
                .height(h)
                .pad_x(6.0)
                .align_center()
                .with(self.label(text, LABEL_SIZE, color)),
        )
    }

    /// `w` × `h` の中央に置く文字。
    pub(crate) fn centered(self, text: impl Into<String>, [w, h]: [f32; 2], color: Color) -> View {
        View::clip().size(w, h).with(
            View::row()
                .size(w, h)
                .align_center()
                .justify_center()
                .with(self.label(text, LABEL_SIZE, color)),
        )
    }

    /// `w` × `h` の中央に置くアイコン。
    pub(crate) fn glyph(self, icon: IconName, [w, h]: [f32; 2], color: Color) -> View {
        View::row()
            .size(w, h)
            .align_center()
            .justify_center()
            .with(View::icon(icon, 16.0, color))
    }
}

pub(crate) const fn with_alpha([r, g, b, _]: Color, alpha: f32) -> Color {
    [r, g, b, alpha]
}

pub(crate) fn darker([r, g, b, a]: Color, factor: f32) -> Color {
    [r / factor, g / factor, b / factor, a]
}

pub(crate) fn contains([x, y, w, h]: Rect, [px, py]: [f32; 2]) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}
