use std::sync::{Arc, Mutex};
use std::time::Instant;
use zexium_audio::AudioMixer;
use zexium_ecs::EcsWorld;
use zexium_foundation::config;
use zexium_foundation::document::DocumentModel;
use zexium_foundation::document::ObjectDoc;
use zexium_project::{self, ProjectMeta};
use zexium_renderer::RenderEngine;

pub use super::session_dispatch::{clipboard_action, reduce_session_action};

pub struct History {
    undo_stack: Vec<DocumentModel>,
    redo_stack: Vec<DocumentModel>,
    limit: usize,
}

impl History {
    fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            limit: config::UNDO_HISTORY_LIMIT,
        }
    }

    fn push(&mut self, snapshot: DocumentModel) {
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > self.limit {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self, current: DocumentModel) -> Option<DocumentModel> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        Some(prev)
    }

    fn redo(&mut self, current: DocumentModel) -> Option<DocumentModel> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        Some(next)
    }
}

pub struct ProjectSession {
    pub meta: ProjectMeta,
    pub world: Arc<Mutex<EcsWorld>>,
    pub engine: Arc<Mutex<Option<RenderEngine>>>,
    pub audio_mixer: Arc<Mutex<AudioMixer>>,
    pub history: History,
    pub dirty: bool,
    pub last_autosave: Instant,
}

impl ProjectSession {
    pub fn new(meta: ProjectMeta) -> Self {
        let mut world = EcsWorld::new();
        world.set_project_meta(meta.name.clone(), meta.dir.clone());
        world.set_fps(meta.fps);
        world.set_resolution(meta.width, meta.height);
        world.set_audio_format(meta.audio_sample_rate, meta.audio_channels);

        if let Some(doc) = project::load_document(&meta.dir) {
            world.load_document(&doc);
        }

        let audio_mixer = AudioMixer::new(meta.audio_sample_rate).unwrap_or_else(|err| {
            report_error(&t!(
                "[Zexium] audio_mixer初期化失敗: %{arg0}",
                arg0 = err.to_string()
            ));
            AudioMixer::silent()
        });

        zexium_extensions::global_extension_manager()
            .lock()
            .unwrap()
            .load_project_storage(&meta.dir);
        zexium_extensions::global_extension_manager()
            .lock()
            .unwrap()
            .dispatch_event(
                &zexium_sdk::extension::ExtensionEvent::ProjectLoaded {
                    project_name: meta.name.clone(),
                    dir: meta.dir.to_string_lossy().to_string(),
                },
                None,
            );

        Self {
            meta,
            world: Arc::new(Mutex::new(world)),
            engine: Arc::new(Mutex::new(None)),
            audio_mixer: Arc::new(Mutex::new(audio_mixer)),
            history: History::new(),
            dirty: false,
            last_autosave: Instant::now(),
        }
    }
}

fn report_error(msg: &str) {
    eprintln!("{msg}");
    zexium_infra::crash_report::capture_message(msg);
}

fn report_io_error(context: &str, err: &std::io::Error) {
    eprintln!("{context}: {err}");
    zexium_infra::crash_report::capture_error(err);
}

pub struct AppState {
    pub sessions: Vec<ProjectSession>,
    pub active: usize,
    pub clipboard: Vec<ObjectDoc>,
    pub render_queue: zexium_project::export::RenderQueue,
}

pub type SharedAppState = Arc<Mutex<AppState>>;

impl AppState {
    pub fn new(first: ProjectSession) -> SharedAppState {
        let state = Arc::new(Mutex::new(Self {
            sessions: vec![first],
            active: 0,
            clipboard: Vec::new(),
            render_queue: zexium_project::export::RenderQueue::new(),
        }));
        start_autosave_worker(&state);
        state
    }
}

fn start_autosave_worker(state: &SharedAppState) {
    let state = Arc::clone(state);
    let _ = std::thread::Builder::new()
        .name("zexium-autosave".to_owned())
        .spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                autosave_if_due(&state);
            }
        });
}

pub fn active_world(state: &SharedAppState) -> Arc<Mutex<EcsWorld>> {
    let s = state.lock().unwrap();
    s.sessions[s.active].world.clone()
}

pub fn active_engine(state: &SharedAppState) -> Arc<Mutex<Option<RenderEngine>>> {
    let s = state.lock().unwrap();
    s.sessions[s.active].engine.clone()
}

