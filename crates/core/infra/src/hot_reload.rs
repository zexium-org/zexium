use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

pub enum ReloadEvent {
    Object(PathBuf),
    Effect(PathBuf),
}

const DEBOUNCE: Duration = Duration::from_millis(250);

#[must_use]
pub fn spawn_watcher(objects_dir: PathBuf, effects_dir: PathBuf) -> mpsc::Receiver<ReloadEvent> {
    let (out_tx, out_rx) = mpsc::channel::<ReloadEvent>();

    std::thread::spawn(move || {
        let (raw_tx, raw_rx) = mpsc::channel::<notify::Result<Event>>();
        let mut watcher = match RecommendedWatcher::new(
            move |res| {
                let _ = raw_tx.send(res);
            },
            notify::Config::default(),
        ) {
            Ok(w) => w,
            Err(err) => {
                eprintln!("[Zexium] ホットリロード監視初期化失敗: {err}");
                return;
            }
        };

        for dir in [&objects_dir, &effects_dir] {
            if let Err(err) = watcher.watch(dir, RecursiveMode::NonRecursive) {
                eprintln!(
                    "[Zexium] ホットリロード監視対象追加失敗 {}: {err}",
                    dir.display()
                );
            }
        }

        let mut last_fired: std::collections::HashMap<PathBuf, Instant> =
            std::collections::HashMap::new();

        for res in raw_rx {
            let Ok(event) = res else { continue };
            if !matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                continue;
            }
            for path in event.paths {
                if !is_target_dylib(&path) {
                    continue;
                }
                let now = Instant::now();
                if let Some(prev) = last_fired.get(&path)
                    && now.duration_since(*prev) < DEBOUNCE
                {
                    continue;
                }
                last_fired.insert(path.clone(), now);

                let reload_event = if path.starts_with(&objects_dir) {
                    ReloadEvent::Object(path)
                } else {
                    ReloadEvent::Effect(path)
                };
                if out_tx.send(reload_event).is_err() {
                    return;
                }
            }
        }
    });

    out_rx
}

fn is_target_dylib(path: &Path) -> bool {
    matches!(
        path.extension().and_then(OsStr::to_str),
        Some("so" | "dylib" | "dll")
    )
}
