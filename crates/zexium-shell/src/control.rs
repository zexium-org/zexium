//! 値の欄。プロパティとダイアログが同じ部品で値を表示・編集する。

use contixion::core::Reducer;
use contixion::icons::IconName;
use contixion::widgets::view::View;
use contixion::widgets::{
    ActionButtonState, ButtonSize, ButtonState, ButtonTreatment, ButtonVariant, CheckboxState,
    ColorAreaState, ColorSliderState, Disclosure, DisclosureAction, DisclosureState, MenuItemData,
    NumberFieldState, PickerState, SwatchSize, SwatchState, TextFieldState,
};
use contixion::widgets_core::Size;

use crate::app::Slot;
use crate::color::Hsv;
use crate::command::Command;
use crate::properties::Param;
use crate::style::{Style, with_alpha};
use crate::surface::{Part, Surface};
use crate::widgets::{ColorDrag, Widgets};

/// contixion の色相の帯の長さ。
const HUE_LENGTH: f32 = 192.0;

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
    Color([f32; 4]),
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

    /// 横ドラッグ 1 px あたりの増減。
    fn rate(&self, fine: bool) -> f64 {
        let pixels = if fine { 2500.0 } else { 250.0 };
        (self.max - self.min).min(2000.0) / pixels
    }

    /// 表示する桁へ丸めた値。
    pub(crate) fn rounded(&self, value: f64) -> f64 {
        let unit = 10f64.powi(i32::try_from(self.decimals).unwrap_or(0));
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
    pub(crate) widgets: &'a mut Widgets,
    /// 数値欄の感度を下げる。
    pub(crate) fine: bool,
    pub(crate) editing: EditingField<'a>,
}