pub fn active_audio_mixer(state: &SharedAppState) -> Arc<Mutex<AudioMixer>> {
    let s = state.lock().unwrap();
    s.sessions[s.active].audio_mixer.clone()
}

pub fn activate_session_by_dir(
    state: &SharedAppState,
    dir: &std::path::Path,
) -> Result<(), String> {
    let mut s = state.lock().unwrap();
    let Some(index) = s
        .sessions
        .iter()
        .position(|session| session.meta.dir == dir)
    else {
        return Err(format!(
            "プロジェクトセッションが見つかりません: {}",
            dir.display()
        ));
    };
    s.active = index;
    Ok(())
}

pub fn open_project_session(state: &SharedAppState, dir: &std::path::Path) -> Result<(), String> {
    if activate_session_by_dir(state, dir).is_ok() {
        return Ok(());
    }
    let meta = project::load_project(dir)
        .ok_or_else(|| format!("プロジェクト読込失敗: {}", dir.display()))?;
    let mut s = state.lock().unwrap();
    s.sessions.push(ProjectSession::new(meta));
    s.active = s.sessions.len() - 1;
    Ok(())
}

pub fn new_project_session(state: &SharedAppState) -> std::io::Result<()> {
    let (fps, width, height, audio_sample_rate, audio_channels) = {
        let s = state.lock().unwrap();
        let m = &s.sessions[s.active].meta;
        (
            m.fps,
            m.width,
            m.height,
            m.audio_sample_rate,
            m.audio_channels,
        )
    };
    let meta = project::create_project(
        "Untitled",
        fps,
        width,
        height,
        audio_sample_rate,
        audio_channels,
    )?;
    let mut s = state.lock().unwrap();
    s.sessions.push(ProjectSession::new(meta));
    s.active = s.sessions.len() - 1;
    Ok(())
}

pub fn settings_world(state: &SharedAppState) -> Arc<Mutex<EcsWorld>> {
    let s = state.lock().unwrap();
    s.sessions[0].world.clone()
}

pub fn snapshot_before_edit(state: &SharedAppState) {
    let world_holder = active_world(state);
    let snapshot = world_holder.lock().unwrap().to_document();
    let mut s = state.lock().unwrap();
    let active = s.active;
    s.sessions[active].history.push(snapshot);
    s.sessions[active].dirty = true;
}

pub fn autosave_active(state: &SharedAppState) -> bool {
    let world_holder = active_world(state);
    let result = {
        let world = world_holder.lock().unwrap();
        zexium_project::save_autosave_from_world(&world)
    };
    let mut s = state.lock().unwrap();
    let active = s.active;
    if result.is_ok() {
        s.sessions[active].last_autosave = Instant::now();
    }
    if let Err(err) = &result {
        report_io_error("[Zexium] オートセーブ失敗", err);
    }
    result.is_ok()
}

pub fn autosave_if_due(state: &SharedAppState) {
    let (enabled, due) = {
        let world = active_world(state);
        let settings = world.lock().unwrap().get_system_settings();
        let s = state.lock().unwrap();
        let session = &s.sessions[s.active];
        (
            settings.autosave_enabled,
            session.last_autosave.elapsed()
                >= std::time::Duration::from_secs(settings.autosave_interval_sec.max(1) as u64),
        )
    };
    if enabled && due {
        let _ = autosave_active(state);
    }
}

pub fn save_all(state: &SharedAppState) {
    let mut s = state.lock().unwrap();
    for session in &mut s.sessions {
        let world = session.world.lock().unwrap();
        if let Err(err) = zexium_project::save_from_world(&world) {
            report_io_error("[Zexium] プロジェクト保存失敗", &err);
        } else {
            session.dirty = false;
        }
    }
}

pub fn save_active(state: &SharedAppState) -> bool {
    let world_holder = active_world(state);
    let result = {
        let world = world_holder.lock().unwrap();
        zexium_project::save_from_world(&world)
    };
    if let Err(err) = &result {
        report_io_error("[Zexium] プロジェクト保存失敗", err);
    }
    if result.is_ok() {
        let (dir, name) = {
            let mut s = state.lock().unwrap();
            let active = s.active;
            s.sessions[active].dirty = false;
            s.sessions[active].last_autosave = Instant::now();
            (
                s.sessions[active].meta.dir.clone(),
                s.sessions[active].meta.name.clone(),
            )
        };
        zexium_extensions::global_extension_manager()
            .lock()
            .unwrap()
            .save_project_storage(&dir);
        zexium_extensions::global_extension_manager()
            .lock()
            .unwrap()
            .dispatch_event(
                &zexium_sdk::extension::ExtensionEvent::ProjectSaved {
                    project_name: name,
                    dir: dir.to_string_lossy().to_string(),
                },
                Some(&mut crate::app::edit_session::AppEditSession::new(state)
                    as &mut dyn zexium_sdk::extension::EditSession),
            );
    }
    result.is_ok()
}

