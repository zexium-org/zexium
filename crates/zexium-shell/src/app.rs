//! 画面の構成と、入力から操作への変換。

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use contixion::app::Lap;
use contixion::canvas::{CanvasEvent, CanvasInput};
use contixion::core::{Effect, EffectRunner, Reducer, Store};
use contixion::editing::{Editing, Editor};
use contixion::host::{MenuLayers, Ui};
use contixion::icons::IconName;
use contixion::input::{Input, Key, PointerButton};
use contixion::item::TAB_CLOSE;
use contixion::platform::{Cursor, Waker, Window};
use contixion::shell::{Chrome, Parts, Shell};
use contixion::text::FontSystem;
use contixion::tokens::{Scale, Theme};
use contixion::widget::ScrollHost;
use contixion::widget::{Hit, PointerEvent, Widgets};
use contixion::widgets::view::View;
use contixion::widgets::{
    ContextMenuState, ListViewState, MenuBarState, MenuState, NumberFieldState, ProgressBarState,
    ScrollViewAction, SelectionMode, SliderState, SplitViewState, TabItem, TabsState,
    TextFieldState,
};
use zexium_actions::{
    Action, AnyAction, CommandId, PropertyAction, SessionAction, SettingsAction, TimelineAction,
    TrackDragKind, TrackRef,
};
use zexium_infra::localization::tr;
use zexium_session::Workspace;

use crate::color::Hsv;
use crate::command::{Command, Entry, Pick, Picked, command_at, items};
use crate::control::{AreaField, EditingArea, EditingField, NumberSpec, Painter, Setting, Target};
use crate::dialog::{After, Dialog, DialogKind};
use crate::export::Exporter;
use crate::menus;
use crate::preview::{self, Gizmo, Held, Preview};
use crate::properties::{Param, Properties, set_actions};
use crate::shortcuts;
use crate::style::{ERROR, Style};
use crate::surface::{Axis, Part, Surface};
use crate::timeline::{Draft, MIN_DURATION, Placement, Timeline, snap};
use crate::tracking;
use crate::widgets;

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
    /// 再生と自動保存を現在時刻まで進める。
    Tick(Instant),
}

/// 編集の適用先と、最後の編集の失敗。
pub(crate) struct Model {
    workspace: Workspace,
    error: Option<String>,
}

pub(crate) struct Apply;

impl Reducer for Apply {
    type State = Model;
    type Action = Event;

