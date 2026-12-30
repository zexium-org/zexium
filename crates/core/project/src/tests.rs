use super::*;
use std::collections::HashMap;
use zexium_foundation::components::{AudioParams, ShapeParams, TextContent};
use zexium_foundation::document::{MediaSourceDoc, ObjectDoc, ObjectPayload};
use zexium_foundation::transform::Transform;
use zexium_media_runtime::MediaKind;

fn sample_object(id: usize, scene_id: i32) -> ObjectDoc {
    ObjectDoc {
        id,
        scene_id,
        kind_stable_id: "zexium.object.text".to_string(),
        layer: 0,
        start_frame: 0,
        end_frame: 30,
        transform: Transform::default(),
        audio: AudioParams::default(),
        effects: Vec::new(),
        payload: ObjectPayload {
            text: Some(TextContent::default()),
            ..Default::default()
        },
        keyframes: HashMap::new(),
    }
}

fn sample_shape_object(id: usize, scene_id: i32) -> ObjectDoc {
    ObjectDoc {
        id,
        scene_id,
        kind_stable_id: "zexium.object.shape".to_string(),
        layer: 1,
        start_frame: 30,
        end_frame: 90,
        transform: Transform::default(),
        audio: AudioParams::default(),
        effects: Vec::new(),
        payload: ObjectPayload {
            shape: Some(ShapeParams::default()),
            media: Some(MediaSourceDoc {
                path: PathBuf::from("dummy.png"),
                kind: MediaKind::Image,
                trim_in_frame: 0,
            }),
            ..Default::default()
        },
        keyframes: HashMap::new(),
    }
}

#[test]
fn roundtrip_create_load() {
    let name = format!(
        "zexium_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let meta = create_project(&name, 30, 1920, 1080, 48000, 2).unwrap();
    let loaded = load_document(&meta.dir).unwrap();
    assert_eq!(loaded.project_name, name);
    assert_eq!(loaded.audio_sample_rate, 48000);
    assert_eq!(loaded.audio_channels, 2);
    assert_eq!(loaded.active_scene, 0);
    assert_eq!(loaded.next_object_id, 1);
    assert_eq!(loaded.scenes.len(), 1);
    assert_eq!(loaded.scenes.first().expect("index").width, 1920);
    assert_eq!(loaded.scenes.first().expect("index").height, 1080);
    assert_eq!(loaded.scenes.first().expect("index").fps, 30);
    assert!(loaded.objects.is_empty());
    std::fs::remove_dir_all(&meta.dir).ok();
}

#[test]
fn roundtrip_save_load_with_objects() {
    let dir = tempfile::tempdir().unwrap();
    let doc = DocumentModel {
        project_name: "t2".to_string(),
        audio_sample_rate: 44100,
        audio_channels: 1,
        active_scene: 0,
        next_object_id: 3,
        scenes: vec![SceneMeta::new(0, "Scene 1")],
        objects: vec![sample_object(1, 0), sample_shape_object(2, 0)],
    };
    save_document(dir.path(), &doc).unwrap();
    let loaded = load_document(dir.path()).unwrap();
    assert_eq!(loaded.objects.len(), 2);
    assert_eq!(loaded.objects.first().expect("index").id, 1);
    assert_eq!(
        loaded.objects.first().expect("index").kind_stable_id,
        "zexium.object.text"
    );
    assert!(
        loaded
            .objects
            .first()
            .expect("index")
            .payload
            .text
            .is_some()
    );
    assert_eq!(loaded.objects.get(1).expect("index").id, 2);
    assert_eq!(
        loaded.objects.get(1).expect("index").kind_stable_id,
        "zexium.object.shape"
    );
    assert!(
        loaded
            .objects
            .get(1)
            .expect("index")
            .payload
            .shape
            .is_some()
    );
    assert!(
        loaded
            .objects
            .get(1)
            .expect("index")
            .payload
            .media
            .is_some()
    );
    assert_eq!(
        loaded
            .objects
            .get(1)
            .expect("index")
            .payload
            .media
            .as_ref()
            .unwrap()
            .trim_in_frame,
        0
    );
}

#[test]
fn roundtrip_save_load_as_protobuf() {
    let dir = tempfile::tempdir().unwrap();
    let doc = DocumentModel {
        project_name: "proto".to_string(),
        audio_sample_rate: 48000,
        audio_channels: 2,
        active_scene: 0,
        next_object_id: 2,
        scenes: vec![SceneMeta::new(0, "Scene 1")],
        objects: vec![sample_object(1, 0)],
    };

    save_document(dir.path(), &doc).unwrap();

    let npb = dir.path().join("project.npb");
    assert!(npb.exists());
    assert!(!dir.path().join("project.yaml").exists());

    let loaded = load_document(dir.path()).unwrap();
    assert_eq!(loaded.project_name, doc.project_name);
    assert_eq!(loaded.active_scene, doc.active_scene);
    assert_eq!(loaded.objects.len(), 1);
    assert_eq!(loaded.objects.first().expect("index").id, 1);
}

#[test]
fn sanitize_dir_name_keeps_unicode_alnum() {
    let name = "コリジョン";
    let cleaned = sanitize_dir_name(name);
    assert_eq!(cleaned, name);
}

#[test]
fn sanitize_dir_name_replaces_path_separators() {
    let name = "a/b\\c";
    let cleaned = sanitize_dir_name(name);
    assert_eq!(cleaned, "a_b_c");
}

#[test]
fn sanitize_dir_name_empty_falls_back() {
    let cleaned = sanitize_dir_name("   ");
    assert_eq!(cleaned, "project");
}

#[test]
fn create_project_dir_collision_appends_suffix() {
    let name = format!(
        "zexium_test_collision_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let meta1 = create_project(&name, 30, 1920, 1080, 48000, 2).unwrap();
    let meta2 = create_project(&name, 30, 1920, 1080, 48000, 2).unwrap();
    assert_ne!(meta1.dir, meta2.dir);
    assert!(
        meta2
            .dir
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .ends_with("_2")
    );
    std::fs::remove_dir_all(&meta1.dir).ok();
    std::fs::remove_dir_all(&meta2.dir).ok();
}
