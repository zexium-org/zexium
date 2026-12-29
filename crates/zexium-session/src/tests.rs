use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;
use zexium_actions::{
    Action, AnyAction, CameraParams, CommandId, EncoderBackendKind, ExportCodecKind, KeyBinding,
    PreviewAction, PropertyAction, SessionAction, SettingsAction, ShortcutScope,
    SystemSettingValue, TimelineAction, TrackDragKind, TrackRef,
};
use zexium_foundation::schema::encode_schema;
use zexium_object_api::{
    AUDIO_STABLE_ID, CAMERA_STABLE_ID, ObjectMeta, ObjectVTable, RenderContext, SlangSource,
    TEXT_STABLE_ID,
};

use crate::{Workspace, object_kind, timeline::clips};

unsafe extern "C" fn meta() -> *const ObjectMeta {
    std::ptr::null()
}
unsafe extern "C" fn vertex_count() -> u32 {
    0
}
unsafe extern "C" fn slang() -> SlangSource {
    SlangSource {
        ptr: std::ptr::null(),
        len: 0,
    }
}
unsafe extern "C" fn render(_: *const RenderContext) {}

static VTABLE: ObjectVTable = ObjectVTable {
    meta,
    vertex_count,
    slang,
    render,
    read_ref_layer: None,
    setup_accelerator: None,
};

struct Fixture {
    workspace: Workspace,
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        static REGISTERED: OnceLock<()> = OnceLock::new();
        REGISTERED.get_or_init(|| {
            for id in [AUDIO_STABLE_ID, CAMERA_STABLE_ID, TEXT_STABLE_ID] {
                zexium_objects::loader::register_static(id, id, &VTABLE);
            }
        });
        let dir = tempfile::tempdir().unwrap();
        Self {
            workspace: Workspace::new(dir.path().to_path_buf()),
            dir,
        }
    }

    fn command(&mut self, action: Action) -> Value {
        self.workspace.apply(AnyAction::Command(action)).unwrap()
    }

    fn timeline(&mut self, action: TimelineAction) -> Value {
        self.workspace.apply(AnyAction::Timeline(action)).unwrap()
    }

    fn property(&mut self, action: PropertyAction) -> Result<Value, String> {
        self.workspace.apply(AnyAction::Property(action))
    }

    fn session(&mut self, action: SessionAction) -> Result<Value, String> {
        self.workspace.apply(AnyAction::Session(action))
    }

    fn settings(&mut self, action: SettingsAction) -> Result<Value, String> {
        self.workspace.apply(AnyAction::Settings(action))
    }

    fn add(&mut self, stable_id: &str, frame: i32, layer: i32) -> usize {
        let kind = object_kind(stable_id).unwrap();
        self.timeline(TimelineAction::AddObject { frame, layer, kind });
        self.workspace.active().selection()[0]
    }

    /// 90フレーム長のテキストを追加する。
    fn text(&mut self, frame: i32) -> usize {
        self.add(TEXT_STABLE_ID, frame, 0)
    }

    fn spans(&self) -> Vec<(i32, i32)> {
        clips(self.workspace.active().world())
            .iter()
            .map(|clip| (clip.start, clip.end))
            .collect()
    }
}

fn track(id: usize, key: &str) -> TrackRef {
    TrackRef::Object {
        id,
        key: key.to_owned(),
    }
}

#[test]
fn edits_reach_the_world_and_are_undoable() {
    let mut f = Fixture::new();
    let id = f.text(0);
    f.property(PropertyAction::SetText {
        id,
        text: "Hello".into(),
        font_size: 48.0,
    })
    .unwrap();
    let text = |f: &Fixture| f.workspace.active().world().get_text(id).map(|t| t.text);
    assert_eq!(text(&f).as_deref(), Some("Hello"));
    f.command(Action::Undo);
    assert_ne!(text(&f).as_deref(), Some("Hello"));
    f.command(Action::Redo);
    assert_eq!(text(&f).as_deref(), Some("Hello"));
    f.command(Action::Undo);
    f.command(Action::Undo);
    assert_eq!(text(&f), None);
    assert!(f.workspace.active().selection().is_empty());
    assert!(f.workspace.apply(AnyAction::Command(Action::Undo)).is_err());
}

