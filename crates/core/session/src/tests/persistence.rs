//! 保存、設定、書き出し。

use super::Fixture;
use crate::Workspace;
use serde_json::Value;
use std::fmt::Write as _;
use std::path::PathBuf;
use zexium_actions::{
    AnyAction, CommandId, EffectValue, EncoderBackendKind, ExportCodecKind, ExportSettings,
    KeyBinding, PropertyAction, SessionAction, SettingsAction, ShortcutScope, SystemSettingValue,
};
use zexium_foundation::schema::encode_schema;

#[test]
fn clipboard_accepts_encoded_documents() {
    let mut f = Fixture::new();
    let id = f.text(0);
    let docs = f.workspace.active().world().copy_objects(&[id]);
    let hex = encode_schema(docs.first().unwrap())
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    f.session(SessionAction::SetClipboard {
        docs_json: vec![hex],
    })
    .unwrap();
    assert_eq!((*f.command(CommandId::Paste).get("objects").unwrap()), 2);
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
    assert_eq!(
        (*f.command(CommandId::SaveProject).get("dirty").unwrap()),
        false
    );
    let dir = f.workspace.active().dir().unwrap();
    assert_eq!(dir, f.dir.path().join("projects").join("Movie"));

    f.command(CommandId::NewProject);
    f.session(SessionAction::CloseProjectTab { index: 0 })
        .unwrap();
    let open = SessionAction::OpenProject {
        dir: dir.to_string_lossy().into_owned(),
    };
    let summary = f.session(open.clone()).unwrap();
    assert_eq!((*summary.get("projects").unwrap()), 2);
    assert_eq!((*summary.get("objects").unwrap()), 1);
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
    assert_eq!((*f.session(open).unwrap().get("projects").unwrap()), 2);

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
fn history_lists_saved_and_opened_projects_newest_first() {
    let mut f = Fixture::new();
    let names = |workspace: &Workspace| -> Vec<String> {
        workspace
            .recent_projects()
            .into_iter()
            .map(|project| project.name)
            .collect()
    };
    assert_eq!(names(&f.workspace), [] as [String; 0]);
    for name in ["First", "Second"] {
        f.command(CommandId::NewProject);
        f.session(SessionAction::SaveProjectAs { name: name.into() })
            .unwrap();
    }
    assert_eq!(names(&f.workspace), ["Second", "First"]);
    let dir = f.dir.path().join("projects").join("First");
    f.session(SessionAction::OpenProject {
        dir: dir.to_string_lossy().into_owned(),
    })
    .unwrap();
    let reopened = Workspace::new(f.dir.path().to_path_buf());
    assert_eq!(names(&reopened), ["First", "Second"]);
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
    assert_eq!(state.get("system_settings").unwrap()["default_snap"], false);
    let overrides = state.get("keymap").unwrap()["overrides"]
        .as_array()
        .unwrap();
    assert_eq!(overrides.len(), 1);
    assert_eq!(
        (*overrides.first().unwrap()["binding"].get("key").unwrap()),
        "b"
    );
    f.settings(SettingsAction::ResetKeybinding {
        command: CommandId::Undo,
    })
    .unwrap();
    assert_eq!(
        f.workspace.describe().get("keymap").unwrap()["overrides"],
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
    f.command(CommandId::SaveProject);
    assert!(f.session(job(-1)).is_err());
    assert_eq!(
        (*f.session(job(90)).unwrap().get("export_queue").unwrap()),
        1
    );
    assert!(f.session(SessionAction::CancelExport).is_err());
}

#[test]
fn autosave_writes_a_recovery_that_reopens() {
    let mut f = Fixture::new();
    f.command(CommandId::SaveProject);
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
    assert_eq!((*summary.get("objects").unwrap()), 1);
}

#[test]
fn export_presets_are_stored_with_the_workspace() {
    let mut f = Fixture::new();
    let defaults = f.workspace.export_presets().count();
    let settings = ExportSettings {
        codec: ExportCodecKind::H265,
        backend: EncoderBackendKind::Auto,
        average_bitrate: 1_000_000,
        max_bitrate: 2_000_000,
    };
    f.settings(SettingsAction::SaveExportPreset {
        name: "Web".into(),
        settings,
    })
    .unwrap();

    let reopened = Workspace::new(f.dir.path().to_path_buf());
    assert_eq!(reopened.export_presets().count(), defaults + 1);
    assert!(
        reopened
            .export_presets()
            .any(|preset| preset == ("Web", settings))
    );

    f.settings(SettingsAction::DeleteExportPreset { name: "Web".into() })
        .unwrap();
    assert_eq!(f.workspace.export_presets().count(), defaults);
}

#[test]
fn effect_preset_restores_saved_values() {
    static EFFECTS: std::sync::Once = std::sync::Once::new();
    EFFECTS.call_once(|| {
        let built = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../target/debug/effects");
        zexium_effects::load_all(std::path::Path::new(built));
    });
    let mut f = Fixture::new();
    let id = f.text(0);
    // レンダラーの試験と同じく、プラグインを未ビルドの環境では省略する。
    let Some(effect) = zexium_effects::registry()
        .iter()
        .find(|effect| effect.audio().is_none() && !effect.param_schema().is_empty())
        .cloned()
    else {
        return;
    };
    let row = effect
        .param_schema()
        .into_iter()
        .find(|row| row.kind == zexium_shared_abi::ParamKind::Float)
        .unwrap();
    f.property(PropertyAction::AddEffect {
        id,
        effect_id: effect.id.clone(),
    })
    .unwrap();
    let set = |f: &mut Fixture, value| {
        f.property(PropertyAction::SetEffectParam {
            id,
            index: 0,
            key: row.key.clone(),
            value: EffectValue::Number(value),
        })
        .unwrap();
    };
    let current = |f: &Fixture| {
        f.workspace
            .active()
            .world()
            .effect_stack_of(id)
            .first()
            .unwrap()
            .params
            .get(&row.key)
            .unwrap()
            .static_value
            .clone()
    };

    set(&mut f, row.max);
    f.settings(SettingsAction::SaveEffectPreset {
        id,
        index: 0,
        name: "max".into(),
    })
    .unwrap();
    set(&mut f, row.min);
    f.property(PropertyAction::ApplyEffectPreset {
        id,
        index: 0,
        name: "max".into(),
    })
    .unwrap();

    assert_eq!(
        current(&f),
        zexium_foundation::types::Value::Number(row.max)
    );
    assert_eq!(
        Workspace::new(f.dir.path().to_path_buf())
            .effect_presets(&effect.id)
            .collect::<Vec<_>>(),
        ["max"]
    );
}
