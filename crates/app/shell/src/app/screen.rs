//! ウィンドウの画面の構成。領域の分割、タブ、パネル、バーを配置する。

use super::extensions;
use super::{MENU_H, Model, STATUS_H, ShellApp, Slot, TAB_H, TRANSPORT_FIXED, TRANSPORT_H};
use crate::command::{Command, Entry, items};
use crate::control::{EditingArea, EditingField, NumberSpec, Painter, Target};
use crate::dialog::DialogKind;
use crate::dock::{Area, Bar, Divider, Host, Node, Panel, Place};
use crate::logo::logo;
use crate::menus;
use crate::preview::Preview;
use crate::properties::Properties;
use crate::style::{ERROR, LABEL_SIZE, Rect, Style, with_alpha};
use crate::surface::{Part, Surface};
use crate::timeline::{Draft, Timeline};
use contixion::editing::Editor;
use contixion::icons::IconName;
use contixion::item::TAB_CLOSE;
use contixion::widget::{WidgetId, Widgets};
use contixion::widgets::view::View;
use contixion::widgets::{MenuBarState, MenuState, ProgressBarState, TabItem, TabsState};
use zexium_actions::{AnyAction, CommandId, SessionAction};
use zexium_infra::localization::tr;
use zexium_session::Workspace;

/// 領域の上端に並べるタブの高さ。
const STRIP_H: f32 = 26.0;
/// タブの閉じる印の一辺。
const CLOSE: f32 = 16.0;
const LOGO: f32 = 144.0;

/// 1 ウィンドウ分の配置。
struct Plan<'a> {
    areas: Vec<Area<'a>>,
    dividers: Vec<Divider>,
    /// 表示中のパネルと、バーを除いた内容の矩形。
    panels: Vec<(Panel, Rect)>,
    bars: Vec<(Bar, Rect)>,
    status: Option<Rect>,
}

/// パネルの描画が使う状態。
struct Content<'a, 'd> {
    timeline: &'a mut Timeline,
    preview: &'a mut Preview<'d>,
    properties: &'a mut Properties,
    draft: &'a Draft,
    model: &'a Model,
    /// プレビューは 1 つだけのため、1 回だけ取り出す。
    seek: View,
}

impl Content<'_, '_> {
    fn view(&mut self, painter: &mut Painter, panel: Panel, rect: Rect) -> View {
        let [x, y, width, height] = rect;
        let workspace = &self.model.workspace;
        let project = workspace.active();
        let content = match panel {
            Panel::Timeline => View::boxed()
                .size(width, height)
                .with(self.timeline.view(painter, project, self.draft, rect))
                .with(extensions::timeline_overlay(self.model, self.timeline)),
            Panel::Preview => {
                let image = [x, y, width, (height - TRANSPORT_H).max(0.0)];
                let bar = std::mem::replace(&mut self.seek, View::empty());
                View::boxed()
                    .size(width, height)
                    .with(self.preview.view(painter, workspace, image))
                    .with(extensions::preview_overlay(self.model, self.preview.image))
                    .with(transport(painter, bar, workspace, width).at(x, y + image[3]))
            }
            Panel::Properties => self.properties.view(painter, project.world(), None, rect),
        };
        // 内容は画面の座標で置くため、切り取りの原点を打ち消す。
        View::clip()
            .size(width, height)
            .at(x, y)
            .scroll(x, y)
            .with(content)
    }
}

