//! メニューの内容。

use contixion::icons::IconName;
use zexium_actions::{AnyAction, CommandId, PropertyAction, SettingsAction, TimelineAction};
use zexium_ecs::EcsWorld;
use zexium_infra::localization::{object_name, tr};
use zexium_object_api::{AUDIO_STABLE_ID, IMAGE_STABLE_ID, VIDEO_STABLE_ID};
use zexium_session::Workspace;

mod easing;

pub(crate) use easing::{easing, key};

use crate::command::{Command, Entry, Pick};
use crate::control::{Setting, Target};
use crate::dialog::DialogKind;
use crate::properties::{number_actions, object_track};
use crate::shortcuts;
use crate::timeline::{zoom_percent, zoom_scale};

fn timeline(action: TimelineAction) -> Command {
    Command::Act(AnyAction::Timeline(action))
}

fn property(action: PropertyAction) -> Command {
    Command::Act(AnyAction::Property(action))
}

fn item(workspace: &Workspace, label: &str, icon: IconName, id: CommandId) -> Entry {
    Entry::new(tr(label), Command::action(id))
        .icon(icon)
        .shortcut(shortcuts::hint(workspace, id))
}

/// 表示中のパネル。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown {
    pub(crate) timeline: bool,
    pub(crate) properties: bool,
}

pub(crate) fn bar(ws: &Workspace, shown: Shown) -> Vec<(String, Vec<Entry>)> {
    let project = ws.active();
    let selected = !project.selection().is_empty();
    let range = project.selection_range().is_some();
    let menus = [
        (
            "ファイル",
            vec![
                item(
                    ws,
                    "新規プロジェクト",
                    IconName::FileAdd,
                    CommandId::NewProject,
                ),
                item(
                    ws,
                    "プロジェクトを開く",
                    IconName::FolderOpen,
                    CommandId::OpenProject,
                ),
                Entry::Line,
                item(
                    ws,
                    "上書き保存",
                    IconName::SaveFloppy,
                    CommandId::SaveProject,
                ),
                item(
                    ws,
                    "名前を付けて保存",
                    IconName::SaveFloppy,
                    CommandId::SaveProjectAs,
                ),
                Entry::Line,
                item(
                    ws,
                    "メディアの書き出し",
                    IconName::Export,
                    CommandId::ExportMedia,
                ),
                Entry::Line,
                item(
                    ws,
                    "プロジェクトを閉じる",
                    IconName::Close,
                    CommandId::CloseProjectTab,
                ),
                item(ws, "終了", IconName::Close, CommandId::Quit),
            ],
        ),
        (
            "編集",
            vec![
                item(ws, "元に戻す", IconName::Undo, CommandId::Undo).enabled(project.can_undo()),
                item(ws, "やり直す", IconName::Redo, CommandId::Redo).enabled(project.can_redo()),
                Entry::Line,
                item(ws, "切り取り", IconName::Cut, CommandId::Cut).enabled(selected),
                item(ws, "コピー", IconName::Copy, CommandId::Copy).enabled(selected),
                item(ws, "貼り付け", IconName::Paste, CommandId::Paste).enabled(ws.can_paste()),
                item(ws, "複製", IconName::Duplicate, CommandId::Duplicate).enabled(selected),
                item(ws, "削除", IconName::Delete, CommandId::DeleteSelected).enabled(selected),
                Entry::new(tr("すべて選択"), Command::SelectAll)
                    .shortcut(Some("Ctrl+A".to_owned())),
                Entry::Line,
                item(
                    ws,
                    "再生位置で分割",
                    IconName::Cut,
                    CommandId::SplitAtPlayhead,
                ),
                item(ws, "範囲を削除", IconName::Delete, CommandId::CutRange).enabled(range),
                item(
                    ws,
                    "範囲を削除して詰める",
                    IconName::Delete,
                    CommandId::CutRangeAndPack,
                )
                .enabled(range),
                item(
                    ws,
                    "リップル編集",
                    IconName::Layers,
                    CommandId::ToggleRipple,
                )
                .checked(ws.ripple()),
            ],
        ),
        (
            "設定",
            vec![
                item(
                    ws,
                    "プロジェクト設定",
                    IconName::Properties,
                    CommandId::ShowProjectSettings,
                ),
                item(
                    ws,
                    "シーン設定",
                    IconName::MovieCamera,
                    CommandId::ShowSceneSettings,
                ),
                Entry::Line,
                item(
                    ws,
                    "環境設定",
                    IconName::Settings,
                    CommandId::ShowSystemSettings,
                ),
                item(
                    ws,
                    "ショートカット",
                    IconName::Keyboard,
                    CommandId::ShowKeybindings,
                ),
            ],
        ),
        (
            "表示",
            vec![
                item(
                    ws,
                    "タイムライン",
                    IconName::Layers,
                    CommandId::ShowTimeline,
                )
                .checked(shown.timeline),
                item(
                    ws,
                    "オブジェクト設定",
                    IconName::Properties,
                    CommandId::ShowProperties,
                )
                .checked(shown.properties),
                item(
                    ws,
                    "プレビューのみ",
                    IconName::Video,
                    CommandId::ShowPreview,
                )
                .checked(!shown.timeline && !shown.properties),
                Entry::Line,
                item(ws, "拡大", IconName::ZoomIn, CommandId::ZoomIn),
                item(ws, "縮小", IconName::ZoomOut, CommandId::ZoomOut),
            ],
        ),
        (
            "ヘルプ",
            vec![
                Entry::new(tr("バージョン情報"), Command::Dialog(DialogKind::About))
                    .icon(IconName::InfoCircle),
            ],
        ),
    ];
    menus
        .into_iter()
        .map(|(label, entries)| (tr(label), entries))
        .collect()
}