#[test]
fn static_transform_updates_the_rendered_constant_track() {
    let mut f = Fixture::new();
    let id = f.text(0);
    f.property(PropertyAction::SetTransformParam {
        id,
        key: "x".into(),
        value: 120.0,
    })
    .unwrap();
    f.workspace
        .apply(AnyAction::Preview(PreviewAction::RotateObject {
            id,
            rot_z: 45.0,
        }))
        .unwrap();
    let world = f.workspace.active().world();
    assert_eq!(world.get_transform(id).unwrap().x, 120.0);
    assert_eq!(world.get_keyframes(id, "x")[0].value, 120.0);
    assert_eq!(world.get_keyframes(id, "rot_z")[0].value, 45.0);
}

#[test]
fn animated_parameter_rejects_static_edit() {
    let mut f = Fixture::new();
    let id = f.text(0);
    f.property(PropertyAction::SetKeyframe {
        target: track(id, "x"),
        frame: 60,
        value: 10.0,
        engine_id: "zexium-easing-standard".into(),
        engine_payload: Vec::new(),
    })
    .unwrap();
    let edit = PropertyAction::SetTransformParam {
        id,
        key: "x".into(),
        value: 1.0,
    };
    assert!(f.property(edit).is_err());
    let unknown = PropertyAction::SetTransformParam {
        id,
        key: "nope".into(),
        value: 1.0,
    };
    assert!(f.property(unknown).is_err());
}

#[test]
fn keyframe_points_insert_drag_equalize_and_remove() {
    let mut f = Fixture::new();
    let id = f.text(0);
    let frames = |f: &Fixture| -> Vec<i32> {
        f.workspace
            .active()
            .world()
            .get_keyframes(id, "x")
            .iter()
            .map(|key| key.frame)
            .collect()
    };
    f.property(PropertyAction::SetKeyframe {
        target: track(id, "x"),
        frame: 90,
        value: 10.0,
        engine_id: "zexium-easing-standard".into(),
        engine_payload: Vec::new(),
    })
    .unwrap();
    for frame in [20, 40] {
        f.property(PropertyAction::InsertKeyframePoint {
            target: track(id, "x"),
            frame,
        })
        .unwrap();
    }
    assert_eq!(frames(&f), [0, 20, 40, 90]);
    f.property(PropertyAction::DragKeyframeTrack {
        target: track(id, "x"),
        from: 20,
        to: 25,
        kind: TrackDragKind::Suffix,
    })
    .unwrap();
    assert_eq!(frames(&f), [0, 25, 45, 90]);
    f.property(PropertyAction::EqualizeKeyframeTrack {
        target: track(id, "x"),
    })
    .unwrap();
    assert_eq!(frames(&f), [0, 30, 60, 90]);
    f.timeline(TimelineAction::MoveKeyframe {
        id: i32::try_from(id).unwrap(),
        old_frame: 30,
        new_frame: 35,
    });
    assert_eq!(frames(&f), [0, 35, 60, 90]);
    f.property(PropertyAction::RemoveKeyframe {
        target: track(id, "x"),
        frame: 35,
    })
    .unwrap();
    assert_eq!(frames(&f), [0, 60, 90]);
    let missing = PropertyAction::RemoveKeyframe {
        target: track(id, "x"),
        frame: 7,
    };
    assert!(f.property(missing).is_err());
}

#[test]
fn delete_range_splits_and_packs_exactly() {
    let mut f = Fixture::new();
    f.text(0);
    f.text(103);
    f.timeline(TimelineAction::DeleteRange {
        start: 30,
        end: 47,
        pack: true,
    });
    assert_eq!(f.spans(), [(0, 30), (30, 73), (86, 176)]);
}

#[test]
fn cut_and_pack_closes_every_gap() {
    let mut f = Fixture::new();
    let ids: Vec<usize> = [0, 90, 180, 270, 360].map(|frame| f.text(frame)).into();
    let summary = f.timeline(TimelineAction::CutAndPack {
        ids: vec![ids[1], ids[3]],
    });
    assert_eq!(summary["clipboard"], 2);
    assert_eq!(f.spans(), [(0, 90), (90, 180), (180, 270)]);
}

