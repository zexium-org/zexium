//! 曲線の編集画面への操作。

use contixion::input::PointerButton;
use zexium_actions::{AnyAction, KeyBinding, SettingsAction, TrackRef};
use zexium_easing_standard::{CurvePath, EasingPayload, Joint, Modifier, Shape};
use zexium_ecs::EcsWorld;
use zexium_foundation::lane;
use zexium_foundation::num;

use super::ShellApp;
use crate::command::{CurveCommand, Entry};
use crate::control::{CurveField, Setting};
use crate::curve::{CurveDrag, CurveEditor, Hit, Modifiers, Viewport, hit};
use crate::properties::{APPLY_MODES, JOINTS, function_names};
use zexium_infra::localization::tr;

/// ホイール 1 段の拡大率。
const ZOOM_STEP: f32 = 1.15;
/// 矢印キーの移動量。`Shift` は 10 倍。
const NUDGE: f32 = 0.01;

impl ShellApp<'_> {
    pub(super) fn open_curve(&mut self, target: TrackRef) {
        let project = self.workspace().active();
        self.curve = CurveEditor::open(project.world(), project.id(), target);
    }

    pub(super) fn close_curve(&mut self) {
        if self.curve.take().is_some_and(|editor| editor.grouped) {
            self.end_group();
        }
    }

    /// 対象の中間点が無くなったか、別のプロジェクトへ移った場合は閉じる。
    pub(super) fn sync_curve(&mut self) {
        let Some(editor) = &self.curve else {
            return;
        };
        let project = self.workspace().active();
        if project.id() != editor.project || editor.section(project.world()).is_none() {
            self.close_curve();
        }
    }

    fn edit_curve(&mut self, make: impl FnOnce(&CurveEditor, &EcsWorld) -> Option<AnyAction>) {
        let Some(editor) = &self.curve else {
            return;
        };
        let world = self.store.state().workspace.active().world();
        if let Some(action) = make(editor, world) {
            self.act(action);
        }
    }

    fn reshape(&mut self, change: impl FnOnce(&mut CurvePath, &CurveEditor)) {
        self.edit_curve(|editor, world| editor.reshape(world, |path| change(path, editor)));
    }

    fn change(&mut self, change: impl FnOnce(&mut EasingPayload)) {
        self.edit_curve(|editor, world| editor.change(world, change));
    }

    pub(super) fn curve_command(&mut self, command: CurveCommand) {
        let Some(editor) = &mut self.curve else {
            return;
        };
        match command {
            CurveCommand::Close => self.close_curve(),
            CurveCommand::Fit => {
                let world = self.store.state().workspace.active().world();
                if let Some(payload) = editor.payload(world) {
                    editor.viewport = Viewport::fit(&payload);
                }
            }
            CurveCommand::ToggleSnap => editor.snap = !editor.snap,
            CurveCommand::SelectAll => {
                let world = self.store.state().workspace.active().world();
                if let Some(path) = editor.path(world) {
                    editor.selected = (0..path.nodes().len()).collect();
                }
            }
            CurveCommand::Reverse => {
                editor.selected.clear();
                self.reshape(|path, _| path.reverse());
            }
            CurveCommand::Delete => {
                let selected = std::mem::take(&mut editor.selected);
                self.reshape(|path, _| path.remove(&selected));
            }
            CurveCommand::Insert(x) => {
                let mut added = None;
                self.reshape(|path, _| added = path.insert(x));
                if let (Some(editor), Some(index)) = (&mut self.curve, added) {
                    editor.selected = [index].into();
                }
            }
            CurveCommand::Joint(joint) => self.join(joint),
            CurveCommand::Shape(shape) => {
                self.reshape(|path, editor| path.set_shape(&editor.selected, &shape));
            }
            CurveCommand::Copy => {
                let world = self.store.state().workspace.active().world();
                self.curve_clipboard = editor.path(world);
            }
            CurveCommand::Paste => {
                if let Some(pasted) = self.curve_clipboard.clone() {
                    editor.selected.clear();
                    self.reshape(|path, _| *path = pasted);
                }
            }
            CurveCommand::RemoveModifier(index) => self.change(|payload| {
                if index < payload.modifiers.len() {
                    payload.modifiers.remove(index);
                }
            }),
            CurveCommand::SavePreset => {
                let world = self.store.state().workspace.active().world();
                let curve = editor
                    .path(world)
                    .and_then(|path| serde_json::to_string(&path).ok());
                if let Some(curve) = curve {
                    let name = editor.name.clone();
                    self.act(AnyAction::Settings(SettingsAction::SaveCurvePreset {
                        name,
                        curve,
                    }));
                }
            }
            CurveCommand::DeletePreset(name) => {
                self.act(AnyAction::Settings(SettingsAction::DeleteCurvePreset {
                    name,
                }));
            }
        }
    }

    fn join(&mut self, joint: Joint) {
        self.reshape(|path, editor| {
            for &index in &editor.selected {
                path.set_joint(index, joint);
            }
        });
    }

    /// 曲線の欄へ入れた値を反映する。
    pub(super) fn set_curve(&mut self, field: &CurveField, setting: Setting) {
        let number = match setting {
            Setting::Number(value) => num::narrow(value),
            _ => 0.0,
        };
        let choice = match setting {
            Setting::Choice(index) => index,
            _ => 0,
        };
        let Some(editor) = &mut self.curve else {
            return;
        };
        let first = editor.selected.first().copied();
        match (field, first) {
            (&CurveField::At(axis), Some(index)) => self.reshape(|path, _| {
                let Some(node) = path.nodes().get(index) else {
                    return;
                };
                let mut delta = [0.0; 2];
                if let Some(value) = delta.get_mut(axis.min(1)) {
                    *value = number - lane::of2(node.at, axis);
                }
                path.translate(&[index].into(), delta);
            }),
            (&CurveField::Handle(side, axis), Some(index)) => self.reshape(|path, _| {
                let Some(node) = path.nodes().get(index) else {
                    return;
                };
                let mut offset = node.handle(side);
                if let Some(value) = offset.get_mut(axis.min(1)) {
                    *value = number;
                }
                path.set_handle(index, side, offset, false);
            }),
            (CurveField::Joint, _) => {
                if let Some(&joint) = JOINTS.get(choice) {
                    self.join(joint);
                }
            }
            (CurveField::Shape, _) => {
                if let Some(shape) = Shape::choices().get(choice) {
                    self.reshape(|path, editor| path.set_shape(&editor.selected, shape));
                }
            }
            (CurveField::ShapeName, _) => {
                if let Some(name) = function_names().nth(choice) {
                    let shape = Shape::Standard { name };
                    self.reshape(|path, editor| path.set_shape(&editor.selected, &shape));
                }
            }
            (&CurveField::ShapeParam(key), Some(index)) => self.reshape(|path, editor| {
                let Some(node) = path.nodes().get(index) else {
                    return;
                };
                let mut shape = node.shape.clone();
                shape.set_param(key, number);
                path.set_shape(&editor.selected, &shape);
            }),
            (CurveField::ApplyMode, _) => {
                if let Some(&mode) = APPLY_MODES.get(choice) {
                    self.change(|payload| payload.apply_mode = mode);
                }
            }
            (CurveField::AddModifier, _) => {
                // 先頭は「追加…」。
                let added = choice
                    .checked_sub(1)
                    .and_then(|i| Modifier::choices().get(i).cloned());
                if let Some(modifier) = added {
                    self.change(|payload| payload.modifiers.push(modifier));
                }
            }
            (&CurveField::ModifierEnabled(index), _) => {
                let on = setting == Setting::Toggle(true);
                self.change(|payload| {
                    if let Some(modifier) = payload.modifiers.get_mut(index) {
                        modifier.set_enabled(on);
                    }
                });
            }
            (&CurveField::ModifierParam(index, key), _) => self.change(|payload| {
                if let Some(modifier) = payload.modifiers.get_mut(index) {
                    modifier.set_param(key, number);
                }
            }),
            (CurveField::Preset, _) => self.apply_curve_preset(choice),
            (CurveField::PresetName, _) => {
                if let Setting::Text(name) = setting {
                    editor.name = name;
                }
            }
            (CurveField::At(_) | CurveField::Handle(..) | CurveField::ShapeParam(_), None) => {}
        }
    }

    /// `choice` 番目のプリセットを写す。0 は指定なし。
    fn apply_curve_preset(&mut self, choice: usize) {
        let preset = choice.checked_sub(1).and_then(|index| {
            let (name, curve) = self.workspace().curve_presets().nth(index)?;
            Some((
                name.to_owned(),
                serde_json::from_str::<CurvePath>(curve).ok()?,
            ))
        });
        let (Some((name, curve)), Some(editor)) = (preset, &mut self.curve) else {
            return;
        };
        editor.selected.clear();
        editor.name = name;
        self.reshape(|path, _| *path = curve);
    }

    pub(super) fn curve_press(&mut self, button: PointerButton, clicks: u32, at: [f32; 2]) {
        let held = self.held();
        let Some(editor) = &mut self.curve else {
            return;
        };
        let world = self.store.state().workspace.active().world();
        let Some(path) = editor.path(world) else {
            return;
        };
        let found = hit(&path, &editor.selected, &editor.viewport, editor.rect, at);
        match (button, found) {
            (PointerButton::Middle, _) => editor.drag = Some(CurveDrag::Pan { last: at }),
            (PointerButton::Secondary, found) => {
                if let Some(Hit::Node(index)) = found
                    && !editor.selected.contains(&index)
                {
                    editor.selected = [index].into();
                }
                let x = editor.viewport.curve(editor.rect, at)[0];
                let entries = self.curve_menu(x);
                self.open_popup(entries);
            }
            (PointerButton::Primary, Some(Hit::Handle(index, side))) => {
                editor.drag = Some(CurveDrag::Handle {
                    start: path,
                    index,
                    side,
                });
            }
            (PointerButton::Primary, Some(Hit::Node(index))) if clicks == 2 => {
                let corner = path
                    .nodes()
                    .get(index)
                    .is_some_and(|node| node.joint == Joint::Corner);
                let joint = if corner { Joint::Smooth } else { Joint::Corner };
                editor.selected = [index].into();
                self.join(joint);
            }
            (PointerButton::Primary, Some(Hit::Node(index))) => {
                if held.shift && !editor.selected.remove(&index) {
                    editor.selected.insert(index);
                } else if !held.shift && !editor.selected.contains(&index) {
                    editor.selected = [index].into();
                }
                editor.drag = Some(CurveDrag::Nodes {
                    start: path,
                    grabbed: index,
                    from: at,
                });
            }
            (PointerButton::Primary, None) if clicks == 2 => {
                let x = editor.viewport.curve(editor.rect, at)[0];
                self.curve_command(CurveCommand::Insert(x));
            }
            (PointerButton::Primary, None) => {
                let keep = if held.shift {
                    editor.selected.clone()
                } else {
                    std::collections::BTreeSet::default()
                };
                editor.selected.clone_from(&keep);
                editor.drag = Some(CurveDrag::Marquee {
                    from: at,
                    to: at,
                    keep,
                });
            }
        }
    }

    fn curve_menu(&self, x: f32) -> Vec<Entry> {
        use crate::command::Command;
        let entry = |label: &str, command| Entry::new(tr(label), Command::Curve(command));
        let selected = self.curve.as_ref().is_some_and(|c| !c.selected.is_empty());
        let shapes = ["ベジェ", "直線", "保持", "バウンス", "弾性", "関数"]
            .into_iter()
            .zip(Shape::choices())
            .map(|(label, shape)| entry(label, CurveCommand::Shape(shape)))
            .collect();
        let joints = ["角", "滑らか", "対称"]
            .into_iter()
            .zip(JOINTS)
            .map(|(label, joint)| entry(label, CurveCommand::Joint(joint)))
            .collect();
        let mut entries = vec![entry("ここにアンカーを追加", CurveCommand::Insert(x))];
        if selected {
            entries.extend([
                Entry::sub(tr("接線"), joints),
                Entry::sub(tr("次のアンカーまで"), shapes),
                entry("アンカーを削除", CurveCommand::Delete),
            ]);
        }
        entries.extend([
            Entry::Line,
            entry("曲線をコピー", CurveCommand::Copy),
            entry("曲線を貼り付け", CurveCommand::Paste).enabled(self.curve_clipboard.is_some()),
            entry("すべて選択", CurveCommand::SelectAll),
        ]);
        entries
    }

    /// グラフ上のドラッグ中なら反映して `true`。
    pub(super) fn curve_drag(&mut self, at: [f32; 2]) -> bool {
        let keys = Modifiers {
            straight: self.held().shift,
            broken: self.held().alt,
        };
        let Some(editor) = &mut self.curve else {
            return false;
        };
        if editor.drag.is_none() {
            return false;
        }
        let world = self.store.state().workspace.active().world();
        if let Some(action) = editor.drag_to(world, at, keys) {
            // 最初の変更から解放までを 1 件の履歴にする。
            if !std::mem::replace(&mut editor.grouped, true) {
                self.begin_group();
            }
            self.act(action);
        }
        true
    }

    pub(super) fn curve_release(&mut self) -> bool {
        let Some(editor) = &mut self.curve else {
            return false;
        };
        if editor.drag.take().is_none() {
            return false;
        }
        if std::mem::take(&mut editor.grouped) {
            self.end_group();
        }
        true
    }

    pub(super) fn curve_wheel(&mut self, at: [f32; 2], [dx, dy]: [f32; 2]) {
        let shift = self.held().shift;
        let Some(editor) = &mut self.curve else {
            return;
        };
        if shift {
            editor.viewport.pan(editor.rect, [dx + dy, 0.0]);
        } else if dy != 0.0 {
            let factor = if dy > 0.0 { 1.0 / ZOOM_STEP } else { ZOOM_STEP };
            editor.viewport.zoom(editor.rect, at, factor);
        }
    }

    /// 編集画面が受けるキーなら処理して `true`。元に戻すなどは通常の割当へ渡す。
    pub(super) fn curve_key(&mut self, key: &KeyBinding) -> bool {
        let Some(editor) = &self.curve else {
            return false;
        };
        let selected = editor.selected.clone();
        let step = if key.shift { NUDGE * 10.0 } else { NUDGE };
        let nudge = |app: &mut Self, delta| {
            app.reshape(|path, _| path.translate(&selected, delta));
        };
        match (key.ctrl, key.key.as_str()) {
            (false, "Escape") => self.curve_command(CurveCommand::Close),
            (false, "Delete" | "Backspace") => self.curve_command(CurveCommand::Delete),
            (true, "a") => self.curve_command(CurveCommand::SelectAll),
            (true, "c") => self.curve_command(CurveCommand::Copy),
            (true, "v") => self.curve_command(CurveCommand::Paste),
            (false, "Left") => nudge(self, [-step, 0.0]),
            (false, "Right") => nudge(self, [step, 0.0]),
            (false, "Up") => nudge(self, [0.0, step]),
            (false, "Down") => nudge(self, [0.0, -step]),
            _ => return false,
        }
        true
    }
}