/// `frame`・`layer` への追加。
fn add_object(frame: i32, layer: i32) -> Entry {
    let media = [VIDEO_STABLE_ID, IMAGE_STABLE_ID, AUDIO_STABLE_ID];
    let registry = zexium_objects::registry();
    let kinds = registry
        .iter()
        .enumerate()
        .filter(|(_, plugin)| !media.contains(&plugin.stable_id.as_str()))
        .filter_map(|(index, plugin)| {
            let kind = i32::try_from(index).ok()?;
            Some(Entry::new(
                object_name(&plugin.name),
                timeline(TimelineAction::AddObject {
                    frame,
                    layer,
                    kind,
                    duration: None,
                }),
            ))
        });
    let file = Entry::new(
        tr("メディアファイル…"),
        Command::Pick(Pick::Media { frame, layer }),
    )
    .icon(IconName::Video);
    Entry::sub(
        tr("オブジェクトを追加"),
        [file, Entry::Line].into_iter().chain(kinds).collect(),
    )
    .icon(IconName::Add)
}

pub(crate) fn grid(ws: &Workspace, frame: i32, layer: i32) -> Vec<Entry> {
    let project = ws.active();
    let scene = project.world().active_scene();
    vec![
        add_object(frame, layer),
        Entry::Line,
        item(ws, "元に戻す", IconName::Undo, CommandId::Undo).enabled(project.can_undo()),
        item(ws, "やり直す", IconName::Redo, CommandId::Redo).enabled(project.can_redo()),
        item(ws, "貼り付け", IconName::Paste, CommandId::Paste).enabled(ws.can_paste()),
        Entry::Line,
        Entry::new(
            tr("シーン設定"),
            Command::Dialog(DialogKind::Scene(Some(scene))),
        ),
        Entry::new(tr("プロジェクト設定"), Command::Dialog(DialogKind::Project)),
        Entry::new(tr("環境設定"), Command::Dialog(DialogKind::System)),
    ]
}