impl ShellApp<'_> {
    pub(super) fn sync_menu(&mut self) {
        let model = self.store.state();
        let project = model.workspace.active();
        let at = (project.world().current_frame(), project.selected_layer());
        self.menu_entries = menus::bar(&model.workspace, &self.layout);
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

    pub(super) fn screen(&mut self, size: [f32; 2]) -> View {
        match self.shell_id() {
            Some(id) if !self.launching() => self.shell_screen(id, size),
            _ => self.child_screen(size),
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
        let view = self.seek.view(style.theme, style.scale);
        self.target_widget(Slot::Seek, view)
    }

    /// 入力中の 1 行欄と複数行欄。
    fn inputs(&mut self, style: Style) -> (View, View) {
        let field = match self.input_slot() {
            Slot::Number => self.number.view(style.theme, style.scale),
            _ => self.field.view(style.theme, style.scale),
        };
        let field = self.target_widget(self.input_slot(), field);
        (field, self.area_view(style))
    }

    fn bar_view(&mut self, bar: Bar, style: Style) -> View {
        sync_tabs(
            &mut self.project_tabs,
            &mut self.scene_tabs,
            &self.store.state().workspace,
        );
        match bar {
            Bar::Menu => self.menu_bar.view(style.theme, style.scale, |index| {
                Self::item_tag(Slot::MenuBar, index)
            }),
            Bar::ProjectTabs => {
                let view = self.project_tabs.view(style.theme, style.scale);
                self.target_widget(Slot::ProjectTabs, view)
            }
            Bar::SceneTabs => {
                let view = self.scene_tabs.view(style.theme, style.scale);
                self.target_widget(Slot::SceneTabs, view)
            }
        }
    }

    fn shell_screen(&mut self, id: u32, size @ [w, h]: [f32; 2]) -> View {
        self.sync_curve();
        self.record_size(id, size);
        let style = self.style();
        let root = self
            .layout
            .shell(id)
            .map_or_else(Node::default, |shell| shell.root.clone());
        let plan = self.plan(id, &root, [0.0, 0.0, w, h]);
        self.panels.clone_from(&plan.panels);
        let (field, area) = self.inputs(style);
        let seek_width = self
            .panel_rect(Panel::Preview)
            .map_or(0.0, |rect| rect[2] - TRANSPORT_FIXED);
        let seek = self.seek_view(seek_width);
        let bars: Vec<(Bar, Rect, View)> = plan
            .bars
            .iter()
            .map(|&(bar, rect)| (bar, rect, self.bar_view(bar, style)))
            .collect();
        let mut surface = Surface::default();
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
        let workspace = &model.workspace;
        let mut screen = View::boxed()
            .size(w, h)
            .fill(style.panel())
            .target(WidgetId::new(Slot::Surface, None).tag());
        // 領域は内容の下に敷き、内容のない位置の押下は領域の項目が受ける。
        for area in &plan.areas {
            screen = screen.with(region(&mut painter, area, plan.areas.len() == 1));
        }
        // 重複する押下を同じ項目と数えられるよう、行数の変わりにくい面から登録する。
        let mut panels = plan.panels;
        panels.sort_by_key(|(panel, _)| *panel != Panel::Timeline);
        let mut content = Content {
            timeline: &mut self.timeline,
            preview: &mut self.preview,
            properties: &mut self.properties,
            draft: &self.draft,
            model,
            seek,
        };
        for (panel, rect) in panels {
            screen = screen.with(content.view(&mut painter, panel, rect));
        }
        for (bar, [x, y, width, _], view) in bars {
            let add = match bar {
                Bar::Menu => None,
                Bar::ProjectTabs => Some(Command::action(CommandId::NewProject)),
                Bar::SceneTabs => Some(Command::Dialog(DialogKind::Scene(None))),
            };
            let view = match add {
                Some(add) => tab_bar(&mut painter, view, add, width),
                None => View::clip()
                    .size(width, MENU_H)
                    .fill(style.panel())
                    .with(view),
            };
            screen = screen.with(view.at(x, y));
        }
        for divider in plan.dividers {
            let [x, y, width, height] = divider.rect;
            let part = Part::Divider {
                path: divider.path,
                bounds: divider.bounds,
                direction: divider.direction,
            };
            screen = screen.with(
                View::boxed()
                    .size(width, height)
                    .at(x, y)
                    .fill(style.base())
                    .target(painter.surface.tag(part)),
            );
        }
        if let Some([x, y, width, _]) = plan.status {
            let bar = status(
                &mut painter,
                workspace,
                model.error.as_deref(),
                model.notice.as_deref(),
                width,
            );
            screen = screen.with(bar.at(x, y));
        }
        self.surface = surface;
        screen
    }

    /// `rect` のウィンドウに置くものの矩形。何も開いていないウィンドウにはバーも置かない。
    fn plan<'a>(&self, id: u32, root: &'a Node, rect: Rect) -> Plan<'a> {
        let shells = self.layout.shells();
        let filled = shells.iter().find(|shell| !shell.is_empty());
        let empty = self
            .layout
            .shell(id)
            .is_none_or(crate::dock::Shell::is_empty);
        let settings = self.workspace().settings();
        let places = Bar::ALL.map(|bar| {
            let stored = match bar {
                Bar::Menu => settings.menu_bar_place,
                Bar::ProjectTabs => settings.project_tabs_place,
                Bar::SceneTabs => settings.scene_tabs_place,
            };
            (bar, bar.place(stored))
        });
        let mut body = rect;
        let status = (filled.map(|shell| shell.id) == Some(id)).then(|| {
            let [x, y, w, h] = body;
            body = [x, y, w, (h - STATUS_H).max(0.0)];
            [x, y + body[3], w, STATUS_H]
        });
        let mut bars = Vec::new();
        if id == 0 && !empty {
            body = reserve(&mut bars, &places, Host::Window, body);
        }
        let (areas, dividers) = root.arrange(body);
        let panels = areas
            .iter()
            .filter_map(|area| {
                let panel = area.shown()?;
                let [x, y, w, h] = area.rect;
                let below = [x, y + STRIP_H, w, (h - STRIP_H).max(0.0)];
                let content = reserve(&mut bars, &places, Host::Panel(panel), below);
                Some((panel, content))
            })
            .collect();
        Plan {
            areas,
            dividers,
            panels,
            bars,
            status,
        }
    }

    fn area_view(&mut self, style: Style) -> View {
        let width = self
            .panel_rect(Panel::Properties)
            .map_or(0.0, |rect| rect[2]);
        self.update_area(Slot::Area, width + 18.0);
        let view = self
            .area
            .state
            .field_view(style.theme, style.scale, self.editing.lines())
            .width(self.editing.width());
        let view = self.scrolled(Slot::Area, view);
        self.target_widget(Slot::Area, view)
    }
}

