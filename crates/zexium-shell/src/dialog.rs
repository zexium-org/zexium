//! 画面中央の対話。欄の並びか、選択肢の一覧を持つ。

use contixion::icons::IconName;
use contixion::widget::{ScrollHost, WidgetId};
use contixion::widgets::view::View;
use contixion::widgets::{DialogState, ListViewPart, ListViewState, UnderlayState};

use zexium_actions::{
    ALL_COMMANDS, AnyAction, CommandId, EncoderBackendKind, ExportCodecKind, PropertyAction,
    SessionAction, SettingsAction, SystemSettingValue, TimelineAction, TrackRef,
};
use zexium_easing_standard::{CurveKind, EasingPayload, ease, encode_payload, parse_payload};
use zexium_ecs::EcsWorld;
use zexium_ecs::resources::SystemSettingsResource;
use zexium_infra::localization::{effect_category, effect_name, tr};
use zexium_project::ProjectMeta;
use zexium_session::Workspace;

use crate::app::Slot;
use crate::command::{Command, Pick};
use crate::control::{Choice, NumberSpec, Painter, Setting, Target};
use crate::properties;
use crate::shortcuts;
use crate::style::{ERROR, Style};
use crate::surface::Part;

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

/// 環境設定の欄。項目名と、欄に出す値。
fn system_fields(s: &SystemSettingsResource) -> Vec<(&'static str, Field)> {
    vec![
        (
            "autosave_enabled",
            toggle("自動保存を有効化", s.autosave_enabled),
        ),
        (
            "autosave_interval_sec",
            number(
                "自動保存間隔（秒）",
                s.autosave_interval_sec,
                [10.0, 3600.0],
                0,
            ),
        ),
        ("theme_dark", toggle("ダークテーマ", s.theme_dark)),
        (
            "worker_threads",
            number(
                "ワーカースレッド数（0=自動）",
                s.worker_threads,
                [0.0, 64.0],
                0,
            ),
        ),
        (
            "audio_max_block_size",
            number(
                "オーディオ最大ブロックサイズ",
                s.audio_max_block_size,
                [64.0, 8192.0],
                0,
            ),
        ),
        (
            "decode_backend",
            choice(
                "映像デコードバックエンド",
                &["自動", "GPU固定", "CPU固定"],
                s.decode_backend,
            ),
        ),
        (
            "hw_decode_extra_frames",
            number(
                "HWデコードサーフェス予備数",
                s.hw_decode_extra_frames,
                [0.0, 64.0],
                0,
            ),
        ),
        (
            "max_group_chain_depth",
            number(
                "グループの最大の深さ",
                s.max_group_chain_depth,
                [1.0, 64.0],
                0,
            ),
        ),
        (
            "default_snap",
            toggle("スナップを既定で有効化", s.default_snap),
        ),
        (
            "magnetic_snap_range",
            number(
                "磁力スナップ範囲（px）",
                s.magnetic_snap_range,
                [0.0, 100.0],
                0,
            ),
        ),
        (
            "check_update_on_startup",
            toggle("起動時に更新を確認", s.check_update_on_startup),
        ),
        (
            "crash_reporting_enabled",
            toggle("クラッシュ報告を送信", s.crash_reporting_enabled),
        ),
    ]
}

/// `target` の現在の区間の始点。
fn section_start(world: &EcsWorld, target: &TrackRef) -> Option<zexium_ecs::types::Keyframe> {
    let keys = properties::keys(world, target);
    let at = properties::section(&keys, world.current_frame());
    keys.into_iter().nth(at)
}

/// 区間の始点へイージングを付ける編集。
pub(crate) fn easing_action(
    world: &EcsWorld,
    target: &TrackRef,
    kind: CurveKind,
) -> Option<AnyAction> {
    let key = section_start(world, target)?;
    let payload = EasingPayload {
        kind,
        ..parse_payload(&key.engine_payload)
    };
    Some(AnyAction::Property(PropertyAction::SetKeyframe {
        target: target.clone(),
        frame: key.frame,
        value: key.value,
        engine_id: properties::zexium_easing_id().to_owned(),
        engine_payload: encode_payload(&payload),
    }))
}