impl Painter<'_> {
    fn input(&self, [w, h]: [f32; 2]) -> View {
        View::clip()
            .size(w, h)
            .with(self.editing.view.clone().min_width(w).width(w))
    }

    /// 数値欄。横ドラッグで増減し、クリックで文字入力になる。`Shift` は 1/10 の感度。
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
        let rate = spec.rate(self.fine);
        let level = View::boxed()
            .size(w * spec.ratio(), h)
            .fill(with_alpha(style.accent(), 0.3))
            .radius(3.0);
        self.widgets.numbers.place(
            Slot::Numbers,
            (target, spec.clone()),
            || {
                NumberFieldState::new(None)
                    .with_hidden_stepper(true)
                    .with_size(Size::S)
            },
            |field| {
                field.precision = Some(spec.decimals);
                field.scrub_rate = rate;
                field.min = Some(spec.min);
                field.max = Some(spec.max);
                if !field.is_scrubbing() {
                    field.set_value(Some(spec.value));
                }
                View::boxed()
                    .size(w, h)
                    .with(
                        field
                            .view(style.theme, style.scale)
                            .min_width(w)
                            .width(w)
                            .height(h),
                    )
                    .with(level)
            },
        )
    }

    pub(crate) fn text(&mut self, target: Target, value: String, size: [f32; 2]) -> View {
        if self.editing.replaces(&target) {
            return self.input(size);
        }
        let style = self.style;
        let [w, h] = size;
        let field = TextFieldState::new(value.clone())
            .view(style.theme, style.scale)
            .min_width(w)
            .width(w)
            .height(h);
        View::clip()
            .size(w, h)
            .with(field)
            .target(self.surface.tag(Part::Text { target, value }))
    }

    pub(crate) fn choice(&mut self, target: Target, choice: Choice, [w, h]: [f32; 2]) -> View {
        let style = self.style;
        let options = choice.options.clone();
        let selected = choice.selected;
        self.widgets.choices.place(
            Slot::Choices,
            (target, choice),
            PickerState::new,
            |picker| {
                if !picker.open {
                    picker.items = options.iter().map(MenuItemData::new).collect();
                    picker.value = options.get(selected).cloned();
                }
                picker
                    .field_view(style.theme, style.scale)
                    .min_width(w)
                    .width(w)
                    .height(h)
            },
        )
    }

    pub(crate) fn toggle(&mut self, target: Target, on: bool, [_, h]: [f32; 2]) -> View {
        let style = self.style;
        let command = Command::Set(target, Setting::Toggle(!on));
        let mark = self.widgets.checks.place(
            Slot::Checks,
            command,
            || CheckboxState::new(""),
            |checkbox| {
                checkbox.options.is_selected = on;
                checkbox.view(style.theme, style.scale)
            },
        );
        View::row().height(h).align_center().with(mark)
    }

    /// 文字のボタン。`primary` は強調色。
    pub(crate) fn button(
        &mut self,
        label: impl Into<String>,
        command: Command,
        [w, h]: [f32; 2],
        primary: bool,
    ) -> View {
        let style = self.style;
        self.widgets.buttons.place(
            Slot::Buttons,
            command,
            || ButtonState::new("").with_size(ButtonSize::S),
            |button| {
                button.label = label.into();
                button.options.variant = if primary {
                    ButtonVariant::Accent
                } else {
                    ButtonVariant::Secondary
                };
                button.options.style = if primary {
                    ButtonTreatment::Fill
                } else {
                    ButtonTreatment::Outline
                };
                button.view(style.theme, style.scale).width(w).height(h)
            },
        )
    }

    /// アイコンのボタン。`on` は選択中の表示。
    pub(crate) fn icon(
        &mut self,
        icon: IconName,
        command: Command,
        [w, h]: [f32; 2],
        on: bool,
    ) -> View {
        let style = self.style;
        self.widgets
            .actions
            .place(Slot::Actions, command, ActionButtonState::new, |button| {
                button.options.icon = Some(icon);
                button.options.is_quiet = !on;
                button.options.is_selected = on;
                button.view(style.theme, style.scale).width(w).height(h)
            })
    }

    /// 開閉の見出し。解放で `section` を切り替える。
    pub(crate) fn disclosure(
        &mut self,
        section: String,
        title: String,
        open: bool,
        color: [f32; 4],
    ) -> View {
        let style = self.style;
        self.widgets.headers.place(
            Slot::Headers,
            Command::ToggleSection(section),
            || DisclosureState::new("", ""),
            |header| {
                header.title = title;
                header.size = Size::S;
                header.color = Some(color);
                let action = if open {
                    DisclosureAction::Open
                } else {
                    DisclosureAction::Close
                };
                // 開閉の状態は描画のたびに呼び出し側の値へ揃え、戻る副作用は無い。
                let _ = Disclosure.reduce(header, action);
                header.view(style.theme, style.scale)
            },
        )
    }

    /// 色の見本。解放で `command`。
    pub(crate) fn swatch(&mut self, color: [f32; 4], command: Command, [w, h]: [f32; 2]) -> View {
        let style = self.style;
        self.widgets.swatches.place(
            Slot::Swatches,
            command,
            || SwatchState::new(color),
            |swatch| {
                swatch.color = color;
                View::row().size(w, h).align_center().justify_center().with(
                    swatch
                        .clone()
                        .with_size(SwatchSize::S)
                        .view(style.theme, style.scale),
                )
            },
        )
    }

    /// 彩度と明度の面。横が彩度、縦が明度。
    pub(crate) fn color_area(&mut self, drag: ColorDrag) -> View {
        let style = self.style;
        let Hsv { h, s, v } = drag.hsv;
        self.widgets
            .areas
            .place(Slot::ColorAreas, drag, ColorAreaState::new, |area| {
                area.set_coordinates(s, v);
                area.view_with_hue(style.theme, style.scale, h)
            })
    }

    /// 色相の帯。
    pub(crate) fn hue_slider(&mut self, drag: ColorDrag) -> View {
        let style = self.style;
        let hue = drag.hsv.h / 360.0;
        self.widgets
            .hues
            .place(Slot::Hues, drag, ColorSliderState::new, |slider| {
                slider.set_value(hue);
                let height = slider.track_width(style.scale);
                View::boxed()
                    .size(HUE_LENGTH, height)
                    .with(slider.view(style.theme, style.scale))
            })
    }

    pub(crate) fn caption(&self, text: impl Into<String>, size: [f32; 2]) -> View {
        self.style.cell(text, size, self.style.sub())
    }
}

#[cfg(test)]
mod tests {
    use super::NumberSpec;

    #[test]
    fn rate_covers_the_range_and_values_round_to_the_shown_digits() {
        let spec = NumberSpec {
            value: 0.5,
            min: 0.0,
            max: 1.0,
            decimals: 2,
        };
        assert_eq!(spec.rate(false), 0.004);
        assert_eq!(spec.rate(true), 0.0004);
        assert_eq!(spec.rounded(0.5449), 0.54);
    }
}