#[test]
fn pack_left_chains_selected_objects() {
    let mut f = Fixture::new();
    let ids = vec![f.text(100), f.text(300)];
    f.timeline(TimelineAction::PackLeft { ids });
    assert_eq!(f.spans(), [(0, 90), (90, 180)]);
}

#[test]
fn extract_keeps_only_the_range() {
    let mut f = Fixture::new();
    let ids = vec![f.text(0), f.text(300)];
    f.timeline(TimelineAction::ExtractSelection {
        ids,
        range: (20, 50),
    });
    assert_eq!(f.spans(), [(20, 50)]);
}

#[test]
fn ripple_move_keeps_follower_gaps_and_other_scenes() {
    let mut f = Fixture::new();
    let first = f.text(0);
    f.text(103);
    f.command(Action::NewScene);
    f.text(200);
    f.command(Action::PrevScene);
    f.timeline(TimelineAction::MoveObject {
        id: first,
        start_frame: 60,
        layer: 0,
        ripple: true,
    });
    assert_eq!(f.spans(), [(60, 150), (163, 253)]);
    f.command(Action::NextScene);
    assert_eq!(f.spans(), [(200, 290)]);
}

#[test]
fn split_copy_paste_and_duplicate() {
    let mut f = Fixture::new();
    f.text(0);
    for _ in 0..40 {
        f.command(Action::StepFrameFwd);
    }
    f.command(Action::SplitAtPlayhead);
    assert_eq!(f.spans(), [(0, 40), (40, 90)]);
    f.command(Action::Copy);
    let summary = f.command(Action::Paste);
    assert_eq!(
        (&summary["objects"], &summary["clipboard"]),
        (&3.into(), &1.into())
    );
    f.command(Action::Duplicate);
    f.command(Action::DeleteSelected);
    assert_eq!(f.spans(), [(40, 90), (40, 80), (40, 80)]);
    assert!(f.workspace.apply(AnyAction::Command(Action::Cut)).is_err());
}

#[test]
fn clipboard_accepts_encoded_documents() {
    let mut f = Fixture::new();
    let id = f.text(0);
    let docs = f.workspace.active().world().copy_objects(&[id]);
    let hex = encode_schema(&docs[0])
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    f.session(SessionAction::SetClipboard {
        docs_json: vec![hex],
    })
    .unwrap();
    assert_eq!(f.command(Action::Paste)["objects"], 2);
    for invalid in ["0", "zz", "あ"] {
        let action = SessionAction::SetClipboard {
            docs_json: vec![invalid.into()],
        };
        assert!(f.session(action).is_err());
    }
}

#[test]
fn camera_edit_replaces_parameters() {
    let mut f = Fixture::new();
    let id = f.add(CAMERA_STABLE_ID, 0, 0);
    let camera = CameraParams {
        pos: [1.0, 2.0, 3.0],
        target: [4.0, 5.0, 6.0],
        near: 1.0,
        far: 100.0,
        tilt_deg: 7.0,
        fov_deg: 40.0,
        focus_distance: 8.0,
        depth_blur_strength: 0.5,
    };
    f.workspace
        .apply(AnyAction::Preview(PreviewAction::SetCamera { id, camera }))
        .unwrap();
    let stored = f.workspace.active().world().get_camera_params(id).unwrap();
    assert_eq!([stored.pos_x, stored.pos_y, stored.pos_z], camera.pos);
    assert_eq!(stored.fov_deg, 40.0);
}

#[test]
fn invalid_targets_are_errors_and_leave_no_history() {
    let mut f = Fixture::new();
    let audio = object_kind(AUDIO_STABLE_ID).unwrap();
    for action in [
        TimelineAction::AddObject {
            frame: 0,
            layer: 0,
            kind: audio,
        },
        TimelineAction::AddObject {
            frame: 0,
            layer: 0,
            kind: 99,
        },
        TimelineAction::AddMedia {
            frame: 0,
            layer: 0,
            path: "/nonexistent.mp4".into(),
        },
        TimelineAction::SelectObject {
            id: 5,
            additive: false,
        },
        TimelineAction::PackLeft { ids: vec![5] },
        TimelineAction::DeleteRange {
            start: 10,
            end: 10,
            pack: false,
        },
        TimelineAction::ToggleLayerVisible { layer: -1 },
        TimelineAction::CloseScene { id: 0 },
    ] {
        assert!(f.workspace.apply(AnyAction::Timeline(action)).is_err());
    }
    assert!(!f.workspace.active().dirty());
    assert!(f.workspace.apply(AnyAction::Command(Action::Undo)).is_err());
}