impl Dialog {
    pub(crate) fn new(kind: DialogKind, workspace: &Workspace) -> Self {
        let world = workspace.active().world();
        let (title, fields) = match &kind {
            DialogKind::Project => {
                let p = world.get_project();
                (
                    "プロジェクト設定",
                    vec![
                        text("名前", p.name),
                        number("幅", p.width, [16.0, 16384.0], 0),
                        number("高さ", p.height, [16.0, 16384.0], 0),
                        number("フレームレート", p.fps, [1.0, 480.0], 0),
                        number(
                            "サンプリングレート",
                            p.audio_sample_rate,
                            [8000.0, 192_000.0],
                            0,
                        ),
                        number("音声チャンネル数", p.audio_channels, [1.0, 8.0], 0),
                    ],
                )
            }
            DialogKind::Scene(id) => {
                let mut s = world
                    .get_scene(id.unwrap_or_else(|| world.active_scene()))
                    .unwrap_or_default();
                if id.is_none() {
                    s.name = format!("Scene {}", world.scenes().len() + 1);
                }
                (
                    if id.is_some() {
                        "シーン設定"
                    } else {
                        "新規シーン作成"
                    },
                    vec![
                        text("名前", s.name),
                        number("幅", s.width, [16.0, 16384.0], 0),
                        number("高さ", s.height, [16.0, 16384.0], 0),
                        number("フレームレート", s.fps, [1.0, 480.0], 0),
                        choice("グリッド", &["自動", "BPM", "フレーム"], s.grid_mode),
                        number("BPM", s.grid_bpm, [1.0, 999.0], 2),
                        number("オフセット（秒）", s.grid_offset, [-60.0, 60.0], 3),
                        number("間隔（フレーム）", s.grid_interval, [1.0, 1000.0], 0),
                        number("拍の分割数", s.grid_subdivision, [1.0, 64.0], 0),
                        toggle("スナップ", s.enable_snap),
                        number(
                            "磁力スナップ範囲（px）",
                            s.magnetic_snap_range,
                            [0.0, 100.0],
                            0,
                        ),
                    ],
                )
            }
            DialogKind::System => (
                "環境設定",
                system_fields(workspace.settings())
                    .into_iter()
                    .map(|(_, field)| field)
                    .collect(),
            ),
            DialogKind::Keys => ("ショートカット", vec![text("検索", "")]),
            DialogKind::Open => ("プロジェクトを開く", vec![text("検索", "")]),
            DialogKind::SaveAs => (
                "名前を付けて保存",
                vec![text("名前", world.get_project().name)],
            ),
            DialogKind::Export => {
                let last = world.total_frames();
                let end = world
                    .get_timeline_objects()
                    .iter()
                    .map(|object| object.end_frame)
                    .max()
                    .unwrap_or(last);
                (
                    "メディアの書き出し",
                    vec![
                        Field {
                            label: tr("出力先"),
                            value: FieldValue::Output(String::new()),
                        },
                        choice("コーデック", &["H.264", "H.265"], 0),
                        choice("エンコーダー", &["自動", "GPU Video", "GStreamer"], 0),
                        number("平均ビットレート（kbps）", 12_000, [100.0, 400_000.0], 0),
                        number("最大ビットレート（kbps）", 20_000, [100.0, 400_000.0], 0),
                        number("開始フレーム", 0, [0.0, last.into()], 0),
                        number("終了フレーム", (end - 1).max(0), [0.0, last.into()], 0),
                    ],
                )
            }
            DialogKind::About => ("バージョン情報", Vec::new()),
            DialogKind::AddEffect(_) => ("エフェクトを追加", vec![text("検索", "")]),
            DialogKind::AddPlugin(_) => ("音声プラグインを追加", vec![text("検索", "")]),
            DialogKind::Unsaved(_) => ("未保存の変更", Vec::new()),
            DialogKind::InsertLayers(_) => (
                "複数レイヤーを挿入",
                vec![number("行数", 1, [1.0, 100.0], 0)],
            ),
            DialogKind::MoveLayers(layer) => (
                "範囲を指定してレイヤー移動",
                vec![
                    number("最初のレイヤー", layer + 1, [1.0, 128.0], 0),
                    number("最後のレイヤー", layer + 1, [1.0, 128.0], 0),
                    number("移動する行数", 1, [-127.0, 127.0], 0),
                ],
            ),
            DialogKind::Curve(target) => {
                let kind =
                    section_start(world, target).map(|key| parse_payload(&key.engine_payload).kind);
                let (left, right) = match kind {
                    Some(CurveKind::Bezier {
                        handle_left,
                        handle_right,
                    }) => (handle_left, handle_right),
                    _ => ([0.42, 0.0], [0.58, 1.0]),
                };
                (
                    "ベジェ曲線",
                    vec![
                        number("始点ハンドル X", left[0], [0.0, 1.0], 3),
                        number("始点ハンドル Y", left[1], [-2.0, 3.0], 3),
                        number("終点ハンドル X", right[0], [0.0, 1.0], 3),
                        number("終点ハンドル Y", right[1], [-2.0, 3.0], 3),
                    ],
                )
            }
        };
        let projects = if kind == DialogKind::Open {
            zexium_project::list_projects()
        } else {
            Vec::new()
        };
        Self {
            projects,
            kind,
            title: tr(title),
            fields,
            commands: Vec::new(),
            error: None,
            capture: None,
        }
    }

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

