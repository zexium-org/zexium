//! 画面中央の対話。欄の並びか、選択肢の一覧を持つ。

use zexium_actions::{
    ALL_COMMANDS, AnyAction, CommandId, EncoderBackendKind, ExportCodecKind, PropertyAction,
    SessionAction, SettingsAction, SystemSettingValue, TimelineAction, TrackRef,
};
use zexium_easing_standard::CurveKind;
use zexium_infra::localization::{effect_category, effect_name, tr};
use zexium_project::ProjectMeta;
use zexium_session::Workspace;

use crate::command::Command;
use crate::control::{Choice, NumberSpec, Setting};
use crate::shortcuts;

mod open;
#[cfg(test)]
mod tests;
mod view;

pub(crate) use open::easing_action;
use open::system_fields;

const ROW: f32 = 28.0;
const LABEL_W: f32 = 210.0;
const CURVE: f32 = 140.0;

/// 保存確認の後に続ける操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    CloseTab(usize),
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DialogKind {
    Project,
    /// `None` は新しいシーン。
    Scene(Option<i32>),
    System,
    Keys,
    Open,
    SaveAs,
    Export,
    About,
    AddEffect(usize),
    AddPlugin(usize),
    Unsaved(After),
    /// `i32` 行目から挿入する。
    InsertLayers(i32),
    MoveLayers(i32),
    Curve(TrackRef),
}

#[derive(Debug, Clone, PartialEq)]
enum FieldValue {
    Number(NumberSpec),
    Toggle(bool),
    Choice(Choice),
    Text(String),
    /// 保存先。
    Output(String),
}

struct Field {
    label: String,
    value: FieldValue,
}

/// 一覧の 1 行。
struct Item {
    label: String,
    detail: String,
    command: Command,
}

pub(crate) struct Dialog {
    pub(crate) kind: DialogKind,
    title: String,
    fields: Vec<Field>,
    /// 一覧の行が実行する操作。直前の描画の順。
    commands: Vec<Command>,
    pub(crate) error: Option<String>,
    /// 割当を待っているコマンド。
    pub(crate) capture: Option<CommandId>,
    /// 開ける保存済みプロジェクト。
    projects: Vec<ProjectMeta>,
}

fn number(label: &str, value: impl Into<f64>, [min, max]: [f64; 2], decimals: usize) -> Field {
    Field {
        label: tr(label),
        value: FieldValue::Number(NumberSpec {
            value: value.into(),
            min,
            max,
            decimals,
        }),
    }
}

fn toggle(label: &str, on: bool) -> Field {
    Field {
        label: tr(label),
        value: FieldValue::Toggle(on),
    }
}

fn text(label: &str, value: impl Into<String>) -> Field {
    Field {
        label: tr(label),
        value: FieldValue::Text(value.into()),
    }
}

fn choice(label: &str, options: &[&str], selected: i32) -> Field {
    Field {
        label: tr(label),
        value: FieldValue::Choice(Choice {
            options: options.iter().map(|name| tr(name)).collect(),
            selected: usize::try_from(selected).unwrap_or(0),
        }),
    }
}

impl Dialog {
    pub(crate) fn set(&mut self, index: usize, setting: Setting) {
        let Some(field) = self.fields.get_mut(index) else {
            return;
        };
        match (&mut field.value, setting) {
            (FieldValue::Number(spec), Setting::Number(value)) => {
                spec.value = value.clamp(spec.min, spec.max);
            }
            (FieldValue::Toggle(on), Setting::Toggle(value)) => *on = value,
            (FieldValue::Choice(choice), Setting::Choice(index)) => choice.selected = index,
            (FieldValue::Text(text) | FieldValue::Output(text), Setting::Text(value)) => {
                *text = value;
            }
            _ => {}
        }
    }

    pub(crate) fn is_numeric(&self, index: usize) -> bool {
        matches!(
            self.fields.get(index).map(|field| &field.value),
            Some(FieldValue::Number(_))
        )
    }

