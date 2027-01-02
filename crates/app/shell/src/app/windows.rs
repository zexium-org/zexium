//! 子ウィンドウ。ダイアログ、曲線の編集画面、拡張パネルを独立したウィンドウに置く。

use std::mem::swap;

use contixion::editing::Editing;
use contixion::host::{MenuLayers, Ui};
use contixion::platform::{ChildWindow, WindowKey};
use contixion::shell::Chrome;
use contixion::text::FontSystem;
use contixion::widget::Widgets as _;
use contixion::widgets::view::View;
use contixion::widgets::{
    ContextMenuState, ListViewState, MenuBarState, NumberFieldState, SelectionMode, SliderState,
    TabsState, TextFieldState,
};
use zexium_infra::localization::tr;

use super::extensions::{self, Call};
use super::panels::{shell_key, shell_of};
use super::{Event, ShellApp, Slot};
use crate::command::Entry;
use crate::control::{AreaField, EditingArea, EditingField, Painter, Target};
use crate::dialog::DialogKind;
use crate::dock::Panel;
use crate::properties::Properties;
use crate::style::Rect;
use crate::surface::Surface;
use crate::widgets;

const CURVE: WindowKey = WindowKey(1);
/// 拡張パネルの識別子の始まり。
const PANELS: u64 = 2;
/// ダイアログの識別子の始まり。開くたびに 1 進め、前のウィンドウを閉じる。
const DIALOGS: u64 = 1 << 32;
const CURVE_SIZE: [u32; 2] = [1080, 680];
/// 曲線の値の欄の幅。
const VALUES_W: f32 = 360.0;

/// ウィンドウごとの表示状態。選んでいるウィンドウのものは `ShellApp` の同名の欄にある。
pub(super) struct Pane {
    pub(super) chrome: Chrome,
    pub(super) ui: Ui<Slot>,
    pub(super) editing: Editing,
    pub(super) popup: ContextMenuState,
    pub(super) popup_entries: Vec<Entry>,
    pub(super) field: TextFieldState,
    pub(super) number: NumberFieldState,
    pub(super) field_target: Option<Target>,
    pub(super) area: AreaField,
    pub(super) surface: Surface,
    pub(super) widgets: widgets::Widgets,
    pub(super) dialog_list: ListViewState,
    pub(super) properties: Properties,
    pub(super) menu_bar: MenuBarState,
    pub(super) menu_entries: Vec<(String, Vec<Entry>)>,
    pub(super) project_tabs: TabsState,
    pub(super) scene_tabs: TabsState,
    pub(super) seek: SliderState,
    pub(super) panels: Vec<(Panel, Rect)>,
}

impl Pane {
    pub(super) fn new(fonts: FontSystem) -> Self {
        Self {
            chrome: Chrome::new(fonts),
            ui: Ui::new(MenuLayers::declared()),
            editing: Editing::new(),
            popup: ContextMenuState::new(),
            popup_entries: Vec::new(),
            field: TextFieldState::default(),
            number: NumberFieldState::default().with_hidden_stepper(true),
            field_target: None,
            area: AreaField::default(),
            surface: Surface::default(),
            widgets: widgets::Widgets::default(),
            dialog_list: ListViewState::new(0, SelectionMode::None),
            properties: Properties::default(),
            menu_bar: MenuBarState::new(),
            menu_entries: Vec::new(),
            project_tabs: TabsState::new().with_compact(true).with_quiet(true),
            scene_tabs: TabsState::new().with_compact(true).with_quiet(true),
            seek: SliderState::default(),
            panels: Vec::new(),
        }
    }
}

