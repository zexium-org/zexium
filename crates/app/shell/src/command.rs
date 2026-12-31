//! 画面の操作。編集は全て `AnyAction` で、それ以外は表示だけを変える。

use std::path::PathBuf;

use contixion::icons::IconName;
use contixion::widgets::MenuItemData;
use zexium_actions::{AnyAction, CommandId, TrackRef};
use zexium_easing_standard::{Joint, Shape};

use crate::app::extensions::Call;
use crate::control::{Setting, Target};
use crate::dialog::{After, DialogKind};
use crate::dock::{Direction, Panel, Path};

/// OS のファイル選択で決めるもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Project,
    Media {
        frame: i32,
        layer: i32,
    },
    /// 拡張が読み込むファイル。
    Import {
        extensions: Vec<String>,
        frame: i32,
        layer: i32,
    },
    ExportTo,
    Path {
        target: Target,
        folder: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Act(AnyAction),
    Extension(Call),
    /// 選んでいるウィンドウの配置の変更。
    Dock(DockCommand),
    /// 1 件の履歴にまとめる編集。
    Group(Vec<AnyAction>),
    Set(Target, Setting),
    Dialog(DialogKind),
    Submit,
    /// 書き出しの欄の値をプリセットに保存する。
    SavePreset,
    DeletePreset,
    CloseDialog,
    Pick(Pick),
    /// 保存確認を経てプロジェクトタブを閉じる。
    CloseProject(usize),
    /// 保存確認の答え。`save` は保存してから続ける。
    Resolve {
        after: After,
        save: bool,
    },
    SceneMenu(i32),
    ZoomMenu,
    /// プレビューの操作子を切り替える。
    Tool(crate::preview::Tool),
    ToggleSection(String),
    EasingMenu(TrackRef),
    /// 区間の曲線の編集画面を開く。
    EditCurve(TrackRef),
    Curve(CurveCommand),
    /// 色の選択欄の開閉。`end` は区間の終了値。
    PickColor {
        target: TrackRef,
        end: bool,
    },
    /// 重ね順の `index` 番目への操作。`plugin` は音声プラグイン。
    StackMenu {
        id: usize,
        index: usize,
        count: usize,
        plugin: bool,
    },
    /// モーショントラッキングの解析。`index` は重ね順の位置。
    Track {
        id: usize,
        index: usize,
    },
    /// ショートカットの割当待ちを始める。
    Capture(CommandId),
    SelectAll,
}

/// 領域の操作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockCommand {
    Split { path: Path, direction: Direction },
    Show { path: Path, panel: Panel },
    Merge { path: Path },
    NewShell,
}

/// 曲線の編集画面の操作。
#[derive(Debug, Clone, PartialEq)]
pub enum CurveCommand {
    Close,
    Fit,
    Reverse,
    ToggleSnap,
    SelectAll,
    Delete,
    /// 横位置 `x` にアンカーを足す。
    Insert(f32),
    Joint(Joint),
    Shape(Shape),
    Copy,
    Paste,
    RemoveModifier(usize),
    SavePreset,
    DeletePreset(String),
}

impl Command {
    pub(crate) const fn action(action: CommandId) -> Self {
        Self::Act(AnyAction::Command(action))
    }
}

/// 選択されたファイル。
pub struct Picked {
    pub(crate) pick: Pick,
    pub(crate) paths: Vec<PathBuf>,
}

/// メニューの 1 項目と、選んだときの操作。
#[derive(Clone)]
pub enum Entry {
    Item {
        data: MenuItemData,
        command: Command,
    },
    Sub {
        label: String,
        icon: Option<IconName>,
        entries: Vec<Self>,
    },
    Line,
}

impl Entry {
    pub(crate) fn new(label: impl Into<String>, command: Command) -> Self {
        Self::Item {
            data: MenuItemData::new(label),
            command,
        }
    }

    pub(crate) fn sub(label: impl Into<String>, entries: Vec<Self>) -> Self {
        Self::Sub {
            label: label.into(),
            icon: None,
            entries,
        }
    }

    fn map(self, f: impl FnOnce(MenuItemData) -> MenuItemData) -> Self {
        match self {
            Self::Item { data, command } => Self::Item {
                data: f(data),
                command,
            },
            other => other,
        }
    }

    pub(crate) fn icon(self, name: IconName) -> Self {
        match self {
            Self::Sub { label, entries, .. } => Self::Sub {
                label,
                icon: Some(name),
                entries,
            },
            other => other.map(|data| data.with_icon(name)),
        }
    }

    pub(crate) fn shortcut(self, keys: Option<String>) -> Self {
        match keys {
            Some(keys) => self.map(|data| data.with_shortcut(keys)),
            None => self,
        }
    }

    pub(crate) fn checked(self, on: bool) -> Self {
        self.map(|data| data.with_checked(on))
    }

    pub(crate) fn enabled(self, on: bool) -> Self {
        self.map(|data| data.with_disabled(!on))
    }

    fn data(&self) -> MenuItemData {
        match self {
            Self::Item { data, .. } => data.clone(),
            Self::Sub {
                label,
                icon,
                entries,
            } => {
                let data = MenuItemData::submenu(label.clone(), items(entries));
                match icon {
                    Some(icon) => data.with_icon(*icon),
                    None => data,
                }
            }
            Self::Line => MenuItemData::divider(),
        }
    }
}

pub fn items(entries: &[Entry]) -> Vec<MenuItemData> {
    entries.iter().map(Entry::data).collect()
}

/// 外側の階層からの添字の列 `path` が指す操作。
pub fn command_at<'a>(entries: &'a [Entry], path: &[usize]) -> Option<&'a Command> {
    let (&index, rest) = path.split_first()?;
    match entries.get(index)? {
        Entry::Item { command, .. } if rest.is_empty() => Some(command),
        Entry::Sub { entries, .. } => command_at(entries, rest),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, Entry, command_at};

    #[test]
    fn nested_path_finds_the_command() {
        let entries = [
            Entry::Line,
            Entry::sub("sub", vec![Entry::new("item", Command::SelectAll)]),
        ];
        assert_eq!(command_at(&entries, &[1, 0]), Some(&Command::SelectAll));
        assert_eq!(command_at(&entries, &[0]), None);
        assert_eq!(command_at(&entries, &[1]), None);
    }
}
