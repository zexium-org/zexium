//! 編集操作の適用と、入力欄の確定。

use super::Slot;
use super::{Event, ShellApp};
use crate::color::Hsv;
use crate::command::{Command, Pick, Picked};
use crate::control::{CurveField, Setting, Target};
use crate::dialog::export;
use crate::dock::Panel;
use crate::menus;
use crate::preview::Held;
use crate::properties::{Param, set_actions};
use crate::timeline::Placement;
use contixion::editing::Editor;
use contixion::platform::Window;
use contixion::widget::Widgets;
use contixion::widgets::{NumberFieldState, TextFieldState};
use zexium_actions::{AnyAction, SessionAction, TimelineAction};
use zexium_foundation::num;

impl ShellApp<'_> {
    /// 編集を適用する。成功したら `true`。
    pub(super) fn act(&mut self, action: AnyAction) -> bool {
        self.send(Event::User(action));
        self.store.state().error.is_none()
    }

    pub(super) fn act_all(&mut self, actions: Vec<AnyAction>) -> bool {
        let mut done = true;
        for action in actions {
            done = done && self.act(action);
        }
        done
    }

    pub(super) fn timeline_act(&mut self, action: TimelineAction) {
        self.act(AnyAction::Timeline(action));
    }

    /// 押している彩度と明度の面か色相の帯の値を色へ反映する。
    pub(super) fn drag_color(&mut self, slot: Slot) {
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
        if format!("{:?}", hsv.to_rgb()) == format!("{:?}", drag.hsv.to_rgb()) {
            return;
        }
        if !std::mem::replace(&mut self.scrubbing, true) {
            self.begin_group();
        }
        let [r, g, b] = hsv.to_rgb();
        self.set(&drag.target, Setting::Color([r, g, b, drag.alpha]));
    }

    pub(super) fn begin_group(&mut self) {
        self.act(AnyAction::Session(SessionAction::BeginEditGroup));
    }

    pub(super) fn end_group(&mut self) {
        self.act(AnyAction::Session(SessionAction::EndEditGroup));
    }

    /// `actions` を 1 件の履歴にする。
    pub(super) fn group(&mut self, actions: Vec<AnyAction>) {
        self.begin_group();
        self.act_all(actions);
        self.end_group();
    }

    pub(super) const fn held(&self) -> Held {
        let keys = self.ui.modifiers;
        Held {
            ctrl: keys.ctrl || keys.logo,
            shift: keys.shift,
            alt: keys.alt,
        }
    }

    pub(super) fn locked(&self, layer: i32) -> bool {
        usize::try_from(layer)
            .ok()
            .and_then(|index| {
                let states = self.workspace().active().world().layer_states();
                states.get(index).copied()
            })
            .is_some_and(|(_, locked)| locked)
    }

    pub(super) fn scene_at(&self, index: usize) -> Option<i32> {
        let scenes = self.workspace().active().world().scenes();
        scenes.get(index).map(|scene| scene.id)
    }

    pub(super) fn placement(&self, id: usize) -> Option<Placement> {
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

impl ShellApp<'_> {
    pub(super) fn set(&mut self, target: &Target, setting: Setting) {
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
                let percent = num::round_i32((number * 100.0).round());
                self.act(AnyAction::Session(SessionAction::SetPlaybackSpeed {
                    percent,
                }));
            }
            Target::Frame => self.timeline_act(TimelineAction::Seek {
                frame: num::trunc_i32(number),
            }),
            Target::Zoom => self.zoom_to(menus::set_zoom(number), None),
            Target::Curve(field) => self.set_curve(field, setting),
        }
    }

    /// 倍率を変える。`x` (なければ再生位置) のフレームを画面上で動かさない。
    pub(super) fn zoom_to(&mut self, action: TimelineAction, x: Option<f32>) {
        let from = self.workspace().active().world().zoom();
        self.timeline_act(action);
        let to = self.workspace().active().world().zoom();
        let x = x.unwrap_or_else(|| {
            self.panel_rect(Panel::Timeline)
                .map_or(0.0, |[left, _, width, _]| left + width / 2.0)
        });
        self.timeline.rescale(from, to, x);
    }

    /// OS のファイル選択を別のスレッドで開く。結果は `Shell::wake` で受ける。
    pub(super) fn pick(&self, pick: Pick) {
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
                Pick::Import { extensions, .. } => dialog
                    .add_filter(extensions.join(" "), extensions)
                    .pick_files()
                    .unwrap_or_default(),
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

    pub(super) fn picked(&mut self, window: &Window, Picked { pick, paths }: Picked) {
        let Some(first) = paths.first() else {
            return;
        };
        let path = first.to_string_lossy().into_owned();
        match pick {
            Pick::Project => self.run(
                window,
                Command::Act(AnyAction::Session(SessionAction::OpenProject { dir: path })),
            ),
            Pick::Media { frame, layer } | Pick::Import { frame, layer, .. } => {
                self.drop_files(&paths, frame, layer);
            }
            Pick::ExportTo => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.set(export::OUTPUT, Setting::Text(path));
                }
            }
            Pick::Path { target, .. } => self.set(&target, Setting::Text(path)),
        }
    }
}

impl ShellApp<'_> {
    /// 編集中の値が数を受けるか。
    fn is_numeric(&self, target: &Target) -> bool {
        match target {
            Target::Param { param, .. } => param.is_numeric(),
            Target::Field(index) => self.dialog.as_ref().is_some_and(|d| d.is_numeric(*index)),
            Target::Speed | Target::Frame | Target::Zoom => true,
            Target::Curve(field) => *field != CurveField::PresetName,
        }
    }

    pub(super) fn input_slot(&self) -> Slot {
        match &self.field_target {
            Some(target) if self.is_numeric(target) => Slot::Number,
            _ => Slot::Field,
        }
    }

    pub(super) fn edit(&mut self, window: &Window, target: Target, value: String) {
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

    pub(super) fn commit_field(&mut self) {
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
    pub(super) fn sync_area(&mut self) {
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
