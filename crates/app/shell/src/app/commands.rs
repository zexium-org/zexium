//! コマンドとダイアログの実行。

use super::Slot;
use super::{Event, MENU_MAX_H, ShellApp, menu_of};
use crate::command::{Command, Entry};
use crate::dialog::{After, Dialog, DialogKind};
use crate::dock::Panel;
use crate::export::Exporter;
use crate::menus;
use crate::tracking;
use contixion::editing::Editor;
use contixion::gpu::{Device, Queue};
use contixion::platform::Window;
use contixion::widget::Widgets;
use contixion::widgets::{ContextMenuState, ListViewState, SelectionMode};
use std::path::PathBuf;
use zexium_actions::{AnyAction, CommandId, PropertyAction, SessionAction, TimelineAction};
use zexium_infra::localization::tr;
use zexium_sdk::extension::MenuLocation;

impl<'d> ShellApp<'d> {
    pub(super) fn open_popup(&mut self, entries: Vec<Entry>) {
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

    pub(super) fn run(&mut self, window: &Window, command: Command) {
        match command {
            Command::Act(AnyAction::Command(action)) => self.command(window, action),
            Command::Extension(call) => self.send(Event::Extension(call)),
            Command::Dock(command) => self.dock(command),
            Command::Act(action) => self.act_closing_dialog(action),
            Command::Group(actions) => self.group(actions),
            Command::Set(target, setting) => self.set(&target, setting),
            Command::Dialog(kind) => self.open_dialog(window, kind),
            Command::Submit => self.submit(),
            Command::EditCurve(target) => self.open_curve(target),
            Command::Curve(command) => self.curve_command(command),
            Command::SavePreset => {
                let action = self.dialog.as_ref().map(Dialog::save_export_preset);
                self.edit_presets(action);
            }
            Command::DeletePreset => {
                let action = self.dialog.as_ref().and_then(Dialog::delete_export_preset);
                self.edit_presets(action);
            }
            Command::CloseDialog => self.dialog = None,
            Command::Pick(pick) => self.pick(pick),
            Command::Track { id, index } => {
                if let Some(actions) = self.placement(id).and_then(|placement| {
                    let gpu = self.main_gpu()?;
                    let world = self.workspace().active().world();
                    Some(tracking::analyze(gpu, world, id, index, placement))
                }) {
                    self.group(actions);
                }
            }
            Command::CloseProject(index) => {
                let dirty = self
                    .workspace()
                    .projects()
                    .get(index)
                    .map(zexium_session::Project::dirty);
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
            } => {
                let mut entries = menus::stack(self.workspace(), id, index, count, plugin);
                entries.extend(self.extension_entries(&MenuLocation::PropertyItem));
                self.open_popup(entries);
            }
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

    /// 選択肢から実行した操作は、成功したら一覧のダイアログを閉じる。
    fn act_closing_dialog(&mut self, action: AnyAction) {
        let opened = matches!(
            action,
            AnyAction::Session(SessionAction::OpenProject { .. })
                | AnyAction::Property(
                    PropertyAction::AddEffect { .. } | PropertyAction::AddAudioPlugin { .. }
                )
        );
        let done = self.act(action);
        if done && opened {
            self.close_after_open();
        } else if !done && self.launching() {
            let error = self.store.state().error.clone();
            if let Some(dialog) = &mut self.dialog {
                dialog.error = error;
            }
        }
    }

    /// ランチャーから開いた場合は、起動時の空のプロジェクトも閉じる。
    fn close_after_open(&mut self) {
        if self.launching() && self.workspace().projects().len() > 1 {
            self.act(AnyAction::Session(SessionAction::CloseProjectTab {
                index: 0,
            }));
        }
        self.dialog = None;
    }

    /// 書き出しのプリセットを編集し、一覧を読み直す。
    fn edit_presets(&mut self, action: Option<AnyAction>) {
        let Some(action) = action else {
            return;
        };
        let done = self.act(action);
        let model = self.store.state();
        if let Some(dialog) = &mut self.dialog {
            dialog.error = model.error.clone().filter(|_| !done);
            dialog.reload_presets(&model.workspace);
        }
    }

    pub(super) fn command(&mut self, window: &Window, action: CommandId) {
        let kind = match action {
            CommandId::OpenProject => DialogKind::Open,
            CommandId::SaveProjectAs => DialogKind::SaveAs,
            CommandId::ExportMedia => DialogKind::Export,
            CommandId::ShowSystemSettings => DialogKind::System,
            CommandId::ShowProjectSettings => DialogKind::Project,
            CommandId::ShowSceneSettings => {
                DialogKind::Scene(Some(self.workspace().active().world().active_scene()))
            }
            CommandId::ShowKeybindings => DialogKind::Keys,
            CommandId::Quit => return self.ask_quit(),
            CommandId::CloseProjectTab => {
                let index = self.workspace().active_index();
                return self.run(window, Command::CloseProject(index));
            }
            CommandId::ShowTimeline => return self.toggle_panel(Panel::Timeline),
            CommandId::ShowProperties => return self.toggle_panel(Panel::Properties),
            CommandId::ShowPreview => return self.toggle_panel(Panel::Preview),
            CommandId::DeleteSelected
            | CommandId::Cut
            | CommandId::SplitAtPlayhead
            | CommandId::Duplicate
                if self.selection_locked() =>
            {
                self.send(Event::Refuse(tr("ロック中のレイヤーです")));
                return;
            }
            _ => {
                self.follow = self.follow || action == CommandId::TogglePlay;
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
        self.show_dialog(Dialog::new(kind, self.workspace()));
    }

    fn show_dialog(&mut self, dialog: Dialog) {
        self.dialogs += 1;
        self.dialog = Some(dialog);
    }

    /// 描画面の GPU。書き出しと追跡が使う。全ウィンドウで同じデバイスのため、
    /// `configure_gfx` で受け取ったものを保持する。
    fn main_gpu(&self) -> Option<(Device<'d>, Queue<'d>)> {
        self.gpu.clone()
    }

    pub(super) fn ask_quit(&mut self) {
        if self
            .workspace()
            .projects()
            .iter()
            .any(zexium_session::Project::dirty)
        {
            let dialog = Dialog::new(DialogKind::Unsaved(After::Quit), self.workspace());
            self.show_dialog(dialog);
        } else {
            self.quit_now();
        }
    }

    fn quit_now(&mut self) {
        self.save_layout();
        self.quit = true;
    }

    fn finish(&mut self, after: After) {
        match after {
            After::Quit => self.quit_now(),
            After::CloseTab(index) if self.workspace().projects().len() == 1 => {
                // タブは 1 つ以上必要なため、空のものと入れ替える。
                if self.act(AnyAction::Command(CommandId::NewProject)) {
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
                .filter(|&index| self.workspace().projects().at(index).dirty())
                .collect(),
        };
        let saved = targets.into_iter().all(|index| {
            self.act(AnyAction::Session(SessionAction::SwitchProjectTab {
                index,
            })) && self.act(AnyAction::Command(CommandId::SaveProject))
        });
        if saved {
            self.act(AnyAction::Session(SessionAction::SwitchProjectTab {
                index: current,
            }));
        }
        saved
    }

    pub(super) fn submit(&mut self) {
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
                if export && let Some((device, _queue)) = self.main_gpu() {
                    // 書き出しは専用スレッドで、その内側で開いた
                    // ブランドのホストで回す。画面側のブランド資源は
                    // スレッドへ渡さない。
                    let runtime = device.runtime().clone();
                    let exports = self.workspace().export_queue();
                    std::thread::spawn(move || {
                        let result = Device::with(runtime, |device, queue| {
                            exports.drain(&Exporter::new(device, queue));
                        });
                        if let Err(error) = result {
                            eprintln!("[Zexium][export] デバイス生成失敗: {error}");
                        }
                    });
                }
            }
            Err(error) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.error = Some(error);
                }
            }
        }
    }

    /// 未読込の音声の波形を別のスレッドで作る。
    pub(super) fn load_waves(&mut self) {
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
