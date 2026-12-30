//! ダイアログの描画。

use super::{CURVE, Dialog, DialogKind, Field, FieldValue, Item, LABEL_W, ROW};
use crate::app::Slot;
use crate::command::{Command, Pick};
use crate::control::{Painter, Target};
use crate::style::{ERROR, Style};
use crate::surface::Part;
use contixion::icons::IconName;
use contixion::widget::{ScrollHost, WidgetId};
use contixion::widgets::view::View;
use contixion::widgets::{DialogState, ListViewPart, ListViewState, UnderlayState};
use zexium_actions::{AnyAction, SettingsAction};
use zexium_easing_standard::{EasingPayload, ease};
use zexium_infra::localization::tr;
use zexium_session::Workspace;

impl Dialog {
    /// `query` は入力中の検索語。
    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        workspace: &Workspace,
        query: Option<&str>,
        state: &mut ListViewState,
        [w, h]: [f32; 2],
    ) -> View {
        let style = painter.style;
        let width = 560.0f32.min(w - 32.0);
        // `Dialog` の左右の余白。
        let inner = width - 48.0;
        let backdrop = UnderlayState::new()
            .with_open(true)
            .view(style.theme, style.scale, [w, h])
            .target(painter.surface.tag(Part::Backdrop));
        let body_tag = painter.surface.tag(Part::DialogBody);
        let fields: Vec<View> = (0..self.fields.len())
            .map(|index| self.field(painter, index, inner))
            .collect();
        let items = if self.searches() {
            self.items(workspace, query.unwrap_or(&self.string(0)))
        } else {
            Vec::new()
        };
        self.commands = items.iter().map(|item| item.command.clone()).collect();
        let list_h = if self.searches() {
            (h * 0.5).max(ROW)
        } else {
            0.0
        };
        let mut content = fields;
        content.extend(self.notes(style, inner));
        if self.searches() {
            content.push(list(painter, state, &items, [inner, list_h]));
        }
        if matches!(self.kind, DialogKind::Curve(_)) {
            content.push(self.curve_view(style));
        }
        if let Some(error) = &self.error {
            content.push(style.cell(error.clone(), [inner, ROW], ERROR));
        }
        content.push(self.buttons(painter, inner));
        let mut frame = DialogState::new(self.title.clone());
        // 閉じる操作は下段のボタンが持つ。
        frame.dismissable = false;
        // 欄の間隔は各行の高さが持つため、まとめて 1 つの子にする。
        let rows = View::column().width(inner).gap(4.0).with_all(content);
        let body = frame
            .view_with(style.theme, style.scale, vec![rows])
            .min_width(width)
            .max_width(width)
            .target(body_tag);
        View::boxed().size(w, h).with(backdrop).with(
            View::column()
                .size(w, h)
                .align_center()
                .justify_center()
                .with(body),
        )
    }

    pub(super) fn field(&self, painter: &mut Painter, index: usize, inner: f32) -> View {
        let Field { label, value } = &self.fields[index];
        let target = Target::Field(index);
        let size = [inner - LABEL_W, ROW - 4.0];
        let input = match value.clone() {
            FieldValue::Number(spec) => painter.number(target, spec, size),
            FieldValue::Toggle(on) => painter.toggle(target, on, size),
            FieldValue::Choice(choice) => painter.choice(target, choice, size),
            FieldValue::Text(text) => painter.text(target, text, size),
            FieldValue::Output(path) => {
                let [w, h] = size;
                let pick = Command::Pick(Pick::ExportTo);
                View::row()
                    .size(w, h)
                    .with(painter.text(target, path, [w - h, h]))
                    .with(painter.icon(IconName::FolderOpen, pick, [h, h], false))
            }
        };
        View::row()
            .size(inner, ROW)
            .align_center()
            .with(painter.caption(label.clone(), [LABEL_W, ROW]))
            .with(input)
    }

    fn notes(&self, style: Style, inner: f32) -> Vec<View> {
        let lines = match self.kind {
            DialogKind::About => vec![
                format!("Zexium {}", env!("CARGO_PKG_VERSION")),
                "https://github.com/zexium-org/zexium".to_owned(),
            ],
            DialogKind::Unsaved(_) => {
                vec![tr("変更が保存されていません。保存しますか？")]
            }
            DialogKind::Keys => vec![tr("項目を押してからキーを押すと割り当てる")],
            _ => Vec::new(),
        };
        lines
            .into_iter()
            .map(|line| style.cell(line, [inner, ROW], style.text()))
            .collect()
    }

    fn curve_view(&self, style: Style) -> View {
        const STEPS: u8 = 60;
        let payload = EasingPayload {
            kind: self.curve(),
            ..EasingPayload::linear()
        };
        let dots = (0..=STEPS).map(|step| {
            let t = f32::from(step) / f32::from(STEPS);
            // 行き過ぎる曲線も収まるよう、上下に余白を置く。
            let y = CURVE * (0.8 - 0.6 * ease(&payload, t));
            View::boxed()
                .size(3.0, 3.0)
                .fill(style.accent())
                .at(t * (CURVE * 2.0 - 3.0), y.clamp(0.0, CURVE - 3.0))
        });
        View::boxed()
            .size(CURVE * 2.0, CURVE)
            .fill(style.base())
            .with_all(dots)
    }

    fn buttons(&self, painter: &mut Painter, inner: f32) -> View {
        let size = [110.0, ROW];
        let mut row = View::row()
            .size(inner, ROW + 12.0)
            .gap(8.0)
            .align_center()
            .justify_end();
        let mut push = |label: &str, command, primary| {
            let button = painter.button(tr(label), command, size, primary);
            let done = std::mem::replace(&mut row, View::empty());
            row = done.with(button);
        };
        match &self.kind {
            DialogKind::About => push("閉じる", Command::CloseDialog, true),
            DialogKind::AddEffect(_) | DialogKind::AddPlugin(_) => {
                push("キャンセル", Command::CloseDialog, false);
            }
            DialogKind::Keys => {
                push(
                    "既定へ戻す",
                    Command::Act(AnyAction::Settings(SettingsAction::ResetAllKeybindings)),
                    false,
                );
                push("閉じる", Command::CloseDialog, true);
            }
            DialogKind::Open => {
                push("フォルダを選択", Command::Pick(Pick::Project), false);
                push("キャンセル", Command::CloseDialog, false);
            }
            DialogKind::Unsaved(after) => {
                let resolve = |save| Command::Resolve {
                    after: *after,
                    save,
                };
                push("キャンセル", Command::CloseDialog, false);
                push("保存しない", resolve(false), false);
                push("保存", resolve(true), true);
            }
            _ => {
                push("キャンセル", Command::CloseDialog, false);
                push("OK", Command::Submit, true);
            }
        }
        row
    }
}

fn list(painter: &Painter, state: &mut ListViewState, items: &[Item], [w, h]: [f32; 2]) -> View {
    let style = painter.style;
    state.row_count = items.len();
    state.view_rows(
        style.theme,
        style.scale,
        [w, h],
        |index| {
            let item = &items[index];
            // 行の左右の余白を除く幅。
            let inner = w - 18.0;
            View::row()
                .with(style.cell(item.label.clone(), [inner * 0.6, ROW], style.text()))
                .with(style.cell(item.detail.clone(), [inner * 0.4, ROW], style.sub()))
        },
        |part| match part {
            ListViewPart::Row(index) => WidgetId::new(Slot::DialogList, Some(index)).tag(),
            ListViewPart::Scroll(part) => ScrollHost::window(Slot::DialogList).tag(part),
        },
    )
}