pub(crate) fn clip(ws: &Workspace, id: usize) -> Vec<Entry> {
    let project = ws.active();
    let world = project.world();
    let ids = project.selection();
    let clipping = world.get_clip_target(id).enabled;
    let mut entries = vec![
        item(ws, "削除", IconName::Delete, CommandId::DeleteSelected),
        item(ws, "分割", IconName::Cut, CommandId::SplitAtPlayhead),
        item(ws, "複製", IconName::Duplicate, CommandId::Duplicate),
        Entry::Line,
        item(ws, "切り取り", IconName::Cut, CommandId::Cut),
        item(ws, "コピー", IconName::Copy, CommandId::Copy),
        Entry::Line,
        Entry::new(
            tr("左へ詰める"),
            timeline(TimelineAction::PackLeft { ids: ids.clone() }),
        ),
        Entry::new(
            tr("切り取って詰める"),
            timeline(TimelineAction::CutAndPack { ids: ids.clone() }),
        ),
    ];
    if let Some(range) = project.selection_range() {
        entries.push(Entry::new(
            tr("範囲の外を切り落とす"),
            timeline(TimelineAction::ExtractSelection { ids, range }),
        ));
    }
    entries.push(Entry::Line);
    if world.is_audio_object(id) {
        entries.push(Entry::new(
            tr("音声プラグインを追加"),
            Command::Dialog(DialogKind::AddPlugin(id)),
        ));
    } else {
        entries.push(
            Entry::new(
                tr("上のオブジェクトでクリッピング"),
                property(PropertyAction::SetClipTargetParam {
                    id,
                    key: "enabled".to_owned(),
                    value: f32::from(u8::from(!clipping)),
                }),
            )
            .checked(clipping),
        );
    }
    entries.push(
        Entry::new(
            tr("エフェクトを追加"),
            Command::Dialog(DialogKind::AddEffect(id)),
        )
        .icon(IconName::Effects),
    );
    entries
}

pub(crate) fn layer(world: &EcsWorld, layer: i32) -> Vec<Entry> {
    let (visible, locked) = usize::try_from(layer)
        .ok()
        .and_then(|index| world.layer_states().get(index).copied())
        .unwrap_or((true, false));
    let count = i32::try_from(world.layer_states().len()).unwrap_or(i32::MAX);
    let shift = |label: &str, first, last, delta| {
        Entry::new(
            tr(label),
            timeline(TimelineAction::ShiftLayers { first, last, delta }),
        )
    };
    let all = |label: &str, visible| {
        Entry::new(
            tr(label),
            timeline(TimelineAction::SetAllLayersVisible { visible }),
        )
    };
    vec![
        shift("上に1行挿入", layer, count, 1),
        shift("下に1行挿入", layer + 1, count, 1),
        Entry::new(
            tr("複数レイヤーを挿入…"),
            Command::Dialog(DialogKind::InsertLayers(layer)),
        ),
        Entry::Line,
        shift("内容を1行上へ", layer, layer, -1),
        shift("内容を1行下へ", layer, layer, 1),
        Entry::new(
            tr("範囲を指定してレイヤー移動…"),
            Command::Dialog(DialogKind::MoveLayers(layer)),
        ),
        Entry::Line,
        Entry::new(
            tr("表示"),
            timeline(TimelineAction::ToggleLayerVisible { layer }),
        )
        .checked(visible),
        Entry::new(
            tr("ロック"),
            timeline(TimelineAction::ToggleLayerLocked { layer }),
        )
        .checked(locked),
        Entry::Line,
        all("すべて表示", true),
        all("すべて非表示", false),
    ]
}

pub(crate) fn scene(world: &EcsWorld, id: i32) -> Vec<Entry> {
    vec![
        Entry::new(
            tr("シーン設定"),
            Command::Dialog(DialogKind::Scene(Some(id))),
        )
        .icon(IconName::Settings),
        Entry::new(
            tr("シーンを削除"),
            timeline(TimelineAction::CloseScene { id }),
        )
        .icon(IconName::Delete)
        .enabled(id != 0 && world.scenes().len() > 1),
    ]
}