impl ShellApp<'_> {
    pub(super) fn switch_window(&mut self, key: WindowKey) {
        if key == self.window {
            return;
        }
        let Some(mut pane) = self.parked.remove(&key) else {
            return;
        };
        self.swap_pane(&mut pane);
        self.parked.insert(self.window, pane);
        self.window = key;
    }

    const fn swap_pane(&mut self, pane: &mut Pane) {
        swap(&mut self.chrome, &mut pane.chrome);
        swap(&mut self.ui, &mut pane.ui);
        swap(&mut self.editing, &mut pane.editing);
        swap(&mut self.popup, &mut pane.popup);
        swap(&mut self.popup_entries, &mut pane.popup_entries);
        swap(&mut self.field, &mut pane.field);
        swap(&mut self.number, &mut pane.number);
        swap(&mut self.field_target, &mut pane.field_target);
        swap(&mut self.area, &mut pane.area);
        swap(&mut self.surface, &mut pane.surface);
        swap(&mut self.widgets, &mut pane.widgets);
        swap(&mut self.dialog_list, &mut pane.dialog_list);
        swap(&mut self.properties, &mut pane.properties);
        swap(&mut self.menu_bar, &mut pane.menu_bar);
        swap(&mut self.menu_entries, &mut pane.menu_entries);
        swap(&mut self.project_tabs, &mut pane.project_tabs);
        swap(&mut self.scene_tabs, &mut pane.scene_tabs);
        swap(&mut self.seek, &mut pane.seek);
        swap(&mut self.panels, &mut pane.panels);
    }

    const fn dialog_key(&self) -> WindowKey {
        WindowKey(DIALOGS + self.dialogs)
    }

    /// 起動時のランチャーを表示中か。その間は編集画面も子ウィンドウも出さない。
    pub(super) fn launching(&self) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|dialog| dialog.kind == DialogKind::Launcher)
    }

    pub(super) fn child_windows(&mut self) -> Vec<ChildWindow> {
        if self.launching() {
            return Vec::new();
        }
        self.sync_curve();
        let title = format!("{} - Zexium", self.workspace().active().name());
        let mut children: Vec<ChildWindow> = self
            .layout
            .shells()
            .iter()
            .filter(|shell| shell.id != 0)
            .map(|shell| ChildWindow {
                key: shell_key(shell.id),
                title: title.clone(),
                size: shell.size,
                modal: false,
                owned: false,
                position: shell.position,
            })
            .collect();
        if self.curve.is_some() {
            children.push(ChildWindow {
                key: CURVE,
                title: tr("曲線"),
                size: CURVE_SIZE,
                modal: false,
                owned: true,
                position: None,
            });
        }
        for panel in self.store.state().extensions.borrow().open_panels() {
            let next = WindowKey(PANELS + self.panel_keys.len() as u64);
            let key = *self.panel_keys.entry(panel.id.to_owned()).or_insert(next);
            children.push(ChildWindow {
                key,
                title: panel.title.to_owned(),
                size: extensions::panel_size(panel.buttons.len()),
                modal: false,
                owned: true,
                position: None,
            });
        }
        if let Some(dialog) = &self.dialog {
            children.push(ChildWindow {
                key: self.dialog_key(),
                title: dialog.title().to_owned(),
                size: dialog.size(),
                modal: true,
                owned: true,
                position: None,
            });
        }
        children.retain(|child| self.prepare_pane(child.key));
        children
    }

    /// `key` の表示状態を用意する。用意できないウィンドウは開かない。
    fn prepare_pane(&mut self, key: WindowKey) -> bool {
        if key == self.window || self.parked.contains_key(&key) {
            return true;
        }
        match FontSystem::system() {
            Ok(fonts) => {
                self.parked.insert(key, Pane::new(fonts));
                true
            }
            Err(error) => {
                eprintln!("[Zexium] ウィンドウを開けません: {error}");
                false
            }
        }
    }

    pub(super) fn close_child(&mut self, key: WindowKey) {
        if let Some(id) = shell_of(key) {
            self.layout.remove_shell(id);
            self.save_layout();
        } else if key == CURVE {
            self.close_curve();
        } else if key == self.dialog_key() {
            self.dialog = None;
        } else if let Some((id, _)) = self.panel_keys.iter().find(|&(_, &panel)| panel == key) {
            let id = id.clone();
            self.send(Event::Extension(Call::TogglePanel(id)));
        }
    }

    pub(super) fn drop_pane(&mut self, key: WindowKey) {
        if key == self.window {
            self.switch_window(WindowKey::MAIN);
        }
        self.parked.remove(&key);
        self.preview.forget(key);
    }

    /// 曲線の編集画面が選ばれているか。
    pub(super) fn in_curve_window(&self) -> bool {
        self.window == CURVE
    }

    pub(super) fn child_screen(&mut self, [w, h]: [f32; 2]) -> View {
        let style = self.style();
        let field = match self.input_slot() {
            Slot::Number => self.number.view(style.theme, style.scale),
            _ => self.field.view(style.theme, style.scale),
        };
        let field = self.target_widget(self.input_slot(), field);
        let area = View::empty();
        let dialog_key = self.dialog_key();
        let launching = self.launching();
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
                param: None,
                view: &area,
            },
        };
        let model = self.store.state();
        let workspace = &model.workspace;
        let content = if self.window == CURVE {
            self.curve.as_mut().map(|editor| {
                let world = workspace.active().world();
                let graph_w = (w - VALUES_W).max(0.0);
                let graph = editor.view(&mut painter, world, [0.0, 0.0, graph_w, h]);
                let presets: Vec<_> = workspace
                    .curve_presets()
                    .map(|(name, curve)| (name.to_owned(), curve.to_owned()))
                    .collect();
                let values = self.properties.view(
                    &mut painter,
                    world,
                    Some((editor, &presets)),
                    [graph_w, 0.0, VALUES_W, h],
                );
                View::boxed().size(w, h).with(graph).with(values)
            })
        } else if self.window == dialog_key || launching {
            self.dialog.as_mut().map(|dialog| {
                let query = (self.field_target == Some(Target::Field(0)))
                    .then_some(self.field.input.text.as_str());
                dialog.view(
                    &mut painter,
                    workspace,
                    query,
                    &mut self.dialog_list,
                    [w, h],
                )
            })
        } else {
            self.panel_keys
                .iter()
                .find(|&(_, &key)| key == self.window)
                .map(|(id, _)| extensions::panel(&mut painter, model, id, w))
        };
        self.surface = surface;
        self.panels = if self.window == CURVE {
            vec![(
                Panel::Properties,
                [(w - VALUES_W).max(0.0), 0.0, VALUES_W, h],
            )]
        } else {
            Vec::new()
        };
        View::boxed()
            .size(w, h)
            .fill(style.panel())
            .target(contixion::widget::WidgetId::new(Slot::Surface, None).tag())
            .with_all(content)
    }
}
