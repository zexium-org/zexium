//! 画面の構成。

use super::Slot;
use super::extensions;
use super::{MENU_H, Model, SPLIT, STATUS_H, ShellApp, TAB_H, TRANSPORT_FIXED, TRANSPORT_H};
use crate::command::{Command, Entry, items};
use crate::control::{EditingArea, EditingField, NumberSpec, Painter, Target};
use crate::dialog::DialogKind;
use crate::menus;
use crate::style::{ERROR, Style};
use crate::surface::{Part, Surface};
use contixion::editing::Editor;
use contixion::icons::IconName;
use contixion::item::TAB_CLOSE;
use contixion::widget::Widgets;
use contixion::widgets::view::View;
use contixion::widgets::{MenuBarState, MenuState, ProgressBarState, TabItem, TabsState};
use zexium_actions::{AnyAction, CommandId, SessionAction};
use zexium_infra::localization::tr;
use zexium_session::Workspace;

impl ShellApp {
    pub(super) fn sync_menu(&mut self) {
        let model = self.store.state();
        let project = model.workspace.active();
        let at = (project.world().current_frame(), project.selected_layer());
        self.menu_entries = menus::bar(&model.workspace, self.shown);
        extensions::extend_bar(model, &mut self.menu_entries, at);
        if self.menu_bar.menus.len() == self.menu_entries.len() {
            for ((_, menu), (_, entries)) in self.menu_bar.menus.iter_mut().zip(&self.menu_entries)
            {
                menu.items = items(entries);
            }
        } else {
            self.menu_bar = self
                .menu_entries
                .iter()
                .fold(MenuBarState::new(), |bar, (label, entries)| {
                    bar.with_menu(label.clone(), menu_of(entries))
                });
        }
    }

    /// 表示する区画。曲線の編集中は、グラフと値の欄の場所を確保する。
    fn panes(&self) -> menus::Shown {
        let editing = self.curve.is_some();
        menus::Shown {
            timeline: self.shown.timeline || editing,
            properties: self.shown.properties || editing,
        }
    }

    fn layout(&mut self, [w, h]: [f32; 2]) -> Areas {
        self.viewport = [w, h];
        let panes = self.panes();
        let top = MENU_H + TAB_H;
        let bottom = h - STATUS_H;
        let middle = (bottom - top).max(0.0);
        self.timeline_h = self.timeline_h.clamp(120.0, (middle - 160.0).max(120.0));
        self.properties_w = self.properties_w.clamp(260.0, (w - 320.0).max(260.0));
        let timeline_h = if panes.timeline { self.timeline_h } else { 0.0 };
        let properties_w = if panes.properties {
            self.properties_w
        } else {
            0.0
        };
        let split = bottom - timeline_h;
        Areas {
            top,
            split,
            bottom,
            preview_w: if panes.properties {
                w - properties_w - SPLIT
            } else {
                w
            },
        }
    }

    /// プレビューと値の欄、上段とタイムラインを分ける区切り。
    fn splits(&mut self, pane: View, areas: &Areas, width: f32) -> View {
        let panes = self.panes();
        let style = self.style();
        let height = areas.bottom - areas.top;
        let upper_h = areas.split - areas.top;
        let upper = if panes.properties {
            self.columns.position = areas.preview_w / (width - SPLIT);
            let view = self.columns.view_sized(
                style.theme,
                style.scale,
                [width, upper_h],
                SPLIT,
                [pane.clone(), pane.clone()],
            );
            self.target_widget(Slot::Columns, view)
        } else {
            pane.clone()
        };
        if !panes.timeline {
            return upper;
        }
        self.rows.position = upper_h / (height - SPLIT);
        let view = self.rows.view_sized(
            style.theme,
            style.scale,
            [width, height],
            SPLIT,
            [upper, pane],
        );
        self.target_widget(Slot::Rows, view)
    }

    /// 区切りの位置を、タイムラインの高さと値の欄の幅へ写す。
    pub(super) fn resize_panes(&mut self, slot: Slot) {
        let [w, h] = self.viewport;
        match slot {
            Slot::Rows => {
                let top = MENU_H + TAB_H;
                let split = top + self.rows.position * (h - STATUS_H - top - SPLIT);
                self.timeline_h = h - STATUS_H - split;
            }
            Slot::Columns => {
                self.properties_w = w - SPLIT - self.columns.position * (w - SPLIT);
            }
            _ => {}
        }
    }

    fn seek_view(&mut self, width: f32) -> View {
        let style = self.style();
        let world = self.workspace().active().world();
        let frame = world.current_frame();
        let last = (world.total_frames() - 1).max(1);
        self.seek.bare_width = Some(width.max(40.0));
        self.seek.options.min_value = 0.0;
        self.seek.options.max_value = last.into();
        self.seek.options.step = 1.0;
        self.seek.options.value = Some(frame.into());
        self.seek.view(style.theme, style.scale)
    }