/// `host` に置くバーの分を `rect` から取り、残りを返す。
fn reserve(
    bars: &mut Vec<(Bar, Rect)>,
    places: &[(Bar, Place)],
    host: Host,
    mut rect: Rect,
) -> Rect {
    let here = |top: bool| {
        places
            .iter()
            .filter(move |(_, place)| place.host == host && place.top == top)
            .map(|&(bar, _)| (bar, if bar == Bar::Menu { MENU_H } else { TAB_H }))
    };
    for (bar, height) in here(true) {
        let [x, y, w, h] = rect;
        bars.push((bar, [x, y, w, height]));
        rect = [x, y + height, w, (h - height).max(0.0)];
    }
    for (bar, height) in here(false) {
        let [x, y, w, h] = rect;
        rect = [x, y, w, (h - height).max(0.0)];
        bars.push((bar, [x, y + rect[3], w, height]));
    }
    rect
}

/// 領域の背景と、タブか開始の案内。
fn region(painter: &mut Painter, area: &Area, alone: bool) -> View {
    let style = painter.style;
    let [x, y, w, h] = area.rect;
    let tag = painter.surface.tag(Part::Region(area.path.clone()));
    let back = View::clip().size(w, h).at(x, y).target(tag);
    if area.tabs.is_empty() {
        return back.with(start_guide(style, [w, h], alone));
    }
    let strip = area.tabs.iter().enumerate().fold(
        View::row().size(w, STRIP_H).fill(style.base()).pad_x(4.0),
        |strip, (index, &panel)| {
            let active = index == area.active;
            let tab = painter.surface.tag(Part::Tab {
                path: area.path.clone(),
                index,
            });
            let close = painter.surface.tag(Part::CloseTab {
                path: area.path.clone(),
                panel,
            });
            let color = if active { style.text() } else { style.sub() };
            let view = View::row()
                .height(STRIP_H)
                .align_center()
                .pad_x(8.0)
                .gap(8.0)
                .target(tab)
                .with(Style::label(tr(panel.label()), LABEL_SIZE, color))
                .with(
                    View::row()
                        .size(CLOSE, CLOSE)
                        .align_center()
                        .justify_center()
                        .target(close)
                        .with(View::icon(IconName::Close, 10.0, style.sub())),
                );
            strip.with(if active {
                view.fill(style.panel())
            } else {
                view
            })
        },
    );
    back.with(strip)
}

/// パネルのない領域の案内。ウィンドウ全体が空なら、印と版も出す。
fn start_guide(style: Style, [w, h]: [f32; 2], alone: bool) -> View {
    let mut column = View::column()
        .size(w, h)
        .align_center()
        .justify_center()
        .gap(16.0);
    if alone {
        let version = format!("Zexium {}", env!("CARGO_PKG_VERSION"));
        column = column
            .with(View::mask(logo(), LOGO, with_alpha(style.text(), 0.12)))
            .with(Style::label(version, 13.0, style.sub()));
    }
    column.with(Style::label(tr("右クリックで開始"), 13.0, style.sub()))
}

pub(super) fn menu_of(entries: &[Entry]) -> MenuState {
    let mut menu = MenuState::new();
    menu.items = items(entries);
    menu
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
        &NumberSpec::integer(frame.into(), 0, last.into()),
        [72.0, 24.0],
    );
    let speed = painter.number(
        Target::Speed,
        &NumberSpec {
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
            .with(Style::label(format!("/ {last}"), 12.0, style.sub()).width(56.0)),
        |row, (icon, action)| {
            let on = action == CommandId::TogglePlay && workspace.playing();
            row.with(painter.icon(icon, Command::action(action), BUTTON, on))
        },
    );
    let row = row.with(speed).with(Style::label("x", 12.0, style.sub()));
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
        progress.options.value = Some(f64::from(done) / f64::from(total.max(1)));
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
        .with(Style::cell(left, [width - 270.0, STATUS_H], color))
        .with_all(export)
}
