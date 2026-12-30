//! ダイアログの内容を作る。

use super::{Dialog, DialogKind, Field, FieldValue, choice, number, text, toggle};
use crate::properties;
use zexium_actions::{AnyAction, PropertyAction, TrackRef};
use zexium_easing_standard::{CurveKind, EasingPayload, encode_payload, parse_payload};
use zexium_ecs::EcsWorld;
use zexium_ecs::resources::SystemSettingsResource;
use zexium_infra::localization::tr;
use zexium_session::Workspace;

/// 環境設定の欄。項目名と、欄に出す値。
pub(super) fn system_fields(s: &SystemSettingsResource) -> Vec<(&'static str, Field)> {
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
}