    pub(super) fn screen(&mut self, size @ [w, h]: [f32; 2]) -> View {
        self.sync_curve();
        let panes = self.panes();
        let areas = self.layout(size);
        let style = self.style();
        let seek = self.seek_view(areas.preview_w - TRANSPORT_FIXED);
        let seek = self.target_widget(Slot::Seek, seek);
        let mut surface = Surface::default();
        let pane = View::boxed().target(surface.tag(Part::Pane));
        let splits = self.splits(pane, &areas, w);
        let field = match self.input_slot() {
            Slot::Number => self.number.view(style.theme, style.scale),
            _ => self.field.view(style.theme, style.scale),
        };
        let field = self.target_widget(self.input_slot(), field);
        let area = self.area_view(style);
        sync_tabs(
            &mut self.project_tabs,
            &mut self.scene_tabs,
            &self.store.state().workspace,
        );
        let project_row = self.target_widget(
            Slot::ProjectTabs,
            self.project_tabs.view(style.theme, style.scale),
        );
        let scene_row = self.target_widget(
            Slot::SceneTabs,
            self.scene_tabs.view(style.theme, style.scale),
        );
        let menu = self.menu_bar.view(style.theme, style.scale, |index| {
            Self::item_tag(Slot::MenuBar, index)
        });
        self.widgets.begin();
        let mut painter = Painter {
            style,
            surface: &mut surface,
            widgets: &mut self.widgets,
            fine: self.ui.modifiers.shift,
            editing: EditingField {
                target: self.field_target.as_ref(),
                view: &field,
            },
            area: EditingArea {
                param: self.area.param.as_ref(),
                view: &area,
            },
        };
        let model = self.store.state();
        let Model {
            workspace,
            error,
            notice,
            ..
        } = model;
        let project = workspace.active();
        let world = project.world();
        let mut screen = View::boxed()
            .size(w, h)
            .fill(style.panel())
            .target(contixion::widget::WidgetId::new(Slot::Surface, None).tag());
        // 区切りは内容の下に敷き、内容のない位置の押下は面の項目が受ける。
        screen = screen.with(splits.at(0.0, areas.top));
        // 重複する押下を同じ項目と数えられるよう、行数の変わりにくい面から登録する。
        if let Some(editor) = &mut self.curve {
            let y = areas.split + SPLIT;
            let rect = [0.0, y, w, (areas.bottom - y).max(0.0)];
            screen = screen.with(editor.view(&mut painter, world, rect));
        } else if panes.timeline {
            let y = areas.split + SPLIT + TAB_H;
            let rect = [0.0, y, w, (areas.bottom - y).max(0.0)];
            screen = screen
                .with(self.timeline.view(&mut painter, project, &self.draft, rect))
                .with(extensions::timeline_overlay(style, model, &self.timeline))
                .with(
                    tab_bar(
                        &mut painter,
                        scene_row,
                        Command::Dialog(DialogKind::Scene(None)),
                        w,
                    )
                    .at(0.0, areas.split + SPLIT),
                );
        }
        let preview_h = (areas.split - areas.top - TRANSPORT_H).max(0.0);
        let rect = [0.0, areas.top, areas.preview_w, preview_h];
        screen = screen.with(self.preview.view(&mut painter, workspace, rect));
        screen = screen.with(extensions::preview_overlay(
            style,
            model,
            self.preview.image,
        ));
        let transport = transport(&mut painter, seek, workspace, areas.preview_w);
        screen = screen.with(transport.at(0.0, areas.split - TRANSPORT_H));
        if panes.properties {
            let rect = [
                areas.preview_w + SPLIT,
                areas.top,
                w - areas.preview_w - SPLIT,
                (areas.split - areas.top).max(0.0),
            ];
            let curve = self.curve.as_ref().map(|editor| {
                let presets = workspace
                    .curve_presets()
                    .map(|(name, curve)| (name.to_owned(), curve.to_owned()))
                    .collect();
                (editor, presets)
            });
            screen = screen.with(self.properties.view(&mut painter, world, curve, rect));
        }
        screen = screen
            .with(View::clip().size(w, MENU_H).fill(style.panel()).with(menu))
            .with(
                tab_bar(
                    &mut painter,
                    project_row,
                    Command::action(CommandId::NewProject),
                    w,
                )
                .at(0.0, MENU_H),
            )
            .with(
                status(
                    &mut painter,
                    workspace,
                    error.as_deref(),
                    notice.as_deref(),
                    w,
                )
                .at(0.0, areas.bottom),
            )
            .with(Self::panels(&mut painter, model).at(8.0, areas.top + 8.0));
        if let Some(dialog) = &mut self.dialog {
            let query = (self.field_target == Some(Target::Field(0)))
                .then_some(self.field.input.text.as_str());
            screen = screen.with(dialog.view(
                &mut painter,
                workspace,
                query,
                &mut self.dialog_list,
                size,
            ));
        }
        self.surface = surface;
        screen
    }

    fn area_view(&mut self, style: Style) -> View {
        self.update_area(Slot::Area, self.properties_w + 18.0);
        let view = self
            .area
            .state
            .field_view(style.theme, style.scale, self.editing.lines())
            .width(self.editing.width());
        let view = self.scrolled(Slot::Area, view);
        self.target_widget(Slot::Area, view)
    }
}

