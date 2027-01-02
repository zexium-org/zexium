use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use zexium_project::export::{QueueState, RenderQueue};

use crate::Workspace;

/// 書き出しスレッドと共有する進捗（処理済みフレーム数, 総フレーム数）。
#[derive(Default, Clone)]
pub struct ExportProgress(Arc<(AtomicI32, AtomicI32)>);

impl ExportProgress {
    pub(crate) fn reporter(&self) -> Box<dyn FnMut(i32, i32) + Send> {
        let shared = self.0.clone();
        Box::new(move |done, total| {
            shared.0.store(done, Ordering::Relaxed);
            shared.1.store(total, Ordering::Relaxed);
        })
    }

    fn read(&self) -> (i32, i32) {
        (
            self.0.0.load(Ordering::Relaxed),
            self.0.1.load(Ordering::Relaxed),
        )
    }
}

impl Workspace {
    /// 書き出しキュー。実行は呼び出し側がブランドの内側で
    /// [`RenderQueue::drain`] を回す（別スレッドなら、そのスレッドの
    /// 内側でブランドを開いてホストを作る）。
    #[must_use]
    pub fn export_queue(&self) -> RenderQueue {
        self.exports.clone()
    }

    /// 実行中の書き出しの（処理済み, 総数）。
    #[must_use]
    pub fn export_progress(&self) -> Option<(i32, i32)> {
        matches!(
            self.exports.state(),
            QueueState::Running | QueueState::CancelRequested
        )
        .then(|| self.export_progress.read())
    }
}