    /// `query` は入力中の検索語。
    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        workspace: &Workspace,
        query: Option<&str>,
        state: &mut ListViewState,
        [w, h]: [f32; 2],
    ) -> View {
        let style = painter.style;
        let width = 560.0f32.min(w - 32.0);
        // `Dialog` の左右の余白。
        let inner = width - 48.0;
        let backdrop = UnderlayState::new()
            .with_open(true)
            .view(style.theme, style.scale, [w, h])
            .target(painter.surface.tag(Part::Backdrop));
        let body_tag = painter.surface.tag(Part::DialogBody);
        let fields: Vec<View> = (0..self.fields.len())
            .map(|index| self.field(painter, index, inner))
            .collect();
        let items = if self.searches() {
            self.items(workspace, query.unwrap_or(&self.string(0)))
        } else {
            Vec::new()
        };
        self.commands = items.iter().map(|item| item.command.clone()).collect();
        let list_h = if self.searches() {
            (h * 0.5).max(ROW)
        } else {
            0.0
        };
        let mut content = fields;
        content.extend(self.notes(style, inner));
        if self.searches() {
            content.push(list(painter, state, &items, [inner, list_h]));
        }
        if matches!(self.kind, DialogKind::Curve(_)) {
            content.push(self.curve_view(style));
        }
        if let Some(error) = &self.error {
            content.push(style.cell(error.clone(), [inner, ROW], ERROR));
        }
        content.push(self.buttons(painter, inner));
        let mut frame = DialogState::new(self.title.clone());
        // 閉じる操作は下段のボタンが持つ。
        frame.dismissable = false;
        // 欄の間隔は各行の高さが持つため、まとめて 1 つの子にする。
        let rows = View::column().width(inner).gap(4.0).with_all(content);
        let body = frame
            .view_with(style.theme, style.scale, vec![rows])
            .min_width(width)
            .max_width(width)
            .target(body_tag);
        View::boxed().size(w, h).with(backdrop).with(
            View::column()
                .size(w, h)
                .align_center()
                .justify_center()
                .with(body),
        )
    }

    fn field(&self, painter: &mut Painter, index: usize, inner: f32) -> View {
        let Field { label, value } = &self.fields[index];
        let target = Target::Field(index);
        let size = [inner - LABEL_W, ROW - 4.0];
        let input = match value.clone() {
            FieldValue::Number(spec) => painter.number(target, spec, size),
            FieldValue::Toggle(on) => painter.toggle(target, on, size),
            FieldValue::Choice(choice) => painter.choice(target, choice, size),
            FieldValue::Text(text) => painter.text(target, text, size),
            FieldValue::Output(path) => {
                let [w, h] = size;
                let pick = Command::Pick(Pick::ExportTo);
                View::row()
                    .size(w, h)
                    .with(painter.text(target, path, [w - h, h]))
                    .with(painter.icon(IconName::FolderOpen, pick, [h, h], false))
            }
        };
        View::row()
            .size(inner, ROW)
            .align_center()
            .with(painter.caption(label.clone(), [LABEL_W, ROW]))
            .with(input)
    }

    fn notes(&self, style: Style, inner: f32) -> Vec<View> {
        let lines = match self.kind {
            DialogKind::About => vec![
                format!("Zexium {}", env!("CARGO_PKG_VERSION")),
                "https://github.com/zexium-org/zexium".to_owned(),
            ],
            DialogKind::Unsaved(_) => {
                vec![tr("変更が保存されていません。保存しますか？")]
            }
            DialogKind::Keys => vec![tr("項目を押してからキーを押すと割り当てる")],
            _ => Vec::new(),
        };
        lines
            .into_iter()
            .map(|line| style.cell(line, [inner, ROW], style.text()))
            .collect()
    }

    fn curve_view(&self, style: Style) -> View {
        const STEPS: u8 = 60;
        let payload = EasingPayload {
            kind: self.curve(),
            ..EasingPayload::linear()
        };
        let dots = (0..=STEPS).map(|step| {
            let t = f32::from(step) / f32::from(STEPS);
            // 行き過ぎる曲線も収まるよう、上下に余白を置く。
            let y = CURVE * (0.8 - 0.6 * ease(&payload, t));
            View::boxed()
                .size(3.0, 3.0)
                .fill(style.accent())
                .at(t * (CURVE * 2.0 - 3.0), y.clamp(0.0, CURVE - 3.0))
        });
        View::boxed()
            .size(CURVE * 2.0, CURVE)
            .fill(style.base())
            .with_all(dots)
    }

    fn buttons(&self, painter: &mut Painter, inner: f32) -> View {
        let size = [110.0, ROW];
        let mut row = View::row()
            .size(inner, ROW + 12.0)
            .gap(8.0)
            .align_center()
            .justify_end();
        let mut push = |label: &str, command, primary| {
            let button = painter.button(tr(label), command, size, primary);
            let done = std::mem::replace(&mut row, View::empty());
            row = done.with(button);
        };
        match &self.kind {
            DialogKind::About => push("閉じる", Command::CloseDialog, true),
            DialogKind::AddEffect(_) | DialogKind::AddPlugin(_) => {
                push("キャンセル", Command::CloseDialog, false);
            }
            DialogKind::Keys => {
                push(
                    "既定へ戻す",
                    Command::Act(AnyAction::Settings(SettingsAction::ResetAllKeybindings)),
                    false,
                );
                push("閉じる", Command::CloseDialog, true);
            }
            DialogKind::Open => {
                push("フォルダを選択", Command::Pick(Pick::Project), false);
                push("キャンセル", Command::CloseDialog, false);
            }
            DialogKind::Unsaved(after) => {
                let resolve = |save| Command::Resolve {
                    after: *after,
                    save,
                };
                push("キャンセル", Command::CloseDialog, false);
                push("保存しない", resolve(false), false);
                push("保存", resolve(true), true);
            }
            _ => {
                push("キャンセル", Command::CloseDialog, false);
                push("OK", Command::Submit, true);
            }
        }
        row
    }
}