    fn reduce(&mut self, state: &mut Model, action: Event) -> Effect<Event> {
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
            Event::Tick(now) => state.workspace.tick(now),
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
    Gizmo(Gizmo),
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
    pub fn new(fonts: FontSystem, workspace: Workspace, waker: Waker) -> Self {
        zexium_media_runtime::cache::global().set_redraw_handle(waker.clone().into_fn());
        let model = Model {
            workspace,
            error: None,
        };
        Self {
            scale: Scale::Desktop,
            chrome: Chrome::new(fonts),
            ui: Ui::new(MenuLayers::declared()),
            editing: Editing::new(),
            store: Store::new(Apply, model, Arc::new(Inline)),
            menu_bar: MenuBarState::new(),
            menu_entries: Vec::new(),
            popup: ContextMenuState::new(),
            popup_entries: Vec::new(),
            field: TextFieldState::default(),
            number: NumberFieldState::default().with_hidden_stepper(true),
            field_target: None,
            area: AreaField::default(),
            surface: Surface::default(),
            widgets: widgets::Widgets::default(),
            project_tabs: TabsState::new().with_compact(true).with_quiet(true),
            scene_tabs: TabsState::new().with_compact(true).with_quiet(true),
            drag: None,
            draft: Draft::default(),
            dialog: None,
            dialog_list: ListViewState::new(0, SelectionMode::None),
            timeline: Timeline::default(),
            preview: Preview::default(),
            properties: Properties::default(),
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

    /// 編集を適用する。成功したら `true`。
    fn act(&mut self, action: AnyAction) -> bool {
        self.send(Event::User(action));
        self.store.state().error.is_none()
    }

    fn act_all(&mut self, actions: Vec<AnyAction>) -> bool {
        let mut done = true;
        for action in actions {
            done = done && self.act(action);
        }
        done
    }

    fn timeline_act(&mut self, action: TimelineAction) {
        self.act(AnyAction::Timeline(action));
    }

    /// 押している彩度と明度の面か色相の帯の値を色へ反映する。
    fn drag_color(&mut self, slot: Slot) {
        let picked = if slot == Slot::Hues {
            let bank = &self.widgets.hues;
            bank.pool.held().and_then(|index| {
                let drag = bank.payload(index)?;
                let h = bank.pool.get(index)?.value() * 360.0;
                Some((Hsv { h, ..drag.hsv }, drag))
            })
        } else {
            let bank = &self.widgets.areas;
            bank.pool.held().and_then(|index| {
                let drag = bank.payload(index)?;
                let area = bank.pool.get(index)?;
                let (s, v) = (area.x(), area.y());
                Some((Hsv { s, v, ..drag.hsv }, drag))
            })
        };
        let Some((hsv, drag)) = picked else {
            return;
        };
        self.properties.pick(hsv);
        if hsv.to_rgb() == drag.hsv.to_rgb() {
            return;
        }
        if !std::mem::replace(&mut self.scrubbing, true) {
            self.begin_group();
        }
        let [r, g, b] = hsv.to_rgb();
        self.set(&drag.target, Setting::Color([r, g, b, drag.alpha]));
    }

    fn begin_group(&mut self) {
        self.act(AnyAction::Session(SessionAction::BeginEditGroup));
    }

    fn end_group(&mut self) {
        self.act(AnyAction::Session(SessionAction::EndEditGroup));
    }

    /// `actions` を 1 件の履歴にする。
    fn group(&mut self, actions: Vec<AnyAction>) {
        self.begin_group();
        self.act_all(actions);
        self.end_group();
    }

    fn held(&self) -> Held {
        let keys = self.ui.modifiers;
        Held {
            ctrl: keys.ctrl || keys.logo,
            shift: keys.shift,
            alt: keys.alt,
        }
    }

    fn locked(&self, layer: i32) -> bool {
        usize::try_from(layer)
            .ok()
            .and_then(|index| {
                let states = self.workspace().active().world().layer_states();
                states.get(index).copied()
            })
            .is_some_and(|(_, locked)| locked)
    }

    fn scene_at(&self, index: usize) -> Option<i32> {
        let scenes = self.workspace().active().world().scenes();
        scenes.get(index).map(|scene| scene.id)
    }

    fn placement(&self, id: usize) -> Option<Placement> {
        let id = i32::try_from(id).ok()?;
        self.workspace()
            .active()
            .world()
            .get_timeline_objects()
            .iter()
            .find(|object| object.id == id)
            .map(|object| Placement {
                start: object.start_frame,
                end: object.end_frame,
                layer: object.layer,
            })
    }
}

/// 操作の実行。
impl ShellApp {
    fn open_popup(&mut self, entries: Vec<Entry>) {
        if entries.is_empty() {
            return;
        }
        let mut menu = menu_of(&entries);
        menu.max_height = Some(MENU_MAX_H);
        self.popup = ContextMenuState::new().with_menu(menu);
        self.popup_entries = entries;
        let at = self.ui.pointer_at();
        self.open_surface(Slot::Popup, at);
    }

    fn run(&mut self, window: &Window, command: Command) {
        match command {
            Command::Act(AnyAction::Command(action)) => self.command(window, action),
            Command::Act(action) => {
                let opened = matches!(
                    action,
                    AnyAction::Session(SessionAction::OpenProject { .. })
                        | AnyAction::Property(
                            PropertyAction::AddEffect { .. }
                                | PropertyAction::AddAudioPlugin { .. }
                        )
                );
                if self.act(action) && opened {
                    self.dialog = None;
                }
            }
            Command::Group(actions) => self.group(actions),
            Command::Set(target, setting) => self.set(&target, setting),
            Command::Dialog(kind) => self.open_dialog(window, kind),
            Command::Submit => self.submit(),
            Command::CloseDialog => self.dialog = None,
            Command::Pick(pick) => self.pick(pick),
            Command::Track { id, index } => {
                if let Some(actions) = self.placement(id).and_then(|placement| {
                    let (device, queue) = self.chrome.gpu()?;
                    let world = self.workspace().active().world();
                    let gpu = (device.clone(), queue.clone());
                    Some(tracking::analyze(gpu, world, id, index, placement))
                }) {
                    self.group(actions);
                }
            }
            Command::CloseProject(index) => {
                let dirty = self.workspace().projects().get(index).map(|p| p.dirty());
                if dirty == Some(true) {
                    self.open_dialog(window, DialogKind::Unsaved(After::CloseTab(index)));
                } else {
                    self.finish(After::CloseTab(index));
                }
            }
            Command::Resolve { after, save } => {
                self.dialog = None;
                if !save || self.save_before(after) {
                    self.finish(after);
                }
            }
            Command::SceneMenu(id) => {
                let entries = menus::scene(self.workspace().active().world(), id);
                self.open_popup(entries);
            }
            Command::ZoomMenu => {
                let entries = menus::zoom(self.workspace().active().world());
                self.open_popup(entries);
            }
            Command::ToggleSection(section) => self.properties.toggle(section),
            Command::PickColor { target, end } => self.properties.toggle_color(target, end),
            Command::EasingMenu(target) => {
                let entries = menus::easing(self.workspace().active().world(), &target);
                self.open_popup(entries);
            }
            Command::StackMenu {
                id,
                index,
                count,
                plugin,
            } => self.open_popup(menus::stack(id, index, count, plugin)),
            Command::Capture(id) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.capture = Some(id);
                }
            }
            Command::SelectAll => {
                let objects = self.workspace().active().world().get_timeline_objects();
                let ids = objects
                    .iter()
                    .filter(|object| !self.locked(object.layer))
                    .filter_map(|object| usize::try_from(object.id).ok())
                    .collect();
                self.timeline_act(TimelineAction::SelectObjects { ids });
            }
        }
    }

    fn command(&mut self, window: &Window, action: Action) {
        let kind = match action {
            Action::OpenProject => DialogKind::Open,
            Action::SaveProjectAs => DialogKind::SaveAs,
            Action::ExportMedia => DialogKind::Export,
            Action::ShowSystemSettings => DialogKind::System,
            Action::ShowProjectSettings => DialogKind::Project,
            Action::ShowSceneSettings => {
                DialogKind::Scene(Some(self.workspace().active().world().active_scene()))
            }
            Action::ShowKeybindings => DialogKind::Keys,
            Action::Quit => return self.ask_quit(),
            Action::CloseProjectTab => {
                let index = self.workspace().active_index();
                return self.run(window, Command::CloseProject(index));
            }
            Action::ShowTimeline => {
                self.shown.timeline = !self.shown.timeline;
                return;
            }
            Action::ShowProperties => {
                self.shown.properties = !self.shown.properties;
                return;
            }
            Action::ShowPreview => {
                let show = !self.shown.timeline && !self.shown.properties;
                self.shown.timeline = show;
                self.shown.properties = show;
                return;
            }
            Action::DeleteSelected | Action::Cut | Action::SplitAtPlayhead | Action::Duplicate
                if self.selection_locked() =>
            {
                self.send(Event::Refuse(tr("ロック中のレイヤーです")));
                return;
            }
            _ => {
                self.follow = self.follow || action == Action::TogglePlay;
                self.act(AnyAction::Command(action));
                return;
            }
        };
        self.open_dialog(window, kind);
    }

    fn selection_locked(&self) -> bool {
        self.workspace()
            .active()
            .selection()
            .into_iter()
            .filter_map(|id| self.placement(id))
            .any(|place| self.locked(place.layer))
    }

    fn open_dialog(&mut self, window: &Window, kind: DialogKind) {
        self.focus(window, None);
        self.dialog_list = ListViewState::new(0, SelectionMode::None);
        self.dialog = Some(Dialog::new(kind, self.workspace()));
    }

    fn ask_quit(&mut self) {
        if self.workspace().projects().iter().any(|p| p.dirty()) {
            self.dialog = Some(Dialog::new(
                DialogKind::Unsaved(After::Quit),
                self.workspace(),
            ));
        } else {
            self.quit = true;
        }
    }

    fn finish(&mut self, after: After) {
        match after {
            After::Quit => self.quit = true,
            After::CloseTab(index) if self.workspace().projects().len() == 1 => {
                // タブは 1 つ以上必要なため、空のものと入れ替える。
                if self.act(AnyAction::Command(Action::NewProject)) {
                    self.act(AnyAction::Session(SessionAction::CloseProjectTab { index }));
                }
            }
            After::CloseTab(index) => {
                self.act(AnyAction::Session(SessionAction::CloseProjectTab { index }));
            }
        }
    }

    /// `after` で失われる編集を保存する。全て保存できたら `true`。
    fn save_before(&mut self, after: After) -> bool {
        let current = self.workspace().active_index();
        let targets: Vec<usize> = match after {
            After::CloseTab(index) => vec![index],
            After::Quit => (0..self.workspace().projects().len())
                .filter(|&index| self.workspace().projects()[index].dirty())
                .collect(),
        };
        let saved = targets.into_iter().all(|index| {
            self.act(AnyAction::Session(SessionAction::SwitchProjectTab {
                index,
            })) && self.act(AnyAction::Command(Action::SaveProject))
        });
        if saved {
            self.act(AnyAction::Session(SessionAction::SwitchProjectTab {
                index: current,
            }));
        }
        saved
    }

    fn submit(&mut self) {
        let Some(dialog) = &self.dialog else {
            return;
        };
        let export = dialog.kind == DialogKind::Export;
        let result = dialog.submit(self.workspace()).and_then(|actions| {
            self.act_all(actions)
                .then_some(())
                .ok_or_else(|| self.store.state().error.clone().unwrap_or_default())
        });
        match result {
            Ok(()) => {
                self.dialog = None;
                if export && let Some((device, queue)) = self.chrome.gpu() {
                    let host = Exporter::new(device.clone(), queue.clone());
                    self.workspace().start_exports(Arc::new(host));
                }
            }
            Err(error) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.error = Some(error);
                }
            }
        }
    }

    fn set(&mut self, target: &Target, setting: Setting) {
        let number = match setting {
            Setting::Number(value) => value,
            _ => 0.0,
        };
        match target {
            Target::Param { param, end } => {
                let world = self.workspace().active().world();
                let actions = set_actions(world, param, *end, setting);
                // 色のように複数の値を持つ入力も 1 件の履歴にする。ドラッグ中は開始済み。
                if actions.len() > 1 && !self.scrubbing {
                    self.group(actions);
                } else {
                    self.act_all(actions);
                }
            }
            Target::Field(index) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.set(*index, setting);
                }
            }
            Target::Speed => {
                // 欄は倍率で表示する。
                let percent = (number * 100.0).round() as i32;
                self.act(AnyAction::Session(SessionAction::SetPlaybackSpeed {
                    percent,
                }));
            }
            Target::Frame => self.timeline_act(TimelineAction::Seek {
                frame: number as i32,
            }),
            Target::Zoom => self.zoom_to(menus::set_zoom(number), None),
        }
    }

    /// 倍率を変える。`x` (なければ再生位置) のフレームを画面上で動かさない。
    fn zoom_to(&mut self, action: TimelineAction, x: Option<f32>) {
        let from = self.workspace().active().world().zoom();
        self.timeline_act(action);
        let to = self.workspace().active().world().zoom();
        let x = x.unwrap_or(self.viewport[0] / 2.0);
        self.timeline.rescale(from, to, x);
    }

    /// OS のファイル選択を別のスレッドで開く。結果は `Shell::wake` で受ける。
    fn pick(&self, pick: Pick) {
        let sender = self.picks.0.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let paths = match &pick {
                Pick::Project | Pick::Path { folder: true, .. } => {
                    dialog.pick_folder().into_iter().collect()
                }
                Pick::Path { folder: false, .. } => dialog.pick_file().into_iter().collect(),
                Pick::Media { .. } => dialog.pick_files().unwrap_or_default(),
                Pick::ExportTo => dialog
                    .add_filter("MP4", &["mp4"])
                    .set_file_name("output.mp4")
                    .save_file()
                    .into_iter()
                    .collect(),
            };
            // 受け手が無いのは終了した後だけで、結果は不要になる。
            let _ = sender.send(Picked { pick, paths });
            waker.wake();
        });
    }

    fn picked(&mut self, window: &Window, Picked { pick, paths }: Picked) {
        let Some(first) = paths.first() else {
            return;
        };
        let path = first.to_string_lossy().into_owned();
        match pick {
            Pick::Project => self.run(
                window,
                Command::Act(AnyAction::Session(SessionAction::OpenProject { dir: path })),
            ),
            Pick::Media { frame, layer } => self.add_media(&paths, frame, layer),
            Pick::ExportTo => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.set(0, Setting::Text(path));
                }
            }
            Pick::Path { target, .. } => self.set(&target, Setting::Text(path)),
        }
    }

    /// `paths` を `layer` から下へ 1 行ずつ置く。
    fn add_media(&mut self, paths: &[PathBuf], frame: i32, layer: i32) {
        self.begin_group();
        for (layer, path) in (layer..).zip(paths) {
            self.timeline_act(TimelineAction::AddMedia {
                frame,
                layer,
                path: path.to_string_lossy().into_owned(),
            });
        }
        self.end_group();
    }

    /// 未読込の音声の波形を別のスレッドで作る。
    fn load_waves(&mut self) {
        let world = self.workspace().active().world();
        let missing: Vec<PathBuf> = world
            .get_timeline_objects()
            .into_iter()
            .filter(|object| usize::try_from(object.id).is_ok_and(|id| world.is_audio_object(id)))
            .filter_map(|object| object.media_path)
            .filter(|path| !self.waves.contains(path))
            .collect();
        for path in missing {
            if !self.waves.insert(path.clone()) {
                continue;
            }
            let waker = self.waker.clone();
            std::thread::spawn(
                move || match zexium_media_runtime::loader::decode_audio(&path) {
                    Ok(audio) => {
                        let wave = zexium_media_runtime::waveform::build(&path, &audio);
                        zexium_media_runtime::waveform::insert(wave);
                        waker.wake();
                    }
                    Err(error) => eprintln!("[Zexium] 波形を作成できません: {error}"),
                },
            );
        }
    }
}

