//! 画面の構成と、入力から操作への変換。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use contixion::core::{Effect, EffectRunner, Reducer, Store};
use contixion::editing::Editing;
use contixion::host::Ui;
use contixion::platform::{Waker, WindowKey};
use contixion::shell::Chrome;
use contixion::text::FontSystem;
use contixion::tokens::{Scale, Theme};
use contixion::widget::ScrollHost;
use contixion::widgets::{
    ContextMenuState, ListViewState, MenuBarState, NumberFieldState, SliderState, SplitViewState,
    TabsState, TextFieldState,
};
use zexium_actions::{AnyAction, SessionAction, TrackRef};
use zexium_easing_standard::CurvePath;
use zexium_extensions::Extensions;
use zexium_session::Workspace;

use crate::command::{Entry, Picked};
use crate::control::{AreaField, Target};
use crate::curve::CurveEditor;
use crate::dialog::Dialog;
use crate::menus;
use crate::preview::{Gizmo, Preview};
use crate::properties::Properties;
use crate::style::Style;
use crate::surface::{Axis, Surface};
use crate::timeline::{Draft, Placement, Timeline};
use crate::widgets;

mod commands;
mod curve;
mod edit;
pub(crate) mod extensions;
mod host;
mod pointer;
mod screen;
mod windows;

use screen::{menu_of, tab_of};
use windows::Pane;

const MENU_H: f32 = 32.0;
const TAB_H: f32 = 36.0;
/// 再生操作のうち、シークバー以外が使う幅。
const TRANSPORT_FIXED: f32 = 480.0;
const TRANSPORT_H: f32 = 38.0;
const STATUS_H: f32 = 22.0;
const SPLIT: f32 = 5.0;
/// クリックとドラッグを分ける距離。
const DRAG_START: f32 = 3.0;
const MARQUEE_START: f32 = 6.0;
const MENU_MAX_H: f32 = 420.0;

/// 画面の状態を変える出来事。
pub(crate) enum Event {
    User(AnyAction),
    /// 画面側の理由で行わなかった編集。
    Refuse(String),
    Extension(extensions::Call),
    /// 再生と自動保存を現在時刻まで進める。
    Tick(Instant),
}

/// 編集の適用先と、最後の編集の失敗。
pub(crate) struct Model {
    workspace: Workspace,
    error: Option<String>,
    /// 描画中にも拡張を呼ぶため、内部可変で持つ。
    pub(crate) extensions: RefCell<Extensions>,
    /// 拡張からの通知。次の操作まで表示する。
    notice: Option<String>,
}

pub(crate) struct Apply;

impl Reducer for Apply {
    type State = Model;
    type Action = Event;

    fn reduce(&mut self, state: &mut Model, action: Event) -> Effect<Event> {
        let touched = match &action {
            Event::User(AnyAction::Property(action)) => Some(action.object_id()),
            _ => None,
        };
        if !matches!(action, Event::Tick(_)) {
            state.notice = None;
        }
        match action {
            Event::User(action) => {
                // まとまりの区切りは編集ではないため、その前の失敗の表示を残す。
                let marker = matches!(
                    action,
                    AnyAction::Session(SessionAction::BeginEditGroup | SessionAction::EndEditGroup)
                );
                let error = state.workspace.apply(action).err();
                if !marker || error.is_some() {
                    state.error = error;
                }
            }
            Event::Refuse(reason) => state.error = Some(reason),
            Event::Extension(call) => state.call(call),
            Event::Tick(now) => state.workspace.tick(now),
        }
        let extensions = state.extensions.get_mut();
        extensions.observe(&mut state.workspace, touched);
        if let Some(toast) = extensions.take_toasts().pop() {
            state.notice = Some(toast);
        }
        Effect::none()
    }
}

/// 非同期の処理を持たない `Store` の実行器。
struct Inline;

impl EffectRunner<Event> for Inline {
    fn run(&self, _effect: Effect<Event>, _send: Arc<dyn Fn(Event) + Send + Sync>) {}
}

/// 押下から解放までの操作。編集は `at` までの移動から求める。
enum Drag {
    /// 解放した位置にも同じ項目があれば実行する。
    Ruler,
    /// 目盛の上で範囲を選ぶ。始点のフレーム。
    Range(i32),
    Clips {
        starts: Vec<(usize, Placement)>,
        from: [f32; 2],
        grabbed: (i32, i32),
        /// つかんだオブジェクトと、その内容の座標。
        lift: (usize, [f32; 2]),
        /// 後続を連れて、同じレイヤー内を動く。
        ripple: bool,
        moved: bool,
    },
    Trim {
        id: usize,
        start: Placement,
        end: bool,
    },
    Marquee {
        from: [f32; 2],
        keep: Vec<usize>,
        moved: bool,
    },
    TimelineBar {
        axis: Axis,
        last: [f32; 2],
    },
    Key {
        target: TrackRef,
        span: (i32, i32),
        bar: [f32; 2],
        frame: i32,
    },
    Gizmo(Box<Gizmo>),
}