#[test]
fn project_settings_survive_save_and_reopen() {
    let mut f = Fixture::new();
    f.settings(SettingsAction::SetProjectSettings {
        name: "Movie".into(),
        fps: 60,
        width: 1280,
        height: 720,
        audio_sample_rate: 44_100,
        audio_channels: 1,
    })
    .unwrap();
    f.text(0);
    assert_eq!(f.command(Action::SaveProject)["dirty"], false);
    let dir = f.workspace.active().dir().unwrap();
    assert_eq!(dir, f.dir.path().join("projects").join("Movie"));

    f.command(Action::NewProject);
    f.session(SessionAction::CloseProjectTab { index: 0 })
        .unwrap();
    let open = SessionAction::OpenProject {
        dir: dir.to_string_lossy().into_owned(),
    };
    let summary = f.session(open.clone()).unwrap();
    assert_eq!(summary["projects"], 2);
    assert_eq!(summary["objects"], 1);
    let project = f.workspace.active().world().get_project();
    assert_eq!(project.name, "Movie");
    assert_eq!(
        (project.width, project.height, project.fps),
        (1280, 720, 60)
    );
    assert_eq!(
        (project.audio_sample_rate, project.audio_channels),
        (44_100, 1)
    );
    assert_eq!(f.session(open).unwrap()["projects"], 2);

    f.session(SessionAction::SaveProjectAs {
        name: "Movie".into(),
    })
    .unwrap();
    assert_eq!(
        f.workspace.active().dir().unwrap(),
        f.dir.path().join("projects").join("Movie_2")
    );
}

#[test]
fn settings_and_keymap_persist_across_workspaces() {
    let mut f = Fixture::new();
    f.settings(SettingsAction::SetSystemSetting {
        key: "default_snap".into(),
        value: SystemSettingValue::Bool(false),
    })
    .unwrap();
    let mistyped = SettingsAction::SetSystemSetting {
        key: "default_snap".into(),
        value: SystemSettingValue::Int(1),
    };
    assert!(f.settings(mistyped).is_err());
    for key in ["a", "b"] {
        f.settings(SettingsAction::SetKeybinding {
            command: CommandId::Undo,
            scope: ShortcutScope::Global,
            binding: KeyBinding {
                ctrl: true,
                shift: false,
                alt: false,
                key: key.into(),
            },
        })
        .unwrap();
    }
    f.workspace = Workspace::new(f.dir.path().to_path_buf());
    let state = f.workspace.describe();
    assert_eq!(state["system_settings"]["default_snap"], false);
    let overrides = state["keymap"]["overrides"].as_array().unwrap();
    assert_eq!(overrides.len(), 1);
    assert_eq!(overrides[0]["binding"]["key"], "b");
    f.settings(SettingsAction::ResetKeybinding {
        command: CommandId::Undo,
    })
    .unwrap();
    assert_eq!(
        f.workspace.describe()["keymap"]["overrides"],
        Value::Array(vec![])
    );
}

#[test]
fn export_requires_a_saved_project() {
    let mut f = Fixture::new();
    let job = |end_frame| SessionAction::EnqueueExport {
        output_path: PathBuf::from("out.mp4").to_string_lossy().into_owned(),
        codec: ExportCodecKind::H264,
        backend: EncoderBackendKind::Auto,
        average_bitrate: 8_000_000,
        max_bitrate: 12_000_000,
        start_frame: 0,
        end_frame,
    };
    assert!(f.session(job(90)).is_err());
    f.command(Action::SaveProject);
    assert!(f.session(job(-1)).is_err());
    assert_eq!(f.session(job(90)).unwrap()["export_queue"], 1);
    assert!(f.session(SessionAction::CancelExport).is_err());
}