pub fn undo_active(state: &SharedAppState) -> bool {
    let world_holder = active_world(state);
    let current = world_holder.lock().unwrap().to_document();
    let restored = {
        let mut s = state.lock().unwrap();
        let active = s.active;
        s.sessions[active].history.undo(current)
    };
    let Some(doc) = restored else {
        return false;
    };
    let mut world = world_holder.lock().unwrap();
    world.load_document(&doc);
    let _ = project::save_from_world(&world);
    true
}

pub fn redo_active(state: &SharedAppState) -> bool {
    let world_holder = active_world(state);
    let current = world_holder.lock().unwrap().to_document();
    let restored = {
        let mut s = state.lock().unwrap();
        let active = s.active;
        s.sessions[active].history.redo(current)
    };
    let Some(doc) = restored else {
        return false;
    };
    let mut world = world_holder.lock().unwrap();
    world.load_document(&doc);
    let _ = project::save_from_world(&world);
    true
}

pub fn active_project_window_title(state: &SharedAppState) -> String {
    let s = state.lock().unwrap();
    format!("Zexium - {}", s.sessions[s.active].meta.name)
}

pub fn save_session(state: &SharedAppState, index: usize) -> bool {
    let world_holder = {
        let s = state.lock().unwrap();
        s.sessions[index].world.clone()
    };
    let result = {
        let world = world_holder.lock().unwrap();
        zexium_project::save_from_world(&world)
    };
    if let Err(err) = &result {
        report_io_error("[Zexium] プロジェクト保存失敗", err);
    }
    if result.is_ok() {
        let mut s = state.lock().unwrap();
        s.sessions[index].dirty = false;
        s.sessions[index].last_autosave = Instant::now();
    }
    result.is_ok()
}

pub fn close_session(state: &SharedAppState, index: usize) -> Result<(), String> {
    let mut s = state.lock().unwrap();
    if s.sessions.len() <= 1 {
        return Err("最後のプロジェクトタブは閉じられません".to_string());
    }
    if index >= s.sessions.len() {
        return Err(format!("存在しないセッションです: {index}"));
    }
    s.sessions.remove(index);
    if s.active >= s.sessions.len() {
        s.active = s.sessions.len() - 1;
    } else if s.active > index {
        s.active -= 1;
    }
    Ok(())
}

pub fn set_clipboard(state: &SharedAppState, docs: Vec<zexium_foundation::document::ObjectDoc>) {
    let mut s = state.lock().unwrap();
    s.clipboard = docs;
}

pub fn clipboard(state: &SharedAppState) -> Vec<zexium_foundation::document::ObjectDoc> {
    state.lock().unwrap().clipboard.clone()
}

/// `project::export::ExportHost` のapp側実装。
/// 書き出し（project層）がapp層を参照しないための境界。
pub struct AppExportHost(pub SharedAppState);

impl zexium_project::export::ExportHost for AppExportHost {
    fn activate_session(&self, dir: &std::path::Path) -> Result<(), String> {
        activate_session_by_dir(&self.0, dir)
    }

    fn project_format(&self) -> (u32, u32, u32) {
        let world_holder = active_world(&self.0);
        let world = world_holder.lock().unwrap();
        let project = world.get_project();
        (project.width, project.height, project.fps.max(1))
    }

    fn render_frame_rgba8(&self, frame: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let world_holder = active_world(&self.0);
        let engine_holder = active_engine(&self.0);
        let mut world = world_holder.lock().unwrap();
        world.set_current_frame(frame);
        let (active, captured) = zexium_ecs::systems::get_active_objects_system(&world);
        let project = world.get_project();
        let mut engine_lock = engine_holder.lock().unwrap();
        let Some(engine) = engine_lock.as_mut() else {
            return Err(
                "レンダーエンジン未初期化です。プレビューを一度表示してから書き出してください"
                    .to_owned(),
            );
        };
        if engine.render_width != width || engine.render_height != height {
            engine.resize_render_target(width, height);
        }
        engine.render(&world, &active, &captured, &project);
        Ok(engine.read_frame_rgba8())
    }
}
