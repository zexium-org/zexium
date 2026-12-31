//! ダイアログの描画。

use super::{Dialog, DialogKind, Field, FieldValue, Item, LABEL_W, ROW};
use zexium_foundation::num;

const PAD: f32 = 16.0;
const GAP: f32 = 4.0;
use crate::app::Slot;
use crate::command::{Command, Pick};
use crate::control::{Painter, Target};
use crate::style::{ERROR, Style};
use contixion::icons::IconName;
use contixion::widget::{ScrollHost, WidgetId};
use contixion::widgets::view::View;
use contixion::widgets::{ListViewPart, ListViewState};
use zexium_actions::{AnyAction, SettingsAction};
use zexium_infra::localization::tr;
use zexium_session::Workspace;

impl Dialog {
    /// ウィンドウの題名。
    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    /// 内容が収まるウィンドウの寸法。
    pub(crate) fn size(&self) -> [u32; 2] {
        let width = match self.kind {
            DialogKind::Export => 600,
            _ if self.searches() => 560,
            DialogKind::About => 420,
            _ => 480,
        };
        let height = if self.searches() {
            520
        } else {
            let rows = u32::try_from(self.fields.len() + self.notes_lines().len()).unwrap_or(0);
            // 欄の下に、エラー 1 行と下段のボタンを確保する。
            let height = rows * 32 + 2 * 16 + 32 + 40;
            let chooses = self
                .fields
                .iter()
                .any(|field| matches!(field.value, FieldValue::Choice(_)));
            // 選択肢の一覧はウィンドウの中に開くため、余裕を持たせる。
            if chooses { height.max(360) } else { height }
        };
        [width, height]
    }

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
        let inner = 2.0f32.mul_add(-PAD, w).max(0.0);
        let mut content: Vec<View> = (0..self.fields.len())
            .map(|index| self.field(painter, index, inner))
            .collect();
        let items = if self.searches() {
            self.items(
                workspace,
                &query.map_or_else(|| self.string(0), str::to_owned),
            )
        } else {
            Vec::new()
        };
        self.commands = items.iter().map(|item| item.command.clone()).collect();
        let notes = self.notes(style, inner);
        // 検索欄、注記、エラー、下段のボタンの残りを一覧に使う。
        let fixed = 2.0f32.mul_add(
            PAD,
            num::real(self.fields.len() + notes.len() + 1).mul_add(ROW + GAP, ROW),
        );
        content.extend(notes);
        if self.searches() {
            content.push(list(painter, state, &items, [inner, (h - fixed).max(ROW)]));
        }
        if let Some(error) = &self.error {
            content.push(Style::cell(error.clone(), [inner, ROW], ERROR));
        }
        let rows = View::column().width(inner).gap(GAP).with_all(content);
        View::boxed()
            .size(w, h)
            .with(rows.at(PAD, PAD))
            .with(self.buttons(painter, inner).at(PAD, h - PAD - ROW))
    }

    pub(super) fn field(&self, painter: &mut Painter, index: usize, inner: f32) -> View {
        let Some(Field { label, value }) = self.fields.get(index) else {
            return View::empty();
        };
        let target = Target::Field(index);
        // 検索欄は一覧を広く使うため、項目名を詰める。
        let label_w = if self.searches() { 64.0 } else { LABEL_W };
        let size = [inner - label_w, ROW - 4.0];
        let input = match value.clone() {
            FieldValue::Number(spec) => painter.number(target, &spec, size),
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
            .with(painter.caption(label.clone(), [label_w, ROW]))
            .with(input)
    }

    fn notes_lines(&self) -> Vec<String> {
        match self.kind {
            DialogKind::About => vec![
                format!("Zexium {}", env!("CARGO_PKG_VERSION")),
                "https://github.com/zexium-org/zexium".to_owned(),
            ],
            DialogKind::Unsaved(_) => {
                vec![tr("変更が保存されていません。保存しますか？")]
            }
            DialogKind::Keys => vec![tr("項目を押してからキーを押すと割り当てる")],
            _ => Vec::new(),
        }
    }

    fn notes(&self, style: Style, inner: f32) -> Vec<View> {
        self.notes_lines()
            .into_iter()
            .map(|line| Style::cell(line, [inner, ROW], style.text()))
            .collect()
    }

    fn buttons(&self, painter: &mut Painter, inner: f32) -> View {
        let size = [
            if matches!(self.kind, DialogKind::Export) {
                130.0
            } else {
                110.0
            },
            ROW,
        ];
        let mut row = View::row()
            .size(inner, ROW)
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
            DialogKind::Export => {
                push("キャンセル", Command::CloseDialog, false);
                if self.preset_selected() {
                    push("プリセットを削除", Command::DeletePreset, false);
                }
                push("プリセットを保存", Command::SavePreset, false);
                push("書き出す", Command::Submit, true);
            }
            DialogKind::SavePreset { .. } => {
                push("キャンセル", Command::CloseDialog, false);
                push("保存", Command::Submit, true);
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
            let Some(item) = items.get(index) else {
                return View::empty();
            };
            // 行の左右の余白を除く幅。
            let inner = w - 18.0;
            View::row()
                .with(Style::cell(
                    item.label.clone(),
                    [inner * 0.6, ROW],
                    style.text(),
                ))
                .with(Style::cell(
                    item.detail.clone(),
                    [inner * 0.4, ROW],
                    style.sub(),
                ))
        },
        |part| match part {
            ListViewPart::Row(index) => WidgetId::new(Slot::DialogList, Some(index)).tag(),
            ListViewPart::Scroll(part) => ScrollHost::window(Slot::DialogList).tag(part),
        },
    )
}