#[test]
fn autosave_writes_a_recovery_that_reopens() {
    let mut f = Fixture::new();
    f.command(Action::SaveProject);
    let dir = f.workspace.active().dir().unwrap();
    for (key, value) in [
        ("autosave_enabled", SystemSettingValue::Bool(true)),
        ("autosave_interval_sec", SystemSettingValue::Int(1)),
    ] {
        f.settings(SettingsAction::SetSystemSetting {
            key: key.into(),
            value,
        })
        .unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(1_050));
    f.text(0);
    assert!(f.workspace.active().dirty());
    let mut reopened = Workspace::new(f.dir.path().to_path_buf());
    let summary = reopened
        .apply(AnyAction::Session(SessionAction::OpenProject {
            dir: dir.to_string_lossy().into_owned(),
        }))
        .unwrap();
    assert_eq!(summary["objects"], 1);
}

#[test]
fn layer_contents_shift_together_or_not_at_all() {
    let mut f = Fixture::new();
    f.add(TEXT_STABLE_ID, 0, 1);
    f.add(TEXT_STABLE_ID, 0, 2);
    let layers = |f: &Fixture| {
        let mut layers: Vec<i32> = f
            .workspace
            .active()
            .world()
            .get_timeline_objects()
            .iter()
            .map(|object| object.layer)
            .collect();
        layers.sort_unstable();
        layers
    };
    f.timeline(TimelineAction::ShiftLayers {
        first: 1,
        last: i32::MAX,
        delta: 3,
    });
    assert_eq!(layers(&f), [4, 5]);
    let outside = TimelineAction::ShiftLayers {
        first: 0,
        last: i32::MAX,
        delta: -5,
    };
    assert!(f.workspace.apply(AnyAction::Timeline(outside)).is_err());
    assert_eq!(layers(&f), [4, 5]);
}

#[test]
fn objects_are_placed_and_selected_together() {
    let mut f = Fixture::new();
    let (a, b) = (f.text(0), f.text(100));
    f.timeline(TimelineAction::SelectObjects { ids: vec![a, b] });
    f.timeline(TimelineAction::PlaceObjects {
        placements: vec![(a, 13, 0), (b, 113, 1)],
    });
    assert_eq!(f.spans(), [(13, 103), (113, 203)]);
    assert_eq!(f.workspace.active().selection(), [a, b]);
    f.command(Action::Undo);
    assert_eq!(f.spans(), [(0, 90), (100, 190)]);
}

#[test]
fn playback_follows_elapsed_time_and_speed_and_stops_at_the_end() {
    let mut f = Fixture::new();
    let frame = |f: &Fixture| f.workspace.active().world().current_frame();
    let start = Instant::now();
    let after = |millis| start + Duration::from_millis(millis);
    let world = f.workspace.active().world();
    let fps = world.get_scene(world.active_scene()).unwrap().fps;
    let second = i32::try_from(fps).unwrap();
    f.command(Action::TogglePlay);
    f.workspace.tick(start);
    f.workspace.tick(after(1_000));
    assert_eq!(frame(&f), second);
    f.timeline(TimelineAction::Seek { frame: 10 });
    f.workspace.tick(after(1_000));
    f.workspace.tick(after(2_000));
    assert_eq!(frame(&f), 10 + second, "シーク後は新しい位置から進む");
    f.session(SessionAction::SetPlaybackSpeed { percent: 200 })
        .unwrap();
    f.workspace.tick(after(2_000));
    f.workspace.tick(after(3_000));
    assert_eq!(frame(&f), 10 + 3 * second);
    f.workspace.tick(after(1_000_000));
    assert!(!f.workspace.playing());
    assert_eq!(frame(&f), f.workspace.active().world().total_frames());
}

#[test]
fn grouped_edits_undo_together() {
    let mut f = Fixture::new();
    let id = f.text(0);
    let rotate = |f: &mut Fixture, rot_z| {
        f.workspace
            .apply(AnyAction::Preview(PreviewAction::RotateObject {
                id,
                rot_z,
            }))
            .unwrap();
    };
    let rotation = |f: &Fixture| {
        f.workspace
            .active()
            .world()
            .get_transform(id)
            .unwrap()
            .rot_z
    };
    f.session(SessionAction::BeginEditGroup).unwrap();
    rotate(&mut f, 10.0);
    rotate(&mut f, 20.0);
    f.session(SessionAction::EndEditGroup).unwrap();
    rotate(&mut f, 30.0);
    f.command(Action::Undo);
    assert_eq!(rotation(&f), 20.0);
    f.command(Action::Undo);
    assert_eq!(rotation(&f), 0.0);
}