    fn number(&self, index: usize) -> f64 {
        match self.fields.get(index).map(|field| &field.value) {
            Some(FieldValue::Number(spec)) => spec.value,
            _ => 0.0,
        }
    }

    fn unsigned(&self, index: usize) -> u32 {
        self.number(index) as u32
    }

    fn integer(&self, index: usize) -> i32 {
        self.number(index) as i32
    }

    fn selected(&self, index: usize) -> usize {
        match self.fields.get(index).map(|field| &field.value) {
            Some(FieldValue::Choice(choice)) => choice.selected,
            _ => 0,
        }
    }

    fn string(&self, index: usize) -> String {
        match self.fields.get(index).map(|field| &field.value) {
            Some(FieldValue::Text(text) | FieldValue::Output(text)) => text.trim().to_owned(),
            _ => String::new(),
        }
    }

    fn curve(&self) -> CurveKind {
        let [a, b, c, d] = [0, 1, 2, 3].map(|index| self.number(index) as f32);
        CurveKind::Bezier {
            handle_left: [a, b],
            handle_right: [c, d],
        }
    }

    /// 欄が欄の並びではなく一覧の検索に使われるか。
    const fn searches(&self) -> bool {
        matches!(
            self.kind,
            DialogKind::Keys
                | DialogKind::Open
                | DialogKind::AddEffect(_)
                | DialogKind::AddPlugin(_)
        )
    }

    /// 決定で行う編集。
    pub(crate) fn submit(&self, workspace: &Workspace) -> Result<Vec<AnyAction>, String> {
        let world = workspace.active().world();
        Ok(match &self.kind {
            DialogKind::Project => vec![AnyAction::Settings(SettingsAction::SetProjectSettings {
                name: self.string(0),
                width: self.unsigned(1),
                height: self.unsigned(2),
                fps: self.unsigned(3),
                audio_sample_rate: self.unsigned(4),
                audio_channels: self.unsigned(5),
            })],
            DialogKind::Scene(scene_id) => {
                vec![AnyAction::Settings(SettingsAction::SetSceneSettings {
                    scene_id: *scene_id,
                    name: self.string(0),
                    width: self.unsigned(1),
                    height: self.unsigned(2),
                    fps: self.unsigned(3),
                    grid_mode: self.selected(4) as i32,
                    grid_bpm: self.number(5) as f32,
                    grid_offset: self.number(6) as f32,
                    grid_interval: self.integer(7),
                    grid_subdivision: self.integer(8),
                    enable_snap: self.fields[9].value == FieldValue::Toggle(true),
                    magnetic_snap_range: self.integer(10),
                })]
            }
            DialogKind::System => system_fields(workspace.settings())
                .into_iter()
                .zip(&self.fields)
                .filter(|((_, old), new)| old.value != new.value)
                .filter_map(|((key, _), new)| {
                    let value = match &new.value {
                        FieldValue::Number(spec) => SystemSettingValue::Int(spec.value as i32),
                        FieldValue::Toggle(on) => SystemSettingValue::Bool(*on),
                        FieldValue::Choice(choice) => {
                            SystemSettingValue::Int(choice.selected as i32)
                        }
                        FieldValue::Text(_) | FieldValue::Output(_) => return None,
                    };
                    Some(AnyAction::Settings(SettingsAction::SetSystemSetting {
                        key: key.to_owned(),
                        value,
                    }))
                })
                .collect(),
            DialogKind::SaveAs => {
                let name = self.string(0);
                if name.is_empty() {
                    return Err(tr("名前を入力してください"));
                }
                vec![AnyAction::Session(SessionAction::SaveProjectAs { name })]
            }
            DialogKind::Export => {
                let output_path = self.string(0);
                if output_path.is_empty() {
                    return Err(tr("出力先を選択してください"));
                }
                vec![
                    // 書き出しは保存済みの内容を読む。
                    AnyAction::Command(zexium_actions::Action::SaveProject),
                    AnyAction::Session(SessionAction::EnqueueExport {
                        output_path,
                        codec: [ExportCodecKind::H264, ExportCodecKind::H265][self.selected(1)],
                        backend: [
                            EncoderBackendKind::Auto,
                            EncoderBackendKind::GpuVideo,
                            EncoderBackendKind::Gstreamer,
                        ][self.selected(2)],
                        average_bitrate: self.unsigned(3) * 1000,
                        max_bitrate: self.unsigned(4) * 1000,
                        start_frame: self.integer(5),
                        end_frame: self.integer(6),
                    }),
                ]
            }
            DialogKind::InsertLayers(first) => vec![shift_layers(*first, 128, self.integer(0))],
            DialogKind::MoveLayers(_) => {
                let (first, last) = (self.integer(0) - 1, self.integer(1) - 1);
                if last < first {
                    return Err(tr("レイヤーの範囲が不正です"));
                }
                vec![shift_layers(first, last, self.integer(2))]
            }
            DialogKind::Curve(target) => easing_action(world, target, self.curve())
                .into_iter()
                .collect(),
            _ => Vec::new(),
        })
    }

