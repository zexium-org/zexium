//! 数が画面の内容で変わる contixion の部品と、その操作。

use contixion::widget::{Pool, WidgetId};
use contixion::widgets::view::View;
use contixion::widgets::{
    ActionButtonState, ButtonState, CheckboxState, ColorAreaState, ColorSliderState,
    DisclosureState, MenuState, NumberFieldState, PickerState, SwatchState,
};

use crate::app::Slot;
use crate::color::Hsv;
use crate::command::Command;
use crate::control::{Choice, NumberSpec, Target};

/// 部品の並びと、番号ごとの操作。描画のたびに割り当て直す。
pub(crate) struct Bank<W, P = Command> {
    pub(crate) pool: Pool<W>,
    payloads: Vec<P>,
}

impl<W: contixion::widget::Widget, P> Default for Bank<W, P> {
    fn default() -> Self {
        Self {
            pool: Pool::new(),
            payloads: Vec::new(),
        }
    }
}

impl<W: contixion::widget::Widget, P: Clone> Bank<W, P> {
    fn begin(&mut self) {
        self.pool.begin();
        self.payloads.clear();
    }

    /// `payload` を持つ部品を割り当て、`draw` で描く。
    pub(crate) fn place(
        &mut self,
        slot: Slot,
        payload: P,
        make: impl FnOnce() -> W,
        draw: impl FnOnce(&mut W) -> View,
    ) -> View {
        let (index, widget) = self.pool.next_with(make);
        let view = draw(widget).target(WidgetId::new(slot, Some(index)).tag());
        self.payloads.push(payload);
        view
    }

    /// 番号の部品が持つ値。
    pub(crate) fn payload(&self, index: usize) -> Option<P> {
        self.payloads.get(index).cloned()
    }

    /// 解放で押された部品の値。
    pub(crate) fn clicked(&mut self) -> Option<P> {
        let index = self.pool.take_clicked()?;
        self.payload(index)
    }
}

/// ドラッグで色を選ぶ部品が持つ値。
#[derive(Debug, Clone)]
pub(crate) struct ColorDrag {
    pub(crate) target: Target,
    pub(crate) hsv: Hsv,
    pub(crate) alpha: f32,
}

#[derive(Default)]
pub(crate) struct Widgets {
    pub(crate) buttons: Bank<ButtonState>,
    pub(crate) actions: Bank<ActionButtonState>,
    pub(crate) checks: Bank<CheckboxState>,
    pub(crate) headers: Bank<DisclosureState>,
    pub(crate) numbers: Bank<NumberFieldState, (Target, NumberSpec)>,
    pub(crate) choices: Bank<PickerState, (Target, Choice)>,
    pub(crate) swatches: Bank<SwatchState>,
    pub(crate) areas: Bank<ColorAreaState, ColorDrag>,
    pub(crate) hues: Bank<ColorSliderState, ColorDrag>,
    /// 開いている選択欄の候補。
    pub(crate) choice_menu: MenuState,
}

impl Widgets {
    pub(crate) fn begin(&mut self) {
        self.buttons.begin();
        self.actions.begin();
        self.checks.begin();
        self.headers.begin();
        self.numbers.begin();
        self.choices.begin();
        self.swatches.begin();
        self.areas.begin();
        self.hues.begin();
    }

    pub(crate) fn clicked(&mut self, slot: Slot) -> Option<Command> {
        match slot {
            Slot::Buttons => self.buttons.clicked(),
            Slot::Actions => self.actions.clicked(),
            Slot::Checks => self.checks.clicked(),
            Slot::Headers => self.headers.clicked(),
            Slot::Swatches => self.swatches.clicked(),
            _ => None,
        }
    }

    /// 開いている選択欄の候補を面へ写し、確定した選択を返す。
    pub(crate) fn sync_choices(&mut self) -> Option<(Target, usize)> {
        let pool = &mut self.choices.pool;
        if let Some(picker) = pool.held().and_then(|held| pool.get(held))
            && picker.open
        {
            self.choice_menu.items.clone_from(&picker.items);
        }
        let index = self.choices.pool.take_committed()?;
        let value = self.choices.pool.get(index)?.value.clone()?;
        let (target, choice) = self.choices.payload(index)?;
        let selected = choice.options.iter().position(|option| *option == value)?;
        Some((target, selected))
    }

    pub(crate) fn tick(&mut self, dt: std::time::Duration) {
        for button in self.buttons.pool.iter_mut() {
            button.tick(dt);
        }
        for button in self.actions.pool.iter_mut() {
            button.tick(dt);
        }
    }

    pub(crate) fn animating(&self) -> bool {
        self.buttons.pool.iter().any(ButtonState::animating)
            || self.actions.pool.iter().any(ActionButtonState::animating)
    }
}