/// 文字入力。
impl ShellApp {
    /// 編集中の値が数を受けるか。
    fn is_numeric(&self, target: &Target) -> bool {
        match target {
            Target::Param { param, .. } => param.is_numeric(),
            Target::Field(index) => self.dialog.as_ref().is_some_and(|d| d.is_numeric(*index)),
            Target::Speed | Target::Frame | Target::Zoom => true,
        }
    }

    fn input_slot(&self) -> Slot {
        match &self.field_target {
            Some(target) if self.is_numeric(target) => Slot::Number,
            _ => Slot::Field,
        }
    }

    fn edit(&mut self, window: &Window, target: Target, value: String) {
        self.focus(window, None);
        let numeric = self.is_numeric(&target);
        self.field_target = Some(target);
        let slot = if numeric {
            self.number = NumberFieldState::default().with_hidden_stepper(true);
            Slot::Number
        } else {
            self.field = TextFieldState::default();
            Slot::Field
        };
        self.focus(window, Some(slot));
        self.send_text(slot, contixion::input::TextInputAction::Insert(value));
        self.send_text(slot, contixion::input::TextInputAction::SelectAll);
    }

    fn commit_field(&mut self) {
        let Some(target) = self.field_target.take() else {
            return;
        };
        if !self.is_numeric(&target) {
            let text = std::mem::take(&mut self.field.input.text);
            self.set(&target, Setting::Text(text));
        } else if let Ok(value) = self.number.input.text.trim().parse::<f64>()
            && value.is_finite()
        {
            self.set(&target, Setting::Number(value));
        }
    }

