//! 画面中央の対話。欄の並びか、選択肢の一覧を持つ。

use zexium_actions::{
    ALL_COMMANDS, AnyAction, CommandId, ExportSettings, PropertyAction, SessionAction,
    SettingsAction, SystemSettingValue, TimelineAction,
};
use zexium_foundation::num;
use zexium_infra::localization::{effect_category, effect_name, tr};
use zexium_project::ProjectMeta;
use zexium_session::Workspace;

use crate::command::Command;
use crate::control::{Choice, NumberSpec, Setting};
use crate::shortcuts;

pub mod export;
mod open;
#[cfg(test)]
mod tests;
mod view;

use open::system_fields;

const ROW: f32 = 28.0;
const LABEL_W: f32 = 210.0;

/// 保存確認の後に続ける操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    CloseTab(usize),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
    /// 起動時に主ウィンドウへ表示する、新規作成と履歴。
    Launcher,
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
    /// エフェクト`index`の値をプリセットにする。
    SavePreset {
        id: usize,
        index: usize,
    },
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

pub struct Dialog {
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
    /// 書き出しのプリセット。
    presets: Vec<(String, ExportSettings)>,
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
        if let (DialogKind::Export, export::PRESET, Setting::Choice(selected)) =
            (&self.kind, index, &setting)
        {
            self.apply_preset(*selected);
        }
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
        num::unsigned(self.number(index))
    }

    fn integer(&self, index: usize) -> i32 {
        num::trunc_i32(self.number(index))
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
        Ok(match &self.kind {
            DialogKind::Project => vec![self.project_settings()],
            DialogKind::Launcher => {
                if self.string(0).is_empty() {
                    return Err(tr("名前を入力してください"));
                }
                vec![
                    self.project_settings(),
                    AnyAction::Command(CommandId::SaveProject),
                ]
            }
            DialogKind::Scene(scene_id) => {
                vec![AnyAction::Settings(SettingsAction::SetSceneSettings {
                    scene_id: *scene_id,
                    name: self.string(0),
                    width: self.unsigned(1),
                    height: self.unsigned(2),
                    fps: self.unsigned(3),
                    grid_mode: i32::try_from(self.selected(4)).unwrap_or(i32::MAX),
                    grid_bpm: num::narrow(self.number(5)),
                    grid_offset: num::narrow(self.number(6)),
                    grid_interval: self.integer(7),
                    grid_subdivision: self.integer(8),
                    enable_snap: self
                        .fields
                        .get(9)
                        .is_some_and(|field| field.value == FieldValue::Toggle(true)),
                    magnetic_snap_range: self.integer(10),
                })]
            }
            DialogKind::System => system_fields(workspace.settings())
                .into_iter()
                .zip(&self.fields)
                .filter(|((_, old), new)| old.value != new.value)
                .filter_map(|((key, _), new)| {
                    let value = match &new.value {
                        FieldValue::Number(spec) => {
                            SystemSettingValue::Int(num::trunc_i32(spec.value))
                        }
                        FieldValue::Toggle(on) => SystemSettingValue::Bool(*on),
                        FieldValue::Choice(choice) => SystemSettingValue::Int(
                            i32::try_from(choice.selected).unwrap_or(i32::MAX),
                        ),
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
                let output_path = self.string(export::OUTPUT);
                if output_path.is_empty() {
                    return Err(tr("出力先を選択してください"));
                }
                vec![
                    // 書き出しは保存済みの内容を読む。
                    AnyAction::Command(CommandId::SaveProject),
                    AnyAction::Session(self.enqueue(output_path)),
                ]
            }
            DialogKind::SavePreset { id, index } => {
                vec![AnyAction::Settings(SettingsAction::SaveEffectPreset {
                    id: *id,
                    index: *index,
                    name: self.string(0),
                })]
            }
            DialogKind::InsertLayers(first) => vec![shift_layers(*first, 128, self.integer(0))],
            DialogKind::MoveLayers(_) => {
                let (first, last) = (self.integer(0) - 1, self.integer(1) - 1);
                if last < first {
                    return Err(tr("レイヤーの範囲が不正です"));
                }
                vec![shift_layers(first, last, self.integer(2))]
            }
            _ => Vec::new(),
        })
    }

    /// 欄の並びが持つプロジェクト設定。
    fn project_settings(&self) -> AnyAction {
        AnyAction::Settings(SettingsAction::SetProjectSettings {
            name: self.string(0),
            width: self.unsigned(1),
            height: self.unsigned(2),
            fps: self.unsigned(3),
            audio_sample_rate: self.unsigned(4),
            audio_channels: self.unsigned(5),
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
                    let world = workspace.active().world();
                    plugin.audio().is_some() == world.is_audio_object(*id)
                        && world.accepts_effect(*id, &plugin.id)
                })
                .map(|plugin| Item {
                    label: effect_name(plugin.name.as_str()),
                    detail: effect_category(plugin.category.as_str()),
                    command: property(PropertyAction::AddEffect {
                        id: *id,
                        effect_id: plugin.id.as_str().to_owned(),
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
            DialogKind::Open | DialogKind::Launcher => self
                .projects
                .iter()
                .map(|project| Item {
                    label: project.name.clone(),
                    detail: if self.kind == DialogKind::Launcher {
                        project.dir.display().to_string()
                    } else {
                        format!("{}x{} {}fps", project.width, project.height, project.fps)
                    },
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

const fn shift_layers(first: i32, last: i32, delta: i32) -> AnyAction {
    AnyAction::Timeline(TimelineAction::ShiftLayers { first, last, delta })
}