    fn items(&self, workspace: &Workspace, query: &str) -> Vec<Item> {
        let query = query.to_lowercase();
        let hit = |item: &Item| {
            query.is_empty()
                || item.label.to_lowercase().contains(&query)
                || item.detail.to_lowercase().contains(&query)
        };
        let property = |action| Command::Act(AnyAction::Property(action));
        let items: Vec<Item> = match &self.kind {
            DialogKind::AddEffect(id) => zexium_effects::loader::registry()
                .iter()
                .filter(|plugin| {
                    // 音声オブジェクトには音声エフェクトだけ、他には画像エフェクトだけを出す。
                    plugin.audio().is_some() == workspace.active().world().is_audio_object(*id)
                })
                .map(|plugin| Item {
                    label: effect_name(plugin.name()),
                    detail: effect_category(plugin.category()),
                    command: property(PropertyAction::AddEffect {
                        id: *id,
                        effect_id: plugin.id().to_owned(),
                    }),
                })
                .collect(),
            DialogKind::AddPlugin(id) => zexium_audio::plugin_registry::get_all()
                .into_iter()
                .map(|entry| Item {
                    label: entry.name,
                    detail: entry.vendor,
                    command: property(PropertyAction::AddAudioPlugin {
                        id: *id,
                        selected_id: entry.plugin_id,
                    }),
                })
                .collect(),
            DialogKind::Open => self
                .projects
                .iter()
                .map(|project| Item {
                    label: project.name.clone(),
                    detail: format!("{}x{} {}fps", project.width, project.height, project.fps),
                    command: Command::Act(AnyAction::Session(SessionAction::OpenProject {
                        dir: project.dir.to_string_lossy().into_owned(),
                    })),
                })
                .collect(),
            DialogKind::Keys => ALL_COMMANDS
                .iter()
                .map(|&id| Item {
                    label: tr(shortcuts::label(id)),
                    detail: if self.capture == Some(id) {
                        tr("キーを押してください")
                    } else {
                        shortcuts::bindings(workspace, id)
                            .iter()
                            .map(shortcuts::describe)
                            .collect::<Vec<_>>()
                            .join(" / ")
                    },
                    command: Command::Capture(id),
                })
                .collect(),
            _ => Vec::new(),
        };
        items.into_iter().filter(hit).collect()
    }

    /// 一覧の `index` 行目の操作。
    pub(crate) fn command(&self, index: usize) -> Option<Command> {
        self.commands.get(index).cloned()
    }
}

fn shift_layers(first: i32, last: i32, delta: i32) -> AnyAction {
    AnyAction::Timeline(TimelineAction::ShiftLayers { first, last, delta })
}
