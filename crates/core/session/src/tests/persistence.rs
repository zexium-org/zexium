//! 保存、設定、書き出し。

use super::Fixture;
use crate::Workspace;
use serde_json::Value;
use std::path::PathBuf;
use zexium_actions::{
    Action, AnyAction, CommandId, EncoderBackendKind, ExportCodecKind, KeyBinding, SessionAction,
    SettingsAction, ShortcutScope, SystemSettingValue,
};
use zexium_foundation::schema::encode_schema;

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