    /// 複数行欄と、その値を一致させる。
    fn sync_area(&mut self) {
        let focused = self.ui.focus == Some(Slot::Area);
        let world = self.workspace().active().world();
        let value = self
            .area
            .param
            .as_ref()
            .and_then(|param| param.area_value(world));
        let written = value.and_then(|value| self.area.reconcile(value, focused));
        if let Some((param, text)) = written {
            self.set(&Target::Param { param, end: false }, Setting::Text(text));
        }
        // 選択から外れた欄は手放し、本文へ戻す。
        let project = self.workspace().active();
        let selected = match project.selection().as_slice() {
            [id] => Some(*id),
            _ => None,
        };
        let world = project.world();
        let kept = self.area.param.as_ref().is_some_and(|param| {
            param.area_object() == selected && param.area_value(world).is_some()
        });
        if kept {
            return;
        }
        let body = selected.and_then(|id| {
            let param = Param::Body(id);
            let value = param.area_value(world)?;
            Some((param, value))
        });
        match body {
            Some((param, value)) => self.area.load(param, value),
            None => self.area.param = None,
        }
    }
}

/// ポインタ操作。
impl ShellApp {
    fn press(&mut self, window: &Window, part: Part, event: CanvasEvent<Slot>, clicks: u32) {
        let at = event.at;
        let project = self.workspace().active();
        let world = project.world();
        let scale = world.zoom();
        self.drag = match part {
            Part::Text { target, value } => {
                self.edit(window, target, value);
                None
            }
            Part::Area(param) => {
                // 先に欄を離れ、前の欄の入力を反映する。
                self.focus(window, None);
                if let Some(value) = param.area_value(self.workspace().active().world()) {
                    self.area.load(param, value);
                    self.focus(window, Some(Slot::Area));
                }
                None
            }
            Part::Preview => {
                let hit = preview::hit(world, self.preview.image, at);
                self.press_preview(hit, at)
            }
            Part::Ruler if event.modifiers.shift => {
                Some(Drag::Range(self.timeline.frame_at(scale, at[0])))
            }
            Part::Ruler => Some(Drag::Ruler),
            Part::Grid => {
                let layer = self.timeline.layer_at(at[1]);
                self.timeline_act(TimelineAction::ClearSelection);
                self.timeline_act(TimelineAction::SelectLayer { layer });
                Some(Drag::Ruler)
            }
            Part::Layer(layer) => {
                self.timeline_act(TimelineAction::SelectLayer { layer });
                self.timeline_act(TimelineAction::ToggleLayerVisible { layer });
                None
            }
            Part::Clip(_) if clicks == 2 => {
                self.shown.properties = true;
                None
            }
            Part::Clip(id) => self.press_clip(id, at),
            Part::ClipEdge { id, end } => {
                self.select(id, false);
                self.placement(id)
                    .map(|start| Drag::Trim { id, start, end })
            }
            Part::TimelineBar(axis) => Some(Drag::TimelineBar { axis, last: at }),
            Part::Key {
                target,
                span,
                bar,
                frame,
            } => Some(Drag::Key {
                target,
                span,
                bar,
                frame,
            }),
            Part::Track { target, span, bar } if clicks == 2 => {
                let frame = track_frame(self.properties_x(), span, bar, at[0]);
                self.act(AnyAction::Property(PropertyAction::InsertKeyframePoint {
                    target,
                    frame,
                }));
                None
            }
            Part::Backdrop
            | Part::Pane
            | Part::DialogBody
            | Part::PropertiesBody
            | Part::Track { .. } => None,
        };
        if matches!(self.drag, Some(Drag::Gizmo(_))) {
            self.begin_group();
        }
        self.drag_to(at);
    }

    fn select(&mut self, id: usize, toggle: bool) {
        let Ok(object) = i32::try_from(id) else {
            return;
        };
        let selected = self.workspace().active().world().is_selected(id);
        if toggle {
            self.timeline_act(TimelineAction::ToggleObjectSelection { id: object });
        } else if !selected {
            self.timeline_act(TimelineAction::SelectObject {
                id: object,
                additive: false,
            });
        }
    }

    fn press_clip(&mut self, id: usize, at: [f32; 2]) -> Option<Drag> {
        let toggle = self.held().ctrl;
        self.select(id, toggle);
        let place = self.placement(id)?;
        self.timeline_act(TimelineAction::SelectLayer { layer: place.layer });
        if toggle || self.locked(place.layer) {
            return None;
        }
        let starts = self
            .workspace()
            .active()
            .selection()
            .into_iter()
            .filter_map(|id| Some((id, self.placement(id)?)))
            .filter(|(_, place)| !self.locked(place.layer))
            .collect();
        let scale = self.workspace().active().world().zoom();
        Some(Drag::Clips {
            starts,
            from: at,
            grabbed: (
                self.timeline.frame_at(scale, at[0]),
                self.timeline.layer_at(at[1]),
            ),
            moved: false,
        })
    }

    fn press_preview(&mut self, hit: Option<preview::Hit>, at: [f32; 2]) -> Option<Drag> {
        let held = self.held();
        let Some(hit) = hit else {
            self.timeline_act(TimelineAction::ClearSelection);
            return None;
        };
        if let preview::Hit::Object(id) = hit {
            self.select(id, held.ctrl && !held.alt);
        }
        let world = self.workspace().active().world();
        Gizmo::grab(world, self.preview.image, hit, at, held).map(Drag::Gizmo)
    }