pub(super) fn menu_of(entries: &[Entry]) -> MenuState {
    let mut menu = MenuState::new();
    menu.items = items(entries);
    menu
}

struct Areas {
    top: f32,
    split: f32,
    bottom: f32,
    preview_w: f32,
}

/// タブの並びと、右端の追加ボタン。
fn tab_bar(painter: &mut Painter, tabs: View, add: Command, width: f32) -> View {
    let style = painter.style;
    let add = painter.icon(IconName::Add, add, [TAB_H, TAB_H], false);
    View::clip().size(width, TAB_H).with(
        View::row()
            .size(width, TAB_H)
            .fill(style.base())
            .align_center()
            .pad_x(8.0)
            .gap(12.0)
            .with(tabs)
            .with(add),
    )
}

/// 開いているプロジェクトとシーンから、タブの状態を作り直す。
fn sync_tabs(projects: &mut TabsState, scenes: &mut TabsState, workspace: &Workspace) {
    projects.items = workspace
        .projects()
        .iter()
        .map(|project| {
            let mark = if project.dirty() { " *" } else { "" };
            TabItem::new(format!("{}{mark}", project.name())).with_closable(true)
        })
        .collect();
    projects.selected_index = workspace.active_index();
    let world = workspace.active().world();
    let list = world.scenes();
    scenes.selected_index = list
        .iter()
        .position(|scene| scene.id == world.active_scene())
        .unwrap_or(0);
    scenes.items = list
        .into_iter()
        .map(|scene| TabItem::new(scene.name).with_closable(scene.id != 0))
        .collect();
}

/// タブの項目が指す番号と、閉じる印かどうか。
pub(super) fn tab_of(item: usize) -> (usize, bool) {
    item.checked_sub(TAB_CLOSE)
        .map_or((item, false), |index| (index, true))
}

/// 再生の操作帯と、シークバーの画面上の矩形 (x と幅だけを使う)。
fn transport(painter: &mut Painter, bar: View, workspace: &Workspace, width: f32) -> View {
    const BUTTON: [f32; 2] = [32.0, 28.0];
    let style = painter.style;
    let world = workspace.active().world();
    let last = (world.total_frames() - 1).max(1);
    let frame = world.current_frame();
    let position = painter.number(
        Target::Frame,
        NumberSpec::integer(frame.into(), 0, last.into()),
        [72.0, 24.0],
    );
    let speed = painter.number(
        Target::Speed,
        NumberSpec {
            value: f64::from(workspace.speed_percent()) / 100.0,
            min: 0.1,
            max: 4.0,
            decimals: 2,
        },
        [60.0, 24.0],
    );
    let play = if workspace.playing() {
        IconName::Pause
    } else {
        IconName::Play
    };
    let row = [
        (IconName::ChevronDoubleLeft, CommandId::SeekHome),
        (IconName::StepBackward, CommandId::StepFrameBack),
        (play, CommandId::TogglePlay),
        (IconName::StepForward, CommandId::StepFrameFwd),
        (IconName::ChevronDoubleRight, CommandId::SeekEnd),
    ]
    .into_iter()
    .fold(
        View::row()
            .size(width, TRANSPORT_H)
            .fill(style.panel())
            .align_center()
            .pad_x(10.0)
            .gap(6.0)
            .with(bar)
            .with(position)
            .with(
                style
                    .label(format!("/ {last}"), 12.0, style.sub())
                    .width(56.0),
            ),
        |row, (icon, action)| {
            let on = action == CommandId::TogglePlay && workspace.playing();
            row.with(painter.icon(icon, Command::action(action), BUTTON, on))
        },
    );
    let row = row.with(speed).with(style.label("x", 12.0, style.sub()));
    View::clip().size(width, TRANSPORT_H).with(row)
}

fn status(
    painter: &mut Painter,
    workspace: &Workspace,
    error: Option<&str>,
    notice: Option<&str>,
    width: f32,
) -> View {
    let style = painter.style;
    let world = workspace.active().world();
    let scene = world.get_scene(world.active_scene()).unwrap_or_default();
    let (left, color) = match error {
        Some(error) => (error.to_owned(), ERROR),
        None if notice.is_some() => (notice.unwrap_or_default().to_owned(), style.sub()),
        None => (
            format!(
                "{}x{} {}fps    {} {}",
                scene.width,
                scene.height,
                scene.fps,
                world.get_timeline_objects().len(),
                tr("オブジェクト")
            ),
            style.sub(),
        ),
    };
    let export = workspace.export_progress().map(|(done, total)| {
        let cancel = Command::Act(AnyAction::Session(SessionAction::CancelExport));
        let mut progress = ProgressBarState::default().with_label(tr("書き出し中"));
        progress.options.value = Some(done as f64 / total.max(1) as f64);
        progress.show_value_label = true;
        View::row()
            .align_center()
            .gap(8.0)
            .with(progress.view(style.theme, style.scale))
            .with(painter.button(tr("中止"), cancel, [60.0, STATUS_H - 4.0], false))
    });
    View::row()
        .size(width, STATUS_H)
        .fill(style.raised())
        .align_center()
        .with(style.cell(left, [width - 270.0, STATUS_H], color))
        .with_all(export)
}
