//! 値の欄。プロパティとダイアログが同じ部品で値を表示・編集する。

use std::ops::Range;
use zexium_foundation::num;

use contixion::core::Reducer;
use contixion::icons::IconName;
use contixion::widgets::view::View;
use contixion::widgets::{
    ActionButtonState, ButtonSize, ButtonState, ButtonTreatment, ButtonVariant, CheckboxState,
    ColorAreaState, ColorSliderState, Disclosure, DisclosureAction, DisclosureState, MenuItemData,
    NumberFieldState, PickerState, SwatchSize, SwatchState, TextAreaState, TextFieldState,
};
use contixion::widgets_core::Size;

use crate::app::Slot;
use crate::color::Hsv;
use crate::command::{Command, Pick};
use crate::properties::Param;
use crate::style::{Style, with_alpha};
use crate::surface::{Part, Surface};
use crate::widgets::{ColorDrag, Widgets};
use zexium_easing_standard::Side;

/// contixion の色相の帯の長さ。
const HUE_LENGTH: f32 = 192.0;

/// 欄が編集する値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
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
    Curve(CurveField),
}

/// 曲線の編集画面の欄。`usize` の軸は 0 が横、1 が縦。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveField {
    At(usize),
    Handle(Side, usize),
    Joint,
    Shape,
    /// 関数の名前。`FAMILIES` と `WAYS` の組の番号。
    ShapeName,
    ShapeParam(&'static str),
    ApplyMode,
    AddModifier,
    ModifierEnabled(usize),
    ModifierParam(usize, &'static str),
    Preset,
    PresetName,
}

/// 欄へ入れる新しい値。
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    Number(f64),
    Toggle(bool),
    Choice(usize),
    Text(String),
    Color([f32; 4]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NumberSpec {
    pub(crate) value: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) decimals: usize,
}

impl NumberSpec {
    pub(crate) fn integer(value: i64, min: i64, max: i64) -> Self {
        Self {
            value: num::wide_signed(value),
            min: num::wide_signed(min),
            max: num::wide_signed(max),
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
        num::narrow(((self.value - self.min) / span).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub(crate) options: Vec<String>,
    pub(crate) selected: usize,
}

/// 文字入力中の欄。
pub struct EditingField<'a> {
    pub(crate) target: Option<&'a Target>,
    pub(crate) view: &'a View,
}

/// 選択中の複数行欄。1 度に 1 つだけを編集する。
pub struct EditingArea<'a> {
    pub(crate) param: Option<&'a Param>,
    pub(crate) view: &'a View,
}

impl EditingField<'_> {
    fn replaces(&self, target: &Target) -> bool {
        self.target == Some(target)
    }
}

/// 編集中の複数行欄と、その対象。
#[derive(Default)]
pub struct AreaField {
    pub(crate) state: TextAreaState,
    pub(crate) param: Option<Param>,
    /// `state` が最後に一致していた値。違いは利用者の入力か、外からの変更を表す。
    loaded: String,
}

impl AreaField {
    pub(crate) fn load(&mut self, param: Param, value: String) {
        self.state = area_state(value.clone(), param.area_height());
        self.param = Some(param);
        self.loaded = value;
    }

    /// 対象の現在値 `value` と突き合わせ、書き戻す本文を返す。
    /// 本文は入力の都度、他の欄は欄を離れたときに書き戻す。
    pub(crate) fn reconcile(&mut self, value: String, focused: bool) -> Option<(Param, String)> {
        let param = self.param.clone()?;
        let typed = &self.state.input.text;
        if value != self.loaded {
            if value == *typed {
                self.loaded = value;
            } else {
                self.load(param, value);
            }
            return None;
        }
        if *typed == value
            || self.state.input.preedit.is_some()
            || (focused && !matches!(param, Param::Body(_)))
        {
            return None;
        }
        self.loaded.clone_from(typed);
        Some((param, self.loaded.clone()))
    }
}

/// 高さ `height` の複数行欄。
fn area_state(text: String, height: f32) -> TextAreaState {
    let mut state = TextAreaState::new(text);
    state.options.height = Some(f64::from(height));
    state
}

/// 描画に共通の材料。
pub struct Painter<'a> {
    pub(crate) style: Style,
    pub(crate) surface: &'a mut Surface,
    pub(crate) widgets: &'a mut Widgets,
    /// 数値欄の感度を下げる。
    pub(crate) fine: bool,
    pub(crate) editing: EditingField<'a>,
    pub(crate) area: EditingArea<'a>,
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
        spec: &NumberSpec,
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

    /// パスの欄と、OS の選択画面を開くボタン。
    pub(crate) fn file(
        &mut self,
        target: Target,
        path: String,
        folder: bool,
        [w, h]: [f32; 2],
    ) -> View {
        let pick = Command::Pick(Pick::Path {
            target: target.clone(),
            folder,
        });
        View::row()
            .size(w, h)
            .with(self.text(target, path, [w - h, h]))
            .with(self.icon(IconName::FolderOpen, pick, [h, h], false))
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

    /// 複数行の欄。選択中でなければ中身を見せ、押すと編集対象になる。
    pub(crate) fn multiline(&mut self, param: Param, value: String, [w, h]: [f32; 2]) -> View {
        let clip = View::clip().size(w, h);
        if self.area.param == Some(&param) {
            return clip.with(self.area.view.clone().width(w));
        }
        let style = self.style;
        let mut start = 0;
        let lines: Vec<Range<usize>> = value
            .split('\n')
            .map(|line| {
                let range = start..start + line.len();
                start = range.end + 1;
                range
            })
            .collect();
        let field = area_state(value, h)
            .field_view(style.theme, style.scale, &lines)
            .width(w);
        clip.with(field).target(self.surface.tag(Part::Area(param)))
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

    /// 並びから 1 つを選ぶボタン。`on` は選択中の表示。
    pub(crate) fn segment(
        &mut self,
        label: &str,
        command: Command,
        [w, h]: [f32; 2],
        on: bool,
    ) -> View {
        let style = self.style;
        self.widgets
            .actions
            .place(Slot::Actions, command, ActionButtonState::new, |button| {
                button.options.label = Some(label.to_owned());
                button.options.is_quiet = false;
                button.options.is_selected = on;
                button.view(style.theme, style.scale).width(w).height(h)
            })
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
        Style::cell(text, size, self.style.sub())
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

    use crate::properties::Param;

    fn type_into(field: &mut super::AreaField, text: &str) {
        field.state.input = contixion::input::TextInputState::with_text(text);
    }

    #[test]
    fn code_is_written_back_when_the_field_is_left() {
        let mut field = super::AreaField::default();
        let code = Param::Effect {
            id: 1,
            index: 0,
            key: "code".to_owned(),
            path: false,
        };
        field.load(code.clone(), "a".to_owned());
        type_into(&mut field, "a\nb");
        assert!(field.reconcile("a".to_owned(), true).is_none());
        let written = field.reconcile("a".to_owned(), false);
        assert!(written.is_some_and(|(param, text)| param == code && text == "a\nb"));
        assert!(field.reconcile("a\nb".to_owned(), false).is_none());
    }

    #[test]
    fn body_is_written_while_typing_and_follows_outside_changes() {
        let mut field = super::AreaField::default();
        field.load(Param::Body(1), "a".to_owned());
        type_into(&mut field, "ab");
        assert!(field.reconcile("a".to_owned(), true).is_some());
        // 取り消しなどで値が戻ったら、欄も戻る。
        assert!(field.reconcile("a".to_owned(), true).is_none());
        assert_eq!(field.state.input.text, "a");
    }
}
