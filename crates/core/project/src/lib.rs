#![recursion_limit = "256"]
#![warn(clippy::pedantic)]
#![warn(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]
pub mod export;
pub mod schema;

use prost::Message;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zexium_ecs::EcsWorld;
use zexium_ecs::resources::SceneMeta;
use zexium_foundation::document::DocumentModel;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub struct ProjectMeta {
    pub name: String,
    pub dir: PathBuf,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
    pub modified: SystemTime,
}

#[must_use]
pub fn projects_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("projects")))
        .unwrap_or_else(|| PathBuf::from("projects"))
}

fn meta_path(dir: &Path) -> PathBuf {
    dir.join("project.npb")
}

fn recovery_path(dir: &Path) -> PathBuf {
    dir.join(".recovery").join("autosave.npb")
}

fn recovery_is_newer(dir: &Path) -> bool {
    let Ok(recovery) = std::fs::metadata(recovery_path(dir)).and_then(|m| m.modified()) else {
        return false;
    };
    let Ok(project) = std::fs::metadata(meta_path(dir)).and_then(|m| m.modified()) else {
        return true;
    };
    recovery > project
}

fn sanitize_dir_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "project".to_string()
    } else {
        cleaned
    }
}

fn read_file(dir: &Path) -> Option<zexium_schema::DocumentModel> {
    let path = if recovery_is_newer(dir) {
        recovery_path(dir)
    } else {
        meta_path(dir)
    };
    let bytes = std::fs::read(path).ok()?;
    zexium_schema::DocumentModel::decode(bytes.as_slice()).ok()
}

#[must_use]
pub fn load_project(dir: &Path) -> Option<ProjectMeta> {
    let file = read_file(dir)?;
    let active_scene = file.scenes.iter().find(|s| s.id == file.active_scene);
    let modified = std::fs::metadata(meta_path(dir))
        .and_then(|m| m.modified())
        .unwrap_or(UNIX_EPOCH);
    Some(ProjectMeta {
        name: file.project_name,
        dir: dir.to_path_buf(),
        fps: active_scene.map_or(30, |s| s.fps),
        width: active_scene.map_or(1920, |s| s.width),
        height: active_scene.map_or(1080, |s| s.height),
        audio_sample_rate: file.audio_sample_rate,
        audio_channels: file.audio_channels,
        modified,
    })
}

#[must_use]
pub fn load_document(dir: &Path) -> Option<DocumentModel> {
    let file = read_file(dir)?;
    zexium_foundation::schema::SchemaContract::from_schema(&file).ok()
}

#[must_use]
pub fn list_projects() -> Vec<ProjectMeta> {
    let base = projects_dir();
    let Ok(entries) = std::fs::read_dir(&base) else {
        return Vec::new();
    };

    let mut list: Vec<ProjectMeta> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|dir| load_project(&dir))
        .collect();

    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// `base_dir`直下に、既存と衝突しないプロジェクトディレクトリを作成する。
///
/// # Errors
///
/// ディレクトリを作成できない場合。
pub fn create_project_dir(base_dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let base_name = sanitize_dir_name(name);
    let mut dir = base_dir.join(&base_name);
    let mut suffix = 2_u32;
    while dir.exists() {
        dir = base_dir.join(format!("{base_name}_{suffix}"));
        suffix = suffix.saturating_add(1);
    }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// # Errors
///
/// ファイルまたはディレクトリを書き込めない場合。
pub fn create_project(
    name: &str,
    fps: u32,
    width: u32,
    height: u32,
    audio_sample_rate: u32,
    audio_channels: u32,
) -> std::io::Result<ProjectMeta> {
    let dir = create_project_dir(&projects_dir(), name)?;
    let meta = ProjectMeta {
        name: name.trim().to_string(),
        dir,
        fps,
        width,
        height,
        audio_sample_rate,
        audio_channels,
        modified: SystemTime::now(),
    };
    let doc = DocumentModel {
        project_name: meta.name.clone(),
        audio_sample_rate,
        audio_channels,
        active_scene: 0,
        next_object_id: 1,
        scenes: vec![{
            let mut s = SceneMeta::new(0, "Scene 1");
            s.width = width;
            s.height = height;
            s.fps = fps;
            s
        }],
        objects: Vec::new(),
    };
    save_document(&meta.dir, &doc)?;
    Ok(meta)
}

/// # Errors
///
/// ファイルまたはディレクトリを書き込めない場合。
pub fn save_document(dir: &Path, doc: &DocumentModel) -> std::io::Result<()> {
    let bytes = zexium_foundation::schema::encode_schema(doc);
    write_atomic_bytes(&meta_path(dir), &bytes)?;
    clear_recovery(dir);
    Ok(())
}

fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, content)?;
    std::fs::rename(temp, path)
}

fn write_atomic_bytes(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, content)?;
    std::fs::rename(temp, path)
}

/// # Errors
///
/// ファイルまたはディレクトリを書き込めない場合。
pub fn save_autosave_from_world(world: &EcsWorld) -> std::io::Result<()> {
    let project = world.get_project();
    let Some(dir) = project.dir else {
        return Ok(());
    };
    let recovery = recovery_path(&dir);
    if let Some(parent) = recovery.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let doc = world.to_document();
    let bytes = zexium_foundation::schema::encode_schema(&doc);
    write_atomic_bytes(&recovery, &bytes)
}

pub fn clear_recovery(dir: &Path) {
    let _ = std::fs::remove_file(recovery_path(dir));
    let _ = std::fs::remove_dir(dir.join(".recovery"));
}

#[must_use]
pub fn runtime_marker_path() -> PathBuf {
    settings_runtime_dir().join("running.lock")
}

fn settings_runtime_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("settings")))
        .unwrap_or_else(|| PathBuf::from("settings"))
}

/// # Errors
///
/// ファイルまたはディレクトリを書き込めない場合。
pub fn begin_runtime_session() -> std::io::Result<bool> {
    let path = runtime_marker_path();
    let crashed = path.exists();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = format!(
        "{}\n{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    );
    write_atomic(&path, &content)?;
    Ok(crashed)
}

pub fn finish_runtime_session() {
    let _ = std::fs::remove_file(runtime_marker_path());
}

/// # Errors
///
/// ファイルまたはディレクトリを書き込めない場合。
pub fn save_from_world(world: &EcsWorld) -> std::io::Result<()> {
    let project = world.get_project();
    let Some(dir) = project.dir else {
        return Ok(());
    };
    save_document(&dir, &world.to_document())
}
