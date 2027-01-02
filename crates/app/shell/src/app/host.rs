//! contixion からの呼び出しとキー操作。

use super::Slot;
use super::extensions::Call;
use super::{Drag, Event, ShellApp, tab_of};
use crate::command::{Command, command_at};
use crate::control::Setting;
use crate::dialog::DialogKind;
use crate::dock::{Direction, Panel};
use crate::preview::{self, Tool};
use crate::properties::Param;
use crate::shortcuts;
use crate::surface::Part;
use contixion::app::{Gfx, Lap};
use contixion::canvas::{CanvasEvent, CanvasInput};
use contixion::input::{Input, Key, PointerButton};
use contixion::platform::{ChildWindow, Cursor, Window, WindowKey};
use contixion::shell::{Parts, Shell};
use contixion::widget::{Hit, PointerEvent, Widgets};
use contixion::widgets::view::View;
use std::path::PathBuf;
use std::time::Instant;
use zexium_actions::{AnyAction, CommandId, SessionAction, SettingsAction, TimelineAction};
use zexium_foundation::num;

impl<'d> Shell<'d> for ShellApp<'d> {
    const LABEL: &'static str = "Zexium";

    fn configure_gfx(&mut self, gfx: &mut Gfx<'d>) {
        let (device, queue) = gfx.gpu();
        // デバイスを持たない層のメタ取得に使う。
        zexium_media_runtime::cache::global().install_runtime(device.runtime().clone());
        self.gpu = Some((device.clone(), queue.clone()));
    }

    fn parts(&mut self, size: [f32; 2]) -> Parts {
        if let Some((target, index)) = self.widgets.sync_choices() {
            self.set(&target, Setting::Choice(index));
        }
        if self.shell_id().is_some() {
            self.sync_menu();
        }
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

    fn tick(&mut self, lap: Lap, gfx: Option<&mut Gfx<'d>>) {
        self.widgets.tick(lap.elapsed);
        self.project_tabs.tick(lap.elapsed);
        self.scene_tabs.tick(lap.elapsed);
        self.send(Event::Tick(Instant::now()));
        if self.shell_id().is_none() {
            return;
        }
        self.sync_area();
        self.load_waves();
        if self.panel_rect(Panel::Preview).is_some() {
            if self.ui.hot != Some(Slot::Surface) {
                self.preview.hover = None;
            }
            if let Some(gfx) = gfx {
                self.preview
                    .refresh(gfx, &self.store.state().workspace, self.window);
            }
        }
        let world = self.workspace().active().world();
        let (scale, frame) = (world.zoom(), world.current_frame());
        if self.panel_rect(Panel::Timeline).is_none() {
            return;
        }
        if self.workspace().playing() && self.follow {
            self.timeline.follow(scale, frame);
        }
        let vertical = match self.drag {
            Some(Drag::Clips { moved: true, .. }) => Some(true),
            Some(Drag::Trim { .. }) => Some(false),
            _ => None,
        };
        if let Some(vertical) = vertical {
            let at = self.ui.pointer_at();
            if self
                .timeline
                .auto_scroll(at, vertical, lap.elapsed.as_secs_f32())
            {
                // 再生位置への追従が、送った位置を戻さないようにする。
                self.follow = false;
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
        let frame = self.workspace().active().world().current_frame()
            - num::trunc_i32(f64::from(dy.signum()));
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
                let frame = num::round_i32(frame.round());
                self.timeline_act(TimelineAction::Seek { frame });
            }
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
                    PointerButton::Secondary | PointerButton::Middle
                        if part == Part::CurveGraph =>
                    {
                        self.curve_press(button, clicks, event.at);
                    }
                    PointerButton::Primary => self.press(window, part, event, clicks),
                    PointerButton::Secondary => self.press_secondary(part, event.at),
                    PointerButton::Middle => {}
                }
            }
            CanvasInput::Drag { .. } => self.drag_to(event.at),
            CanvasInput::Release { .. } => self.release(event.at),
            CanvasInput::Hover => self.hover(part.as_ref(), event.at),
            CanvasInput::Wheel { delta } => self.wheel(part.as_ref(), event.at, delta),
        }
        let name = self.workspace().active().name();
        if self.window == WindowKey::MAIN && self.title != name {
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
        if escape && self.cancel_gizmo() {
            return true;
        }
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
                if dialog.kind != DialogKind::Launcher {
                    self.dialog = None;
                }
            } else if key.key == "Enter" {
                self.submit();
            }
            return true;
        }
        if self.in_curve_window() && self.curve_key(&key) {
            return true;
        }
        if let Some(id) = shortcuts::find(self.workspace(), &key) {
            self.command(window, id);
            return true;
        }
        let pressed = shortcuts::describe(&key);
        let extension = self
            .store
            .state()
            .extensions
            .borrow()
            .shortcuts()
            .find(|(_, shortcut)| shortcut.eq_ignore_ascii_case(&pressed))
            .map(|(id, _)| id.to_owned());
        if let Some(id) = extension {
            self.send(Event::Extension(Call::Run(id)));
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
            Some(Drag::Gizmo(gizmo)) => return gizmo.cursor(),
            Some(Drag::Divider { direction, .. }) => return divider_cursor(*direction),
            _ if self.scrubbing => return Cursor::ResizeHorizontal,
            _ => {}
        }
        match self.ui.hot {
            Some(Slot::Field | Slot::Number | Slot::Area) => Cursor::Text,
            Some(Slot::Numbers) => Cursor::ResizeHorizontal,
            Some(
                Slot::Buttons
                | Slot::Actions
                | Slot::Checks
                | Slot::Headers
                | Slot::Choices
                | Slot::DialogList
                | Slot::ProjectTabs
                | Slot::SceneTabs,
            ) => Cursor::Pointer,
            Some(Slot::Surface) => match self.surface.part(self.ui.hot_item) {
                Some(Part::Key { .. } | Part::Tab { .. } | Part::CloseTab { .. }) => {
                    Cursor::Pointer
                }
                Some(Part::ClipEdge { .. }) => Cursor::ResizeHorizontal,
                Some(Part::Text { .. }) => Cursor::Text,
                Some(Part::Clip(_)) => Cursor::Grab,
                Some(Part::Divider { direction, .. }) => divider_cursor(*direction),
                Some(Part::Preview) => self.preview.hover.map_or(Cursor::Default, |hit| {
                    let world = self.workspace().active().world();
                    preview::cursor(world, self.preview.image, hit)
                }),
                _ => Cursor::Default,
            },
            _ => Cursor::Default,
        }
    }

    fn windows(&mut self) -> Vec<ChildWindow> {
        self.child_windows()
    }

    fn activate(&mut self, window: WindowKey) {
        self.switch_window(window);
    }

    fn close_window(&mut self, window: WindowKey) {
        self.close_child(window);
    }

    fn window_closed(&mut self, window: WindowKey) {
        self.drop_pane(window);
    }

    fn moved(&mut self, window: &Window) {
        self.record_position(window);
    }

    fn accept_files(&mut self, paths: &[PathBuf]) {
        if self.shell_id().is_none() || self.launching() {
            return;
        }
        let world = self.workspace().active().world();
        let at = self.ui.pointer_at();
        let (frame, layer) = if self.in_grid(at) {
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
        self.drop_files(paths, frame, layer);
    }

    fn wake(&mut self, window: &Window) {
        while let Ok(picked) = self.picks.1.try_recv() {
            self.picked(window, picked);
        }
        window.request_redraw();
    }

    fn close_requested(&mut self) -> bool {
        self.save_layout();
        self.ask_quit();
        self.quit
    }

    fn finished(&self) -> bool {
        self.quit
    }
}

const fn divider_cursor(direction: Direction) -> Cursor {
    match direction {
        Direction::Row => Cursor::ResizeHorizontal,
        Direction::Column => Cursor::ResizeVertical,
    }
}

impl ShellApp<'_> {
    /// 割当を変えられないキー。
    fn fixed_key(&mut self, window: &Window, key: &zexium_actions::KeyBinding) -> bool {
        let layer = self.workspace().active().selected_layer();
        let scene = self.workspace().active().world().active_scene();
        match (key.ctrl, key.shift, key.alt, key.key.as_str()) {
            (false, false, false, "q") => self.preview.tool = Tool::Frame,
            (false, false, false, "w") => self.preview.tool = Tool::Move,
            (false, false, false, "e") => self.preview.tool = Tool::Rotate,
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
                self.command(window, CommandId::CloseScene);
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
