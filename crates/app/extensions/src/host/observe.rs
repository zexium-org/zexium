//! 状態の差分をイベントにして配送し、保存領域をプロジェクトに合わせる。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use zexium_sdk::extension::{ExtensionEvent, ProjectStorage};
use zexium_session::{Project, Workspace};

use super::Extensions;

const STORAGE_FILE: &str = "extensions.json";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Span {
    layer: i32,
    start: i32,
    end: i32,
}

/// 前回配送した時点の状態。
#[derive(Default)]
struct Seen {
    project: u64,
    saves: u64,
    revision: u64,
    scene: i32,
    frame: i32,
    playing: bool,
    selection: Vec<usize>,
    objects: BTreeMap<usize, Span>,
}

#[derive(Default)]
pub(super) struct Observed {
    seen: Option<Seen>,
    /// 表示していないプロジェクトの保存領域。
    parked: HashMap<u64, HashMap<String, ProjectStorage>>,
}

fn objects(project: &Project) -> BTreeMap<usize, Span> {
    project
        .world()
        .get_timeline_objects()
        .iter()
        .filter_map(|o| {
            let span = Span {
                layer: o.layer,
                start: o.start_frame,
                end: o.end_frame,
            };
            Some((usize::try_from(o.id).ok()?, span))
        })
        .collect()
}

fn read_storage(dir: &Path) -> HashMap<String, ProjectStorage> {
    let path = dir.join(STORAGE_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_else(|err| {
        eprintln!("[Zexium] {} を読めません: {err}", path.display());
        HashMap::new()
    })
}

fn write_storage(dir: &Path, storage: &HashMap<String, ProjectStorage>) -> Result<(), String> {
    let path = dir.join(STORAGE_FILE);
    let used: HashMap<_, _> = storage.iter().filter(|(_, s)| !s.is_empty()).collect();
    if used.is_empty() && !path.exists() {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&used).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

impl Extensions {
    /// 前回からの変化を配送する。`touched` は直前の操作が変更したオブジェクト。
    pub fn observe(&mut self, workspace: &mut Workspace, touched: Option<usize>) {
        let queued = std::mem::take(&mut self.output.events);
        let mut events = self.changes(workspace, touched);
        events.extend(queued);
        if events.is_empty() {
            return;
        }
        for event in &events {
            self.broadcast(workspace, event);
        }
        // 拡張自身の編集は、次の呼び出しで通知し直さない。
        if let Some(seen) = &mut self.observed.seen {
            let project = workspace.active();
            if project.id() == seen.project && project.revision() != seen.revision {
                seen.revision = project.revision();
                seen.objects = objects(project);
                seen.selection = project.selection();
            }
        }
    }

    fn changes(&mut self, workspace: &Workspace, touched: Option<usize>) -> Vec<ExtensionEvent> {
        let mut events = Vec::new();
        let open = |id: u64| workspace.projects().iter().any(|p| p.id() == id);
        let parked = self.observed.parked.len();
        self.observed.parked.retain(|&id, _| open(id));
        events.extend(std::iter::repeat_n(
            ExtensionEvent::ProjectClosed,
            parked - self.observed.parked.len(),
        ));
        let project = workspace.active();
        let world = project.world();
        let previous = self.observed.seen.take();
        let switched = previous.as_ref().is_none_or(|s| s.project != project.id());
        if switched {
            if let Some(previous) = &previous {
                let storage = std::mem::take(&mut self.storage);
                if open(previous.project) {
                    self.observed.parked.insert(previous.project, storage);
                } else {
                    events.push(ExtensionEvent::ProjectClosed);
                }
            }
            match self.observed.parked.remove(&project.id()) {
                Some(storage) => self.storage = storage,
                None => {
                    if let Some(dir) = project.dir() {
                        self.storage = read_storage(&dir);
                        events.push(ExtensionEvent::ProjectLoaded {
                            project_name: project.name(),
                            dir: dir.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
        }
        let previous = previous.filter(|_| !switched);
        if let Some(dir) = project.dir()
            && previous
                .as_ref()
                .is_some_and(|s| s.saves != project.saves())
        {
            if let Err(err) = write_storage(&dir, &self.storage) {
                self.output.toasts.push(err);
            }
            events.push(ExtensionEvent::ProjectSaved {
                project_name: project.name(),
                dir: dir.to_string_lossy().into_owned(),
            });
        }

        let scene = world.active_scene();
        let frame = world.current_frame();
        let playing = workspace.playing();
        let selection = project.selection();
        let unchanged = previous
            .as_ref()
            .is_some_and(|s| s.revision == project.revision() && s.scene == scene);
        let current = match &previous {
            Some(s) if unchanged => s.objects.clone(),
            _ => objects(project),
        };
        if let Some(previous) = &previous {
            if previous.scene != scene {
                events.push(ExtensionEvent::SceneChanged {
                    scene_id: scene,
                    scene_name: world.get_scene(scene).map_or_else(String::new, |s| s.name),
                });
            } else if !unchanged {
                object_events(&previous.objects, &current, touched, &mut events);
            }
            if previous.playing != playing {
                events.push(ExtensionEvent::PlaybackChanged {
                    is_playing: playing,
                    frame,
                });
            }
            if previous.frame != frame {
                events.push(ExtensionEvent::FrameChanged {
                    frame,
                    total_frames: world.total_frames(),
                    scene_id: scene,
                });
            }
            if previous.selection != selection {
                events.push(ExtensionEvent::SelectionChanged {
                    selected_ids: selection.clone(),
                });
            }
        }
        self.observed.seen = Some(Seen {
            project: project.id(),
            saves: project.saves(),
            revision: project.revision(),
            scene,
            frame,
            playing,
            selection,
            objects: current,
        });
        events
    }
}

fn object_events(
    before: &BTreeMap<usize, Span>,
    after: &BTreeMap<usize, Span>,
    touched: Option<usize>,
    events: &mut Vec<ExtensionEvent>,
) {
    for (&id, span) in after {
        match before.get(&id) {
            None => events.push(ExtensionEvent::ObjectAdded {
                id,
                layer: span.layer,
                start: span.start,
                duration: span.end - span.start,
            }),
            Some(old) if old != span || touched == Some(id) => {
                events.push(ExtensionEvent::ObjectModified { id });
            }
            Some(_) => {}
        }
    }
    events.extend(
        before
            .keys()
            .filter(|id| !after.contains_key(id))
            .map(|&id| ExtensionEvent::ObjectDeleted { id }),
    );
}
