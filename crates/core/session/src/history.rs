//! 開くか保存したプロジェクトの履歴。新しい順。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zexium_project::ProjectMeta;

use crate::Workspace;

const LIMIT: usize = 20;

impl Workspace {
    /// 読み込める履歴のプロジェクト。新しい順。
    #[must_use]
    pub fn recent_projects(&self) -> Vec<ProjectMeta> {
        self.history()
            .iter()
            .filter_map(|dir| zexium_project::load_project(dir))
            .collect()
    }

    /// `dir` を履歴の先頭にする。記録の失敗は、完了した編集を失敗にしない。
    pub(crate) fn remember(&self, dir: &Path) {
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let mut history = self.history();
        history.retain(|old| *old != dir);
        history.insert(0, dir);
        history.truncate(LIMIT);
        let path = self.history_path();
        let written = serde_json::to_vec_pretty(&history)
            .map_err(std::io::Error::from)
            .and_then(|bytes| {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&path, bytes))
            });
        if let Err(error) = written {
            eprintln!("[Zexium] 履歴を保存できません: {error}");
        }
    }

    fn history_path(&self) -> PathBuf {
        self.data_dir().join("settings").join("recent.json")
    }

    /// 履歴がまだ無ければ、保存先にあるプロジェクトを更新の新しい順に使う。
    fn history(&self) -> Vec<PathBuf> {
        if let Ok(bytes) = std::fs::read(self.history_path()) {
            return serde_json::from_slice(&bytes).unwrap_or_default();
        }
        let mut saved = zexium_project::list_projects(&self.projects_dir());
        saved.sort_by_key(|project| std::cmp::Reverse::<SystemTime>(project.modified));
        saved
            .into_iter()
            .take(LIMIT)
            .map(|project| project.dir.canonicalize().unwrap_or(project.dir))
            .collect()
    }
}
