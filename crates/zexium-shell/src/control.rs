//! 値の欄。プロパティとダイアログが同じ部品で値を表示・編集する。

use contixion::icons::IconName;
use contixion::widgets::view::View;

use crate::properties::Param;
use crate::style::{Style, with_alpha};
use crate::surface::{Part, Surface};

/// 欄が編集する値。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    /// オブジェクトの値。`end` は区間の終了値。
    Param {
        param: Param,
        end: bool,
    },
    /// 開いているダイアログの `usize` 番目の欄。
    Field(usize),
    Speed,
    Frame,
    Zoom,
}

/// 欄へ入れる新しい値。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Setting {
    Number(f64),
    Toggle(bool),
    Choice(usize),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NumberSpec {
    pub(crate) value: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) decimals: usize,
}

impl NumberSpec {
    pub(crate) const fn integer(value: i64, min: i64, max: i64) -> Self {
        Self {
            value: value as f64,
            min: min as f64,
            max: max as f64,
            decimals: 0,
        }
    }

    pub(crate) fn text(&self) -> String {
        format!("{:.*}", self.decimals, self.value)
    }

    /// 横へ `dx` px 引いた値。`fine` は 1/10 の感度。
    pub(crate) fn scrubbed(&self, dx: f32, fine: bool) -> f64 {
        let sensitivity = if fine { 2500.0 } else { 250.0 };
        let step = (self.max - self.min).min(2000.0) / sensitivity;
        let unit = 10f64.powi(i32::try_from(self.decimals).unwrap_or(0));
        let value = (self.value + f64::from(dx) * step).clamp(self.min, self.max);
        (value * unit).round() / unit
    }

    fn ratio(&self) -> f32 {
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        ((self.value - self.min) / span).clamp(0.0, 1.0) as f32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Choice {
    pub(crate) options: Vec<String>,
    pub(crate) selected: usize,
}

/// 文字入力中の欄。
pub(crate) struct EditingField<'a> {
    pub(crate) target: Option<&'a Target>,
    pub(crate) view: &'a View,
}

impl EditingField<'_> {
    fn replaces(&self, target: &Target) -> bool {
        self.target == Some(target)
    }
}

/// 描画に共通の材料。
pub(crate) struct Painter<'a> {
    pub(crate) style: Style,
    pub(crate) surface: &'a mut Surface,
    pub(crate) editing: EditingField<'a>,
}

impl Painter<'_> {
    fn input(&self, [w, h]: [f32; 2]) -> View {
        View::clip()
            .size(w, h)
            .with(self.editing.view.clone().width(w))
    }

    /// 数値欄。横ドラッグで増減し、クリックで文字入力になる。
    pub(crate) fn number(
        &mut self,
        target: Target,
        spec: NumberSpec,
        size @ [w, h]: [f32; 2],
    ) -> View {
        if self.editing.replaces(&target) {
            return self.input(size);
        }
        let style = self.style;
        let text = style.centered(spec.text(), size, style.text());
        let bar = View::boxed()
            .size(w * spec.ratio(), h)
            .fill(with_alpha(style.accent(), 0.35))
            .radius(3.0);
        View::boxed()
            .size(w, h)
            .fill(style.base())
            .radius(3.0)
            .with(bar)
            .with(text)
            .target(self.surface.tag(Part::Number { target, spec }))
    }

    pub(crate) fn text(&mut self, target: Target, value: String, size: [f32; 2]) -> View {
        if self.editing.replaces(&target) {
            return self.input(size);
        }
        let style = self.style;
        style
            .cell(value.clone(), size, style.text())
            .fill(style.base())
            .radius(3.0)
            .target(self.surface.tag(Part::Text { target, value }))
    }

    pub(crate) fn choice(&mut self, target: Target, choice: Choice, [w, h]: [f32; 2]) -> View {
        let style = self.style;
        let label = choice
            .options
            .get(choice.selected)
            .cloned()
            .unwrap_or_default();
        View::row()
            .size(w, h)
            .align_center()
            .fill(style.raised())
            .radius(3.0)
            .with(style.cell(label, [w - 18.0, h], style.text()))
            .with(View::icon(IconName::ChevronDown, 12.0, style.sub()))
            .target(self.surface.tag(Part::Choice { target, choice }))
    }

    pub(crate) fn toggle(&mut self, target: Target, on: bool, [_, h]: [f32; 2]) -> View {
        let style = self.style;
        let command = crate::command::Command::Set(target, Setting::Toggle(!on));
        let mark = View::row()
            .size(16.0, 16.0)
            .align_center()
            .justify_center()
            .radius(3.0);
        let mark = if on {
            mark.fill(style.accent())
                .with(View::icon(IconName::Checkmark, 12.0, [1.0; 4]))
        } else {
            mark.fill(style.base()).border(1.0, style.hover())
        };
        View::row()
            .size(h, h)
            .align_center()
            .justify_center()
            .with(mark)
            .target(self.surface.button(command))
    }

    /// 文字のボタン。`primary` は強調色。
    pub(crate) fn button(
        &mut self,
        label: impl Into<String>,
        command: crate::command::Command,
        size: [f32; 2],
        primary: bool,
    ) -> View {
        let style = self.style;
        let (fill, text) = if primary {
            (style.accent(), [1.0; 4])
        } else if self.surface.hovers_next() {
            (style.hover(), style.text())
        } else {
            (style.raised(), style.text())
        };
        style
            .centered(label, size, text)
            .fill(fill)
            .radius(4.0)
            .target(self.surface.button(command))
    }

    /// アイコンのボタン。`on` は選択中の表示。
    pub(crate) fn icon(
        &mut self,
        icon: IconName,
        command: crate::command::Command,
        size: [f32; 2],
        on: bool,
    ) -> View {
        let style = self.style;
        let glyph = style.glyph(icon, size, if on { [1.0; 4] } else { style.text() });
        let glyph = if on {
            glyph.fill(style.accent()).radius(4.0)
        } else if self.surface.hovers_next() {
            glyph.fill(style.hover()).radius(4.0)
        } else {
            glyph
        };
        glyph.target(self.surface.button(command))
    }

    pub(crate) fn caption(&self, text: impl Into<String>, size: [f32; 2]) -> View {
        self.style.cell(text, size, self.style.sub())
    }
}

#[cfg(test)]
mod tests {
    use super::NumberSpec;

    #[test]
    fn scrub_rounds_to_the_shown_digits_and_stays_in_range() {
        let spec = NumberSpec {
            value: 0.5,
            min: 0.0,
            max: 1.0,
            decimals: 2,
        };
        assert_eq!(spec.scrubbed(10.0, false), 0.54);
        assert_eq!(spec.scrubbed(1000.0, false), 1.0);
        assert_eq!(spec.scrubbed(-1000.0, false), 0.0);
        assert_eq!(NumberSpec::integer(5, 0, 1000).scrubbed(1.0, true), 5.0);
    }
}