    fn press_secondary(&mut self, part: Part, at: [f32; 2]) {
        let project = self.workspace().active();
        let world = project.world();
        let entries = match part {
            Part::Layer(layer) => menus::layer(world, layer),
            Part::Clip(id) | Part::ClipEdge { id, .. } => {
                self.select(id, false);
                menus::clip(self.workspace(), id)
            }
            Part::Grid => {
                let keep = if self.held().ctrl {
                    project.selection()
                } else {
                    Vec::new()
                };
                self.drag = Some(Drag::Marquee {
                    from: at,
                    keep,
                    moved: false,
                });
                return;
            }
            Part::Key { target, frame, .. } => menus::key(&target, frame),
            Part::Track { target, .. } => menus::easing(world, &target),
            Part::Preview => {
                let grabbed = Gizmo::grab_camera(world, self.preview.image, at, self.held());
                if let Some(gizmo) = grabbed {
                    self.drag = Some(Drag::Gizmo(gizmo));
                    self.begin_group();
                    return;
                }
                match preview::hit(world, self.preview.image, at) {
                    Some(preview::Hit::Object(id)) => {
                        self.select(id, false);
                        menus::preview(self.workspace().active().world(), id)
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        };
        self.open_popup(entries);
    }

    /// つかんでいるものを `at` へ動かす。
    fn drag_to(&mut self, at: [f32; 2]) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let shift = self.ui.modifiers.shift;
        match &mut drag {
            Drag::Key { .. } => {}
            Drag::Ruler => {
                let world = self.workspace().active().world();
                let frame = self.timeline.frame_at(world.zoom(), at[0]);
                self.timeline_act(TimelineAction::Seek { frame });
            }
            Drag::Range(from) => {
                let world = self.workspace().active().world();
                let to = self.timeline.frame_at(world.zoom(), at[0]);
                let range = (*from != to).then(|| ((*from).min(to), (*from).max(to)));
                self.timeline_act(TimelineAction::SetSelectionRange { range });
            }
            Drag::Clips {
                starts,
                from,
                grabbed,
                moved,
            } => {
                *moved = *moved || (at[0] - from[0]).hypot(at[1] - from[1]) >= DRAG_START;
                if *moved {
                    self.draft.clips = self.moved_clips(starts, *grabbed, at, !shift);
                }
            }
            Drag::Trim { id, start, end } => {
                let place = self.trimmed(*id, *start, *end, at[0], !shift);
                self.draft.clips = [(*id, place)].into();
            }
            Drag::Marquee { from, moved, .. } => {
                *moved = *moved || (at[0] - from[0]).hypot(at[1] - from[1]) >= MARQUEE_START;
                self.draft.marquee = moved.then_some([*from, at]);
            }
            Drag::TimelineBar { axis, last } => {
                let delta = match axis {
                    Axis::Horizontal => at[0] - last[0],
                    Axis::Vertical => at[1] - last[1],
                };
                self.timeline.drag_bar(*axis, delta);
                self.follow = false;
                *last = at;
            }
            Drag::Gizmo(gizmo) => {
                if at != gizmo.start() {
                    let actions = gizmo.drag(self.workspace().active().world(), at);
                    self.act_all(actions);
                }
            }
        }
        self.drag = Some(drag);
    }

    /// `grabbed` (フレーム, レイヤー) をつかんで `at` へ運んだ配置。
    fn moved_clips(
        &self,
        starts: &[(usize, Placement)],
        grabbed: (i32, i32),
        at: [f32; 2],
        snaps: bool,
    ) -> std::collections::HashMap<usize, Placement> {
        let world = self.workspace().active().world();
        let layers = i32::try_from(world.layer_states().len()).unwrap_or(1);
        let first = starts
            .iter()
            .map(|(_, place)| place.start)
            .min()
            .unwrap_or(0);
        let top = starts
            .iter()
            .map(|(_, place)| place.layer)
            .min()
            .unwrap_or(0);
        let bottom = starts
            .iter()
            .map(|(_, place)| place.layer)
            .max()
            .unwrap_or(0);
        let mut frames = self.timeline.frame_at(world.zoom(), at[0]) - grabbed.0;
        if snaps {
            let ids: Vec<usize> = starts.iter().map(|(id, _)| *id).collect();
            let edges: Vec<i32> = starts
                .iter()
                .flat_map(|(_, place)| [place.start + frames, place.end + frames])
                .collect();
            frames += snap(world, &ids, &edges);
        }
        let frames = frames.max(-first);
        let rows = (self.timeline.layer_at(at[1]) - grabbed.1).clamp(-top, layers - 1 - bottom);
        starts
            .iter()
            .map(|&(id, place)| {
                (
                    id,
                    Placement {
                        start: place.start + frames,
                        end: place.end + frames,
                        layer: place.layer + rows,
                    },
                )
            })
            .collect()
    }

    fn trimmed(&self, id: usize, start: Placement, end: bool, x: f32, snaps: bool) -> Placement {
        let world = self.workspace().active().world();
        let mut frame = self.timeline.frame_at(world.zoom(), x);
        if snaps {
            frame += snap(world, &[id], &[frame]);
        }
        if end {
            Placement {
                end: frame.max(start.start + MIN_DURATION),
                ..start
            }
        } else {
            Placement {
                start: frame.min(start.end - MIN_DURATION).max(0),
                ..start
            }
        }
    }

    fn release(&mut self, at: [f32; 2]) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let clips = std::mem::take(&mut self.draft.clips);
        let marquee = self.draft.marquee.take();
        let ripple = self.workspace().ripple();
        match drag {
            Drag::Gizmo(_) => self.end_group(),
            Drag::Clips {
                starts,
                moved: true,
                ..
            } => {
                let changed = starts
                    .iter()
                    .any(|(id, place)| clips.get(id).is_some_and(|new| new != place));
                if !changed {
                    return;
                }
                if let ([(id, _)], true) = (starts.as_slice(), ripple)
                    && let Some(place) = clips.get(id)
                {
                    self.timeline_act(TimelineAction::MoveObject {
                        id: *id,
                        start_frame: place.start,
                        layer: place.layer,
                        ripple,
                    });
                } else {
                    let placements = clips
                        .into_iter()
                        .map(|(id, place)| (id, place.start, place.layer))
                        .collect();
                    self.timeline_act(TimelineAction::PlaceObjects { placements });
                }
            }
            Drag::Trim { id, start, end } => {
                if let Some(place) = clips.get(&id).filter(|place| **place != start) {
                    self.timeline_act(TimelineAction::TrimObject {
                        id,
                        start_frame: place.start,
                        end_frame: place.end,
                        ripple: ripple && end,
                        snap: false,
                    });
                }
            }
            Drag::Marquee {
                keep, moved: true, ..
            } => {
                if let Some(marquee) = marquee {
                    let world = self.workspace().active().world();
                    let mut ids = self.timeline.enclosed(world, marquee);
                    ids.extend(keep);
                    self.timeline_act(TimelineAction::SelectObjects { ids });
                }
            }
            Drag::Marquee { .. } => {
                let scale = self.workspace().active().world().zoom();
                let frame = self.timeline.frame_at(scale, at[0]);
                let layer = self.timeline.layer_at(at[1]);
                self.timeline_act(TimelineAction::SelectLayer { layer });
                let entries = menus::grid(self.workspace(), frame, layer);
                self.open_popup(entries);
            }
            Drag::Key {
                target,
                span,
                bar,
                frame,
            } => {
                let to = track_frame(self.properties_x(), span, bar, at[0]);
                let held = self.held();
                let kind = match (held.shift, held.ctrl) {
                    (true, true) => TrackDragKind::Prefix,
                    (true, false) => TrackDragKind::Suffix,
                    _ => TrackDragKind::Single,
                };
                if to != frame {
                    self.act(AnyAction::Property(PropertyAction::DragKeyframeTrack {
                        target,
                        from: frame,
                        to,
                        kind,
                    }));
                }
            }
            _ => {}
        }
    }

    fn wheel(&mut self, part: Option<&Part>, at: [f32; 2], [dx, dy]: [f32; 2]) {
        let held = self.held();
        let world = self.workspace().active().world();
        match part {
            Some(Part::Backdrop) => {}
            _ if self.dialog.is_some() => {}
            Some(Part::Ruler) => self.zoom_wheel(at[0], dy),
            _ if self.timeline.contains(at) && (held.ctrl || held.alt) => {
                self.zoom_wheel(at[0], dy);
            }
            Some(Part::Layer(_)) => self.timeline.scroll_by(0.0, -dy),
            _ if self.timeline.contains(at) => {
                self.follow = false;
                if held.shift {
                    self.timeline.scroll_by(0.0, -dy - dx);
                } else {
                    self.timeline.scroll_by(-dy - dx, 0.0);
                }
            }
            Some(Part::Preview) => {
                let frame = world.current_frame() - dy.signum() as i32;
                self.timeline_act(TimelineAction::Seek { frame });
            }
            _ if at[0] >= self.viewport[0] - self.properties_w => {
                self.send_scroll(
                    Slot::PropertiesScroll,
                    ScrollViewAction::Wheel { dx: 0.0, dy },
                );
            }
            _ => {}
        }
    }

    fn zoom_wheel(&mut self, x: f32, dy: f32) {
        if dy == 0.0 {
            return;
        }
        let zoom = self.workspace().active().world().zoom() * 100.0;
        let factor = if dy > 0.0 { 1.1 } else { 0.9 };
        // 小さい倍率でも必ず 1% は動かす。
        let step = (zoom * factor - zoom).abs().max(1.0).copysign(dy);
        let percent = (zoom + step).round() as i32;
        self.zoom_to(TimelineAction::SetZoom { percent }, Some(x));
    }

    fn properties_x(&self) -> f32 {
        self.viewport[0] - self.properties_w
    }
}

/// 中間点の帯の上の `x` が指すフレーム。
fn track_frame(left: f32, (start, end): (i32, i32), [from, width]: [f32; 2], x: f32) -> i32 {
    let ratio = ((x - left - from - 7.0) / width.max(1.0)).clamp(0.0, 1.0);
    start + (ratio * (end - start) as f32).round() as i32
}

/// 画面の構成。
impl ShellApp {
    fn sync_menu(&mut self) {
        self.menu_entries = menus::bar(self.workspace(), self.shown);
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

    fn layout(&mut self, [w, h]: [f32; 2]) -> Areas {
        self.viewport = [w, h];
        let top = MENU_H + TAB_H;
        let bottom = h - STATUS_H;
        let middle = (bottom - top).max(0.0);
        self.timeline_h = self.timeline_h.clamp(120.0, (middle - 160.0).max(120.0));
        self.properties_w = self.properties_w.clamp(260.0, (w - 320.0).max(260.0));
        let timeline_h = if self.shown.timeline {
            self.timeline_h
        } else {
            0.0
        };
        let properties_w = if self.shown.properties {
            self.properties_w
        } else {
            0.0
        };
        let split = bottom - timeline_h;
        Areas {
            top,
            split,
            bottom,
            preview_w: if self.shown.properties {
                w - properties_w - SPLIT
            } else {
                w
            },
        }
    }

    /// プレビューと値の欄、上段とタイムラインを分ける区切り。
    fn splits(&mut self, pane: View, areas: &Areas, width: f32) -> View {
        let style = self.style();
        let height = areas.bottom - areas.top;
        let upper_h = areas.split - areas.top;
        let upper = if self.shown.properties {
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
        if !self.shown.timeline {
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
    fn resize_panes(&mut self, slot: Slot) {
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

    fn screen(&mut self, size @ [w, h]: [f32; 2]) -> View {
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
        let Model { workspace, error } = self.store.state();
        let project = workspace.active();
        let world = project.world();
        let mut screen = View::boxed()
            .size(w, h)
            .fill(style.panel())
            .target(contixion::widget::WidgetId::new(Slot::Surface, None).tag());
        // 区切りは内容の下に敷き、内容のない位置の押下は面の項目が受ける。
        screen = screen.with(splits.at(0.0, areas.top));
        // 重複する押下を同じ項目と数えられるよう、行数の変わりにくい面から登録する。
        if self.shown.timeline {
            let y = areas.split + SPLIT + TAB_H;
            let rect = [0.0, y, w, (areas.bottom - y).max(0.0)];
            screen = screen
                .with(self.timeline.view(&mut painter, project, &self.draft, rect))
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
        screen = screen.with(self.preview.view(&mut painter, world, rect));
        let transport = transport(&mut painter, seek, workspace, areas.preview_w);
        screen = screen.with(transport.at(0.0, areas.split - TRANSPORT_H));
        if self.shown.properties {
            let rect = [
                areas.preview_w + SPLIT,
                areas.top,
                w - areas.preview_w - SPLIT,
                (areas.split - areas.top).max(0.0),
            ];
            screen = screen.with(self.properties.view(&mut painter, world, rect));
        }
        screen = screen
            .with(View::clip().size(w, MENU_H).fill(style.panel()).with(menu))
            .with(
                tab_bar(
                    &mut painter,
                    project_row,
                    Command::action(Action::NewProject),
                    w,
                )
                .at(0.0, MENU_H),
            )
            .with(status(&mut painter, workspace, error.as_deref(), w).at(0.0, areas.bottom));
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

fn menu_of(entries: &[Entry]) -> MenuState {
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
fn tab_of(item: usize) -> (usize, bool) {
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
        (IconName::ChevronDoubleLeft, Action::SeekHome),
        (IconName::StepBackward, Action::StepFrameBack),
        (play, Action::TogglePlay),
        (IconName::StepForward, Action::StepFrameFwd),
        (IconName::ChevronDoubleRight, Action::SeekEnd),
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
            let on = action == Action::TogglePlay && workspace.playing();
            row.with(painter.icon(icon, Command::action(action), BUTTON, on))
        },
    );
    let row = row.with(speed).with(style.label("x", 12.0, style.sub()));
    View::clip().size(width, TRANSPORT_H).with(row)
}

fn status(painter: &mut Painter, workspace: &Workspace, error: Option<&str>, width: f32) -> View {
    let style = painter.style;
    let world = workspace.active().world();
    let scene = world.get_scene(world.active_scene()).unwrap_or_default();
    let (left, color) = match error {
        Some(error) => (error.to_owned(), ERROR),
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

impl Shell for ShellApp {
    const LABEL: &'static str = "Zexium";

    fn parts(&mut self, size: [f32; 2]) -> Parts {
        if let Some((target, index)) = self.widgets.sync_choices() {
            self.set(&target, Setting::Choice(index));
        }
        self.sync_menu();
        self.preview
            .refresh(&mut self.chrome, &self.store.state().workspace);
        let content = self.screen(size);
        let style = self.style();
        Parts {
            theme: style.theme,
            bg: style.panel(),
            header: View::empty(),
            header_h: 0.0,
            content,
            footer: View::empty(),
            footer_h: 0.0,
            drag_label: None,
        }
    }

    fn tick(&mut self, lap: Lap) {
        self.widgets.tick(lap.elapsed);
        self.project_tabs.tick(lap.elapsed);
        self.scene_tabs.tick(lap.elapsed);
        self.send(Event::Tick(Instant::now()));
        self.sync_area();
        self.load_waves();
        let world = self.workspace().active().world();
        let (scale, frame) = (world.zoom(), world.current_frame());
        if self.workspace().playing() && self.follow {
            self.timeline.follow(scale, frame);
        }
        if matches!(
            self.drag,
            Some(Drag::Clips { moved: true, .. } | Drag::Trim { .. })
        ) {
            let at = self.ui.pointer_at();
            if self.timeline.auto_scroll(at) {
                self.drag_to(at);
            }
        }
    }

    fn animating(&self) -> bool {
        self.widgets.animating()
            || self.project_tabs.animating()
            || self.scene_tabs.animating()
            || self.workspace().playing()
            || self.workspace().export_progress().is_some()
            || matches!(
                self.drag,
                Some(Drag::Clips { moved: true, .. } | Drag::Trim { .. })
            )
    }

    fn apply(&mut self, window: &Window, event: PointerEvent<Slot>) {
        let command = match event {
            PointerEvent::Clicked(Slot::Numbers) => {
                if let Some((target, spec)) = self.widgets.numbers.clicked()
                    && !self.scrubbing
                {
                    self.edit(window, target, spec.text());
                }
                None
            }
            PointerEvent::Clicked(slot) => self.widgets.clicked(slot),
            PointerEvent::Item {
                slot: Slot::ProjectTabs,
                item: Some(item),
            } => {
                let (index, close) = tab_of(item);
                Some(if close {
                    Command::CloseProject(index)
                } else {
                    Command::Act(AnyAction::Session(SessionAction::SwitchProjectTab {
                        index,
                    }))
                })
            }
            PointerEvent::Item {
                slot: Slot::SceneTabs,
                item: Some(item),
            } => {
                let (index, close) = tab_of(item);
                self.scene_at(index).map(|id| {
                    Command::Act(AnyAction::Timeline(if close {
                        TimelineAction::CloseScene { id }
                    } else {
                        TimelineAction::SwitchScene { id }
                    }))
                })
            }
            _ => None,
        };
        if let Some(command) = command {
            self.run(window, command);
        }
    }

    fn wheel_widget(&mut self, hit: Hit<Slot>, [_, dy]: [f32; 2]) -> bool {
        if hit.slot != Slot::Seek {
            return false;
        }
        let frame = self.workspace().active().world().current_frame() - dy.signum() as i32;
        self.timeline_act(TimelineAction::Seek { frame });
        true
    }

    fn row_clicked(&mut self, window: &Window, hit: Hit<Slot>) {
        let command = hit
            .item
            .and_then(contixion::item::row_of)
            .and_then(|row| usize::try_from(row).ok())
            .and_then(|row| self.dialog.as_ref()?.command(row));
        if let Some(command) = command {
            self.run(window, command);
        }
    }

    fn dragged(&mut self, _window: &Window, hit: Hit<Slot>) {
        if hit.slot == Slot::Seek {
            if let Some(frame) = self.seek.options.value {
                let frame = frame.round() as i32;
                self.timeline_act(TimelineAction::Seek { frame });
            }
            return;
        }
        if matches!(hit.slot, Slot::Rows | Slot::Columns) {
            self.resize_panes(hit.slot);
            return;
        }
        if matches!(hit.slot, Slot::ColorAreas | Slot::Hues) {
            self.drag_color(hit.slot);
            return;
        }
        if hit.slot != Slot::Numbers {
            return;
        }
        let numbers = &self.widgets.numbers;
        let Some(index) = numbers.pool.held() else {
            return;
        };
        let moved = numbers
            .pool
            .get(index)
            .filter(|field| field.is_scrubbing())
            .and_then(|field| field.value);
        if let (Some(value), Some((target, spec))) = (moved, numbers.payload(index)) {
            if !std::mem::replace(&mut self.scrubbing, true) {
                self.begin_group();
            }
            self.set(&target, Setting::Number(spec.rounded(value)));
        }
    }

    fn drag_ended(&mut self, _window: &Window, hit: Hit<Slot>) {
        if !matches!(hit.slot, Slot::Numbers | Slot::ColorAreas | Slot::Hues) {
            return;
        }
        // 解放の通知で押下中の番号は消えるため、全ての欄のドラッグを終える。
        for field in self.widgets.numbers.pool.iter_mut() {
            field.end_scrub();
        }
        if std::mem::take(&mut self.scrubbing) {
            self.end_group();
        }
    }

    fn secondary_pressed(&mut self, window: &Window, hit: Hit<Slot>) -> bool {
        let scene = (hit.slot == Slot::SceneTabs)
            .then_some(hit.item)
            .flatten()
            .and_then(|item| self.scene_at(tab_of(item).0));
        let Some(id) = scene else {
            return false;
        };
        self.run(window, Command::SceneMenu(id));
        true
    }

    fn canvas(&mut self, window: &Window, event: CanvasEvent<Slot>) {
        let part = self.surface.part(event.item).cloned();
        match event.input {
            CanvasInput::Press { button, clicks } => {
                let Some(part) = part else {
                    return;
                };
                match button {
                    PointerButton::Primary => self.press(window, part, event, clicks),
                    PointerButton::Secondary => self.press_secondary(part, event.at),
                    PointerButton::Middle => {}
                }
            }
            CanvasInput::Drag { .. } => self.drag_to(event.at),
            CanvasInput::Release { .. } => self.release(event.at),
            CanvasInput::Hover => {}
            CanvasInput::Wheel { delta } => self.wheel(part.as_ref(), event.at, delta),
        }
        let name = self.workspace().active().name();
        if self.title != name {
            window.set_title(&format!("{name} - Zexium"));
            self.title = name;
        }
    }

    fn menu_picked(&mut self, window: &Window, slot: Slot, path: &[usize]) {
        let command = match (slot, path) {
            (Slot::MenuBar, [menu, path @ ..]) => self
                .menu_entries
                .get(*menu)
                .and_then(|(_, entries)| command_at(entries, path)),
            (Slot::Popup, path) => command_at(&self.popup_entries, path),
            _ => None,
        };
        if let Some(command) = command.cloned() {
            self.run(window, command);
        }
    }

    fn intercept_key(&mut self, window: &Window, input: &Input) -> bool {
        let escape = matches!(
            input,
            Input::Key {
                key: Key::Escape,
                ..
            }
        );
        if matches!(self.ui.focus, Some(Slot::Field | Slot::Number | Slot::Area)) {
            if escape && self.ui.focus != Some(Slot::Area) {
                self.field_target = None;
            }
            // コード欄の Tab は字下げ。
            let tab = matches!(input, Input::Key { key: Key::Tab, .. });
            if tab
                && self.ui.focus == Some(Slot::Area)
                && matches!(self.area.param, Some(Param::Effect { .. }))
            {
                self.send_text(
                    Slot::Area,
                    contixion::input::TextInputAction::Insert("    ".to_owned()),
                );
                return true;
            }
            return false;
        }
        if self.ui.focus == Some(Slot::Choices) && self.dropdown_open(Slot::Choices) {
            return false;
        }
        let Some(key) = shortcuts::pressed(input) else {
            return false;
        };
        if let Some(dialog) = &mut self.dialog {
            if let Some(command) = dialog.capture.take() {
                if !escape {
                    self.act(AnyAction::Settings(SettingsAction::SetKeybinding {
                        command,
                        scope: shortcuts::scope(command),
                        binding: key,
                    }));
                }
            } else if escape {
                self.dialog = None;
            } else if key.key == "Enter" {
                self.submit();
            }
            return true;
        }
        if let Some(id) = shortcuts::find(self.workspace(), &key) {
            self.command(window, Action::from(id));
            return true;
        }
        self.fixed_key(window, &key)
    }

    fn focus_moved(&mut self, from: Option<Slot>) {
        match from {
            Some(Slot::Field | Slot::Number) => self.commit_field(),
            Some(Slot::Area) => {
                self.sync_area();
                self.end_group();
            }
            _ => {}
        }
        if self.ui.focus == Some(Slot::Area) {
            self.begin_group();
        }
    }

    fn cursor(&self) -> Cursor {
        match &self.drag {
            Some(Drag::Clips { moved: true, .. }) => return Cursor::Grabbing,
            Some(Drag::Trim { .. }) => return Cursor::ResizeHorizontal,
            _ if self.scrubbing => return Cursor::ResizeHorizontal,
            _ => {}
        }
        match self.ui.hot {
            Some(Slot::Field | Slot::Number | Slot::Area) => Cursor::Text,
            Some(Slot::Numbers | Slot::Columns) => Cursor::ResizeHorizontal,
            Some(Slot::Rows) => Cursor::ResizeVertical,
            Some(
                Slot::Buttons
                | Slot::Actions
                | Slot::Checks
                | Slot::Headers
                | Slot::Choices
                | Slot::ProjectTabs
                | Slot::SceneTabs,
            ) => Cursor::Pointer,
            Some(Slot::Surface) => match self.surface.part(self.ui.hot_item) {
                Some(Part::Key { .. }) => Cursor::Pointer,
                Some(Part::ClipEdge { .. }) => Cursor::ResizeHorizontal,
                Some(Part::Text { .. }) => Cursor::Text,
                Some(Part::Clip(_)) => Cursor::Grab,
                _ => Cursor::Default,
            },
            _ => Cursor::Default,
        }
    }

    fn accept_files(&mut self, paths: &[PathBuf]) {
        let world = self.workspace().active().world();
        let at = self.ui.pointer_at();
        let (frame, layer) = if self.timeline.contains(at) {
            (
                self.timeline.frame_at(world.zoom(), at[0]),
                self.timeline.layer_at(at[1]),
            )
        } else {
            (
                world.current_frame(),
                self.workspace().active().selected_layer(),
            )
        };
        self.add_media(paths, frame, layer);
    }

    fn wake(&mut self, window: &Window) {
        while let Ok(picked) = self.picks.1.try_recv() {
            self.picked(window, picked);
        }
        window.request_redraw();
    }

    fn close_requested(&mut self) -> bool {
        self.ask_quit();
        self.quit
    }

    fn finished(&self) -> bool {
        self.quit
    }
}

impl ShellApp {
    /// 割当を変えられないキー。
    fn fixed_key(&mut self, window: &Window, key: &zexium_actions::KeyBinding) -> bool {
        let layer = self.workspace().active().selected_layer();
        let scene = self.workspace().active().world().active_scene();
        match (key.ctrl, key.shift, key.alt, key.key.as_str()) {
            (true, false, false, "a") => self.run(window, Command::SelectAll),
            (true, false, false, "l") => {
                self.timeline_act(TimelineAction::ToggleLayerLocked { layer });
            }
            (true, false, false, "h") => {
                self.timeline_act(TimelineAction::ToggleLayerVisible { layer });
            }
            (true, false, false, "t") => {
                self.run(window, Command::Dialog(DialogKind::Scene(None)));
            }
            (false, false, true, "s") => {
                self.run(window, Command::Dialog(DialogKind::Scene(Some(scene))));
            }
            (true, true, false, "Delete") => {
                self.command(window, Action::from(CommandId::CloseScene));
            }
            (false, false, true, "Left") => self.nudge(-1, 0),
            (false, false, true, "Right") => self.nudge(1, 0),
            (false, false, true, "Up") => self.nudge(0, -1),
            (false, false, true, "Down") => self.nudge(0, 1),
            (false, false, false, "Escape") => {
                self.timeline_act(TimelineAction::ClearSelection);
                self.timeline_act(TimelineAction::SetSelectionRange { range: None });
            }
            _ => return false,
        }
        true
    }

    /// 選択中のオブジェクトを動かす。
    fn nudge(&mut self, frames: i32, layers: i32) {
        let placements: Vec<(usize, i32, i32)> = self
            .workspace()
            .active()
            .selection()
            .into_iter()
            .filter_map(|id| Some((id, self.placement(id)?)))
            .filter(|(_, place)| !self.locked(place.layer))
            .map(|(id, place)| (id, place.start + frames, place.layer + layers))
            .collect();
        let inside = placements
            .iter()
            .all(|(_, start, layer)| *start >= 0 && *layer >= 0);
        if inside && !placements.is_empty() {
            self.timeline_act(TimelineAction::PlaceObjects { placements });
        }
    }
}