pub(crate) fn zoom(world: &EcsWorld) -> Vec<Entry> {
    let current = zoom_percent(world.zoom());
    [10, 25, 50, 75, 100, 150, 200, 300, 400]
        .into_iter()
        .map(|percent| {
            Entry::new(
                format!("{percent}%"),
                Command::Set(Target::Zoom, Setting::Number(percent.into())),
            )
            .checked(percent == current)
        })
        .collect()
}

/// `percent` 表示の倍率へ変える編集。
pub(crate) fn set_zoom(percent: f64) -> TimelineAction {
    TimelineAction::SetZoom {
        percent: (zoom_scale(percent as i32) * 100.0).round() as i32,
    }
}

/// エフェクトの値の保存と呼び出し。
fn presets(ws: &Workspace, id: usize, index: usize) -> Option<Entry> {
    let effect = ws
        .active()
        .world()
        .effect_stack_of(id)
        .into_iter()
        .nth(index)?;
    let names: Vec<&str> = ws.effect_presets(&effect.effect_id).collect();
    let save = Entry::new(
        tr("現在の値を保存…"),
        Command::Dialog(DialogKind::SavePreset { id, index }),
    );
    let mut entries: Vec<Entry> = names
        .iter()
        .map(|&name| {
            let name = name.to_owned();
            Entry::new(
                name.clone(),
                property(PropertyAction::ApplyEffectPreset { id, index, name }),
            )
        })
        .collect();
    if entries.is_empty() {
        entries.push(save);
    } else {
        let delete = names
            .iter()
            .map(|&name| {
                Entry::new(
                    name,
                    Command::Act(AnyAction::Settings(SettingsAction::DeleteEffectPreset {
                        effect_id: effect.effect_id.clone(),
                        name: name.to_owned(),
                    })),
                )
            })
            .collect();
        entries.extend([Entry::Line, save, Entry::sub(tr("削除"), delete)]);
    }
    Some(Entry::sub(tr("プリセット"), entries))
}

pub(crate) fn stack(
    ws: &Workspace,
    id: usize,
    index: usize,
    count: usize,
    plugin: bool,
) -> Vec<Entry> {
    let reorder = |to| {
        let from = index;
        property(if plugin {
            PropertyAction::ReorderAudioPlugin { id, from, to }
        } else {
            PropertyAction::ReorderEffect { id, from, to }
        })
    };
    let remove = property(if plugin {
        PropertyAction::RemoveAudioPlugin { id, index }
    } else {
        PropertyAction::RemoveEffect { id, index }
    });
    let mut entries = vec![
        Entry::new(tr("上へ"), reorder(index.saturating_sub(1)))
            .icon(IconName::OrderOneUp)
            .enabled(index > 0),
        Entry::new(tr("下へ"), reorder(index + 1))
            .icon(IconName::OrderOneDown)
            .enabled(index + 1 < count),
        Entry::Line,
        Entry::new(tr("削除"), remove).icon(IconName::Delete),
    ];
    if let Some(presets) = (!plugin).then(|| presets(ws, id, index)).flatten() {
        entries.extend([Entry::Line, presets]);
    }
    entries
}

pub(crate) fn preview(world: &EcsWorld, id: usize) -> Vec<Entry> {
    let reset = |label: &str, values: &[(&str, f32)]| {
        let actions = values
            .iter()
            .flat_map(|&(key, value)| number_actions(world, &object_track(id, key), false, value))
            .collect();
        Entry::new(tr(label), Command::Group(actions))
    };
    vec![
        reset("位置を中央へ戻す", &[("x", 0.0), ("y", 0.0)]),
        reset("拡大率を戻す", &[("scale_x", 1.0), ("scale_y", 1.0)]),
        reset(
            "回転を戻す",
            &[("rot_x", 0.0), ("rot_y", 0.0), ("rot_z", 0.0)],
        ),
    ]
}
