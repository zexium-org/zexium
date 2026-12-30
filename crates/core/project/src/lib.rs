#![recursion_limit = "256"]
#![warn(clippy::pedantic)]
#![warn(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]
pub mod export;
pub mod schema;

// config/documentは基盤モジュールへ移動。既存パス互換のため再exportする。
pub use zexium_foundation::{config, document};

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

pub fn format_date(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}/{m:02}/{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn delete_project(dir: &Path) -> std::io::Result<()> {
    std::fs::remove_dir_all(dir)
}

pub fn copy_project(dir: &Path) -> std::io::Result<ProjectMeta> {
    let source_name = load_project(dir).map(|m| m.name).unwrap_or_default();
    let base_dir = projects_dir();
    let mut copy_name = format!("{source_name}_copy");
    let mut target = base_dir.join(sanitize_dir_name(&copy_name));
    let mut suffix = 2;
    while target.exists() {
        copy_name = format!("{source_name}_copy{suffix}");
        target = base_dir.join(sanitize_dir_name(&copy_name));
        suffix += 1;
    }
    copy_dir_recursive(dir, &target)?;
    if let Some(mut doc) = load_document(&target) {
        doc.project_name = copy_name;
        save_document(&target, &doc)?;
    }
    load_project(&target).ok_or_else(|| std::io::Error::other("プロジェクトの複製に失敗しました"))
}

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
    if let Ok(model) = zexium_schema::DocumentModel::decode(bytes.as_slice()) {
        return Some(model);
    }
    let val: serde_yaml::Value = serde_yaml::from_slice(&bytes).ok()?;
    let project_name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("project")
        .to_string();
    let audio_sample_rate = val
        .get("audio_sample_rate")
        .and_then(|v| v.as_u64())
        .unwrap_or(48000) as u32;
    let audio_channels = val
        .get("audio_channels")
        .and_then(|v| v.as_u64())
        .unwrap_or(2) as u32;
    let active_scene = val
        .get("active_scene")
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32;
    let next_object_id = val
        .get("next_object_id")
        .and_then(|v| v.as_u64())
        .unwrap_or(1);
    let mut scenes = Vec::new();
    if let Some(scenes_val) = val.get("scenes").and_then(|v| v.as_sequence()) {
        for s in scenes_val {
            scenes.push(zexium_schema::SceneMeta {
                id: s.get("id").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                name: s
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Scene")
                    .to_string(),
                width: s.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32,
                height: s.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32,
                fps: s.get("fps").and_then(|v| v.as_u64()).unwrap_or(30) as u32,
                grid_mode: s.get("grid_mode").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                grid_bpm: s.get("grid_bpm").and_then(|v| v.as_f64()).unwrap_or(120.0) as f32,
                grid_offset: s.get("grid_offset").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                grid_interval: s
                    .get("grid_interval")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(30) as i32,
                grid_subdivision: s
                    .get("grid_subdivision")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1) as i32,
                enable_snap: s
                    .get("enable_snap")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                magnetic_snap_range: s
                    .get("magnetic_snap_range")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(5) as i32,
            });
        }
    }
    Some(zexium_schema::DocumentModel {
        schema_version: 1,
        project_name,
        audio_sample_rate,
        audio_channels,
        active_scene,
        next_object_id,
        scenes,
        objects: Vec::new(),
    })
}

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

pub fn load_document(dir: &Path) -> Option<DocumentModel> {
    let file = read_file(dir)?;
    zexium_foundation::schema::SchemaContract::from_schema(&file).ok()
}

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
pub fn create_project_dir(base_dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let base_name = sanitize_dir_name(name);
    let mut dir = base_dir.join(&base_name);
    let mut suffix = 2;
    while dir.exists() {
        dir = base_dir.join(format!("{base_name}_{suffix}"));
        suffix += 1;
    }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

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

pub fn runtime_marker_path() -> PathBuf {
    settings_runtime_dir().join("running.lock")
}

fn settings_runtime_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("settings")))
        .unwrap_or_else(|| PathBuf::from("settings"))
}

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

pub fn save_from_world(world: &EcsWorld) -> std::io::Result<()> {
    let project = world.get_project();
    let Some(dir) = project.dir else {
        return Ok(());
    };
    save_document(&dir, &world.to_document())
}