fn shift_layers(first: i32, last: i32, delta: i32) -> AnyAction {
    AnyAction::Timeline(TimelineAction::ShiftLayers { first, last, delta })
}

fn list(painter: &Painter, state: &mut ListViewState, items: &[Item], [w, h]: [f32; 2]) -> View {
    let style = painter.style;
    state.row_count = items.len();
    state.view_rows(
        style.theme,
        style.scale,
        [w, h],
        |index| {
            let item = &items[index];
            // 行の左右の余白を除く幅。
            let inner = w - 18.0;
            View::row()
                .with(style.cell(item.label.clone(), [inner * 0.6, ROW], style.text()))
                .with(style.cell(item.detail.clone(), [inner * 0.4, ROW], style.sub()))
        },
        |part| match part {
            ListViewPart::Row(index) => WidgetId::new(Slot::DialogList, Some(index)).tag(),
            ListViewPart::Scroll(part) => ScrollHost::window(Slot::DialogList).tag(part),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{Dialog, DialogKind};
    use crate::control::Setting;
    use zexium_actions::{AnyAction, SettingsAction};
    use zexium_session::Workspace;

    #[test]
    fn system_dialog_submits_only_changed_items() {
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::new(dir.path().to_path_buf());
        let mut dialog = Dialog::new(DialogKind::System, &workspace);
        assert_eq!(dialog.submit(&workspace), Ok(Vec::new()));
        let old = workspace.settings().theme_dark;
        dialog.set(2, Setting::Toggle(!old));
        let actions = dialog.submit(&workspace).unwrap();
        assert!(matches!(
            actions.as_slice(),
            [AnyAction::Settings(SettingsAction::SetSystemSetting { key, .. })] if key == "theme_dark"
        ));
        for action in actions {
            workspace.apply(action).unwrap();
        }
        assert_ne!(workspace.settings().theme_dark, old);
    }

    #[test]
    fn invalid_input_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = Workspace::new(dir.path().to_path_buf());
        let mut dialog = Dialog::new(DialogKind::MoveLayers(4), &workspace);
        dialog.set(1, Setting::Number(1.0));
        assert!(dialog.submit(&workspace).is_err());
    }
}