pub struct ShellApp {
    scale: Scale,
    chrome: Chrome,
    ui: Ui<Slot>,
    editing: Editing,
    store: Store<Apply>,
    menu_bar: MenuBarState,
    menu_entries: Vec<(String, Vec<Entry>)>,
    popup: ContextMenuState,
    popup_entries: Vec<Entry>,
    field: TextFieldState,
    number: NumberFieldState,
    /// `field` か `number` が編集している値。
    field_target: Option<Target>,
    /// 選択中のテキストの本文。
    area: AreaField,
    surface: Surface,
    widgets: widgets::Widgets,
    project_tabs: TabsState,
    scene_tabs: TabsState,
    drag: Option<Drag>,
    /// `chrome` や `ui` などの表示状態が対象にしているウィンドウ。
    window: WindowKey,
    /// 選んでいないウィンドウの表示状態。
    parked: HashMap<WindowKey, Pane>,
    panel_keys: HashMap<String, WindowKey>,
    /// 開いたダイアログの数。
    dialogs: u64,
    /// 開いている曲線の編集画面。
    curve: Option<CurveEditor>,
    curve_clipboard: Option<CurvePath>,
    draft: Draft,
    dialog: Option<Dialog>,
    dialog_list: ListViewState,
    timeline: Timeline,
    preview: Preview,
    properties: Properties,
    shown: menus::Shown,
    timeline_h: f32,
    properties_w: f32,
    seek: SliderState,
    rows: SplitViewState,
    columns: SplitViewState,
    viewport: [f32; 2],
    /// 再生中に再生位置を追うか。手動の送りで止まる。
    follow: bool,
    waker: Waker,
    /// 数値欄のドラッグが履歴をまとめ始めたか。
    scrubbing: bool,
    picks: (Sender<Picked>, Receiver<Picked>),
    waves: HashSet<PathBuf>,
    title: String,
    quit: bool,
}

contixion::editor_fields!(ShellApp, editing, chrome, scale);

contixion::widget_slots!(ShellApp, ui, pub enum Slot {
    Surface [Canvas],
    Buttons => widgets.buttons.pool,
    Actions => widgets.actions.pool,
    Checks => widgets.checks.pool,
    Headers => widgets.headers.pool,
    ProjectTabs => project_tabs,
    SceneTabs => scene_tabs,
    MenuBar => menu_bar [Layer, Keyboard],
    Popup => popup [Layer],
    Field => field [Text, Ime],
    Number => number [Text],
    Numbers => widgets.numbers.pool [Drag],
    Swatches => widgets.swatches.pool,
    ColorAreas => widgets.areas.pool [Drag],
    Hues => widgets.hues.pool [Drag],
    Choices => widgets.choices.pool,
    Area => area.state [Text, Ime],
    PropertiesScroll => properties.scroll,
    DialogList => dialog_list [Virtual],
    Seek => seek [Drag],
    Rows => rows [Drag],
    Columns => columns [Drag],
}
menus {
    Choices => widgets.choice_menu,
}
scrolls [
    ScrollHost::embedded(Slot::PropertiesScroll),
    ScrollHost::window(Slot::DialogList),
]);

impl ShellApp {
    #[must_use]
    pub fn new(
        fonts: FontSystem,
        workspace: Workspace,
        extensions: Extensions,
        waker: Waker,
    ) -> Self {
        zexium_media_runtime::cache::global().set_redraw_handle(waker.clone().into_fn());
        let model = Model {
            workspace,
            error: None,
            extensions: RefCell::new(extensions),
            notice: None,
        };
        let Pane {
            chrome,
            ui,
            editing,
            popup,
            popup_entries,
            field,
            number,
            field_target,
            area,
            surface,
            widgets,
            dialog_list,
            properties,
        } = Pane::new(fonts);
        Self {
            scale: Scale::Desktop,
            chrome,
            ui,
            editing,
            window: WindowKey::MAIN,
            parked: HashMap::new(),
            panel_keys: HashMap::new(),
            dialogs: 0,
            store: Store::new(Apply, model, Arc::new(Inline)),
            menu_bar: MenuBarState::new(),
            menu_entries: Vec::new(),
            popup,
            popup_entries,
            field,
            number,
            field_target,
            area,
            surface,
            widgets,
            project_tabs: TabsState::new().with_compact(true).with_quiet(true),
            scene_tabs: TabsState::new().with_compact(true).with_quiet(true),
            drag: None,
            curve: None,
            curve_clipboard: None,
            draft: Draft::default(),
            dialog: None,
            dialog_list,
            timeline: Timeline::default(),
            preview: Preview::default(),
            properties,
            shown: menus::Shown {
                timeline: true,
                properties: true,
            },
            timeline_h: 320.0,
            properties_w: 360.0,
            seek: SliderState::default(),
            rows: SplitViewState::default(),
            columns: SplitViewState::default().with_horizontal(false),
            viewport: [0.0; 2],
            follow: true,
            waker,
            scrubbing: false,
            picks: channel(),
            waves: HashSet::new(),
            title: String::new(),
            quit: false,
        }
    }

    fn workspace(&self) -> &Workspace {
        &self.store.state().workspace
    }

    fn style(&self) -> Style {
        Style {
            theme: if self.workspace().settings().theme_dark {
                Theme::Dark
            } else {
                Theme::Light
            },
            scale: self.scale,
        }
    }

    fn send(&mut self, event: Event) {
        self.store.send(event);
        self.store.drain();
    }
}
