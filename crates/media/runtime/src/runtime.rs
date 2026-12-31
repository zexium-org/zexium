use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};
use tokio::runtime::Runtime;

static WORKER_THREADS_SETTING: AtomicI32 = AtomicI32::new(0);
static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();

fn effective_thread_count() -> usize {
    let configured = WORKER_THREADS_SETTING.load(Ordering::Acquire);
    if configured > 0 {
        usize::try_from(configured).unwrap_or(0)
    } else {
        std::thread::available_parallelism().map_or(4, std::num::NonZero::get)
    }
}

pub fn set_worker_threads(worker_threads: i32) {
    WORKER_THREADS_SETTING.store(worker_threads, Ordering::Release);
}

/// 作れなければ `None`。
#[must_use]
pub fn handle() -> Option<tokio::runtime::Handle> {
    RUNTIME
        .get_or_init(|| {
            let threads = effective_thread_count();
            eprintln!("[media-runtime] デコードスレッドプール起動: worker_threads={threads}");
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(threads)
                .thread_name("zexium-decode")
                .build()
                .inspect_err(|error| eprintln!("[media-runtime] ランタイム構築失敗: {error}"))
                .ok()
        })
        .as_ref()
        .map(|runtime| runtime.handle().clone())
}
