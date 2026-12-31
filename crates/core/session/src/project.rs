use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zexium_ecs::EcsWorld;
use zexium_ecs::resources::{ProjectResource, SystemSettingsResource};
use zexium_foundation::config::UNDO_HISTORY_LIMIT;
use zexium_foundation::document::DocumentModel;

/// 1プロジェクト分の編集状態。
pub struct Project {
    id: u64,
    pub(crate) world: EcsWorld,
    undo: Vec<DocumentModel>,
    redo: Vec<DocumentModel>,
    dirty: bool,
    revision: u64,
    saves: u64,
    /// 編集のまとまりの途中なら、その履歴を積み終えたか。
    group: Option<bool>,
    last_autosave: Instant,
    pub(crate) selected_layer: i32,
    pub(crate) selection_range: Option<(i32, i32)>,
}

impl Project {
    fn with_world(mut world: EcsWorld, settings: &SystemSettingsResource) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        world.set_system_settings(settings.clone());
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            world,
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: false,
            revision: 0,
            saves: 0,
            group: None,
            last_autosave: Instant::now(),
            selected_layer: 0,
            selection_range: None,
        }
    }

    /// 未保存の新規プロジェクト。`format`があれば映像・音声形式を引き継ぐ。
    pub(crate) fn untitled(
        format: Option<&ProjectResource>,
        settings: &SystemSettingsResource,
    ) -> Self {
        let mut world = EcsWorld::new();
        world.set_project_name("Untitled".to_owned());
        if let Some(format) = format {
            set_scene_format(&mut world, format.width, format.height, format.fps);
            world.set_audio_format(format.audio_sample_rate, format.audio_channels);
        }
        Self::with_world(world, settings)
    }

    pub(crate) fn open(dir: &Path, settings: &SystemSettingsResource) -> Result<Self, String> {
        Ok(Self::with_world(load_world(dir)?, settings))
    }

    /// プロセス内で一意の識別子。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub const fn world(&self) -> &EcsWorld {
        &self.world
    }

    #[must_use]
    pub const fn dirty(&self) -> bool {
        self.dirty
    }

    /// 文書を変更するたびに増える。
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// 保存するたびに増える。
    #[must_use]
    pub const fn saves(&self) -> u64 {
        self.saves
    }

    /// 編集を 1 件の履歴にまとめている途中か。
    #[must_use]
    pub const fn grouping(&self) -> bool {
        self.group.is_some()
    }

    #[must_use]
    pub const fn selected_layer(&self) -> i32 {
        self.selected_layer
    }

    #[must_use]
    pub fn name(&self) -> String {
        self.world.get_project().name
    }

    #[must_use]
    pub const fn selection_range(&self) -> Option<(i32, i32)> {
        self.selection_range
    }

    #[must_use]
    pub const fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// 保存先。未保存ならNone。
    #[must_use]
    pub fn dir(&self) -> Option<PathBuf> {
        self.world.get_project().dir
    }

    /// 選択中オブジェクトid（昇順）。
    #[must_use]
    pub fn selection(&self) -> Vec<usize> {
        let mut ids: Vec<usize> = self.world.selected_ids().iter().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub(crate) fn require_selection(&self) -> Result<Vec<usize>, String> {
        let ids = self.selection();
        if ids.is_empty() {
            return Err("オブジェクトが選択されていません".to_owned());
        }
        Ok(ids)
    }

    /// 履歴対象の編集。`f`は検証を終えてから変更すること（Err時は履歴へ積まない）。
    pub(crate) fn edit<T>(
        &mut self,
        f: impl FnOnce(&mut EcsWorld) -> Result<T, String>,
    ) -> Result<T, String> {
        let before = (self.group != Some(true)).then(|| self.world.to_document());
        let value = f(&mut self.world)?;
        // 参照先や再生速度の変更で素材より長くなった分は、同じ履歴で戻す。
        self.world.clamp_to_sources();
        if let Some(before) = before {
            self.undo.push(before);
            if self.undo.len() > UNDO_HISTORY_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.group = self.group.map(|_| true);
        }
        self.after_document_change();
        Ok(value)
    }

    pub(crate) const fn begin_group(&mut self) {
        self.group = Some(false);
    }

    pub(crate) const fn end_group(&mut self) {
        self.group = None;
    }

    pub(crate) fn seek(&mut self, frame: i32) {
        self.world
            .set_current_frame(frame.clamp(0, self.world.total_frames()));
    }

    pub(crate) fn undo(&mut self) -> Result<(), String> {
        let previous = self.undo.pop().ok_or("元に戻す操作がありません")?;
        self.redo.push(self.world.to_document());
        self.world.load_document(&previous);
        self.after_document_change();
        Ok(())
    }

    pub(crate) fn redo(&mut self) -> Result<(), String> {
        let next = self.redo.pop().ok_or("やり直す操作がありません")?;
        self.undo.push(self.world.to_document());
        self.world.load_document(&next);
        self.after_document_change();
        Ok(())
    }

    fn after_document_change(&mut self) {
        self.dirty = true;
        self.revision += 1;
        let alive = self
            .world
            .selected_ids()
            .iter()
            .copied()
            .filter(|&id| self.world.object_exists(id))
            .collect();
        self.world.set_selected_ids(alive);
    }

    /// 保存する。未保存なら`projects_dir`直下へ保存先を作成する。
    pub(crate) fn save(&mut self, projects_dir: &Path) -> Result<(), String> {
        if self.dir().is_none() {
            let name = self.name();
            return self.save_as(projects_dir, name);
        }
        zexium_project::save_from_world(&self.world).map_err(|e| format!("保存失敗: {e}"))?;
        self.dirty = false;
        self.saves += 1;
        self.last_autosave = Instant::now();
        Ok(())
    }

    pub(crate) fn save_as(&mut self, projects_dir: &Path, name: String) -> Result<(), String> {
        let dir = zexium_project::create_project_dir(projects_dir, &name)
            .map_err(|e| format!("保存先の作成失敗: {e}"))?;
        self.world.set_project_meta(name, dir);
        self.save(projects_dir)
    }

    pub(crate) fn autosave_if_due(&mut self) {
        let settings = self.world.get_system_settings();
        let interval = Duration::from_secs(u64::from(
            settings.autosave_interval_sec.max(1).unsigned_abs(),
        ));
        if !(self.dirty && settings.autosave_enabled && self.last_autosave.elapsed() >= interval) {
            return;
        }
        self.last_autosave = Instant::now();
        if let Err(e) = zexium_project::save_autosave_from_world(&self.world) {
            eprintln!("[Zexium] オートセーブ失敗: {e}");
        }
    }

    pub(crate) fn describe(&self) -> Value {
        json!({
            "dir": self.dir(),
            "dirty": self.dirty,
            "document": zexium_schema::DocumentModel::from(&self.world.to_document()),
            "playhead": self.world.current_frame(),
            "total_frames": self.world.total_frames(),
            "zoom": self.world.zoom(),
            "selected_layer": self.selected_layer,
            "selection": self.selection(),
            "selection_range": self.selection_range,
            "hidden_layers": self.layers_where(|(visible, _)| !visible),
            "locked_layers": self.layers_where(|(_, locked)| locked),
        })
    }

    fn layers_where(&self, matches: impl Fn((bool, bool)) -> bool) -> Vec<usize> {
        self.world
            .layer_states()
            .into_iter()
            .enumerate()
            .filter(|&(_, state)| matches(state))
            .map(|(layer, _)| layer)
            .collect()
    }
}

/// アクティブシーンの映像形式を変更する。文書へ保存される形式はシーンが持つ。
pub fn set_scene_format(world: &mut EcsWorld, width: u32, height: u32, fps: u32) {
    let id = world.active_scene();
    if let Some(mut scene) = world.get_scene(id) {
        scene.width = width.max(1);
        scene.height = height.max(1);
        scene.fps = fps.max(1);
        world.update_scene_settings(id, &scene);
    }
}

/// 保存済みプロジェクトの場面を読み込む。
///
/// # Errors
/// 文書を読めない場合。
pub fn load_world(dir: &Path) -> Result<EcsWorld, String> {
    let document = zexium_project::load_document(dir)
        .ok_or_else(|| format!("プロジェクト読込失敗: {}", dir.display()))?;
    let mut world = EcsWorld::new();
    world.set_project_meta(document.project_name.clone(), dir.to_path_buf());
    world.load_document(&document);
    Ok(world)
}
