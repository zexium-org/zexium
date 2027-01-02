//! 配置の変更と保存、選んでいるウィンドウのパネルの位置。

use std::path::{Path, PathBuf};

use contixion::platform::{Window, WindowKey};
use zexium_foundation::num;

use super::ShellApp;
use crate::command::DockCommand;
use crate::dock::{Layout, Panel};
use crate::style::{Rect, contains};

/// 追加のウィンドウの識別子の始まり。下位は配置の番号。
const SHELLS: u64 = 1 << 48;

fn layout_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings").join("layout.json")
}

/// 前回の配置。未作成は空のウィンドウ 1 つ。
pub fn load_layout(data_dir: &Path) -> Layout {
    std::fs::read_to_string(layout_path(data_dir))
        .map_or_else(|_| Layout::default(), |json| Layout::parse(&json))
}

pub(super) fn shell_key(id: u32) -> WindowKey {
    if id == 0 {
        WindowKey::MAIN
    } else {
        WindowKey(SHELLS + u64::from(id))
    }
}

/// `key` がパネルを置くウィンドウなら、その配置の番号。
pub(super) fn shell_of(key: WindowKey) -> Option<u32> {
    if key == WindowKey::MAIN {
        return Some(0);
    }
    u32::try_from(key.0.checked_sub(SHELLS)?).ok()
}

impl ShellApp<'_> {
    pub(super) fn shell_id(&self) -> Option<u32> {
        shell_of(self.window)
    }

    /// 選んでいるウィンドウに表示中の `panel` の内容の矩形。
    pub(super) fn panel_rect(&self, panel: Panel) -> Option<Rect> {
        self.panels
            .iter()
            .find(|(shown, _)| *shown == panel)
            .map(|&(_, rect)| rect)
    }

    pub(super) fn over(&self, panel: Panel, at: [f32; 2]) -> bool {
        self.panel_rect(panel)
            .is_some_and(|rect| contains(rect, at))
    }

    /// タイムラインの、オブジェクトを置く面の上か。
    pub(super) fn in_grid(&self, at: [f32; 2]) -> bool {
        self.panel_rect(Panel::Timeline).is_some() && self.timeline.contains(at)
    }

    pub(super) fn save_layout(&self) {
        let path = layout_path(self.workspace().data_dir());
        let saved = serde_json::to_string(&self.layout)
            .map_err(std::io::Error::from)
            .and_then(|json| {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&path, json))
            });
        if let Err(error) = saved {
            eprintln!("[Zexium] 配置を保存できません: {error}");
        }
    }

    pub(super) fn dock(&mut self, command: DockCommand) {
        let Some(id) = self.shell_id() else {
            return;
        };
        match command {
            DockCommand::Split { path, direction } => self.layout.split(id, &path, direction),
            DockCommand::Show { path, panel } => self.layout.show(id, &path, panel),
            DockCommand::Merge { path } => self.layout.merge(id, &path),
            DockCommand::NewShell => self.layout.add_shell(),
        }
        self.save_layout();
    }

    /// 開いていれば閉じ、なければ開く。
    pub(super) fn toggle_panel(&mut self, panel: Panel) {
        if self.layout.contains(panel) {
            self.layout.close(panel);
        } else {
            self.layout.reveal(self.shell_id().unwrap_or(0), panel);
        }
        self.save_layout();
    }

    /// 次の起動で使う寸法を覚える。保存は配置の変更と終了の時。
    pub(super) fn record_size(&mut self, id: u32, size: [f32; 2]) {
        let size = size.map(|side| u32::try_from(num::round_i32(f64::from(side))).unwrap_or(0));
        if let Some(shell) = self.layout.shell_mut(id)
            && size.iter().all(|&side| side > 0)
        {
            shell.size = size;
        }
    }

    pub(super) fn record_position(&mut self, window: &Window) {
        if let Some(id) = shell_of(window.key())
            && let Some(position) = window.position()
            && let Some(shell) = self.layout.shell_mut(id)
        {
            shell.position = Some(position);
        }
    }
}
