use std::path::PathBuf;

use zexium_actions::{AnyAction, CommandId};
use zexium_session::Workspace;

use super::Extensions;

fn workspace() -> (tempfile::TempDir, Workspace) {
    static LOAD: std::sync::Once = std::sync::Once::new();
    LOAD.call_once(|| {
        let built = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../target/debug"
        ));
        zexium_objects::load_all(&built.join("objects"));
    });
    let dir = tempfile::tempdir().expect("temp dir");
    let workspace = Workspace::new(dir.path().to_owned());
    (dir, workspace)
}

#[test]
fn command_is_one_undo_step_and_storage_follows_the_project() {
    let (_dir, mut workspace) = workspace();
    let mut extensions = Extensions::load(&PathBuf::new());
    extensions.observe(&mut workspace, None);

    extensions
        .run(&mut workspace, "quick_palette.add_text")
        .expect("add text");
    let objects = workspace.active().world().get_timeline_objects();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].end_frame - objects[0].start_frame, 90);
    workspace
        .apply(AnyAction::Command(CommandId::Undo))
        .expect("undo");
    assert!(workspace.active().world().get_timeline_objects().is_empty());

    extensions
        .storage
        .entry("test".to_owned())
        .or_default()
        .set_string("key", "value");
    workspace
        .apply(AnyAction::Command(CommandId::SaveProject))
        .expect("save");
    extensions.observe(&mut workspace, None);
    let saved = workspace
        .active()
        .dir()
        .expect("dir")
        .join("extensions.json");
    assert!(
        std::fs::read_to_string(saved)
            .expect("saved")
            .contains("value")
    );
}

#[test]
fn dropped_subtitles_become_text_objects() {
    let (dir, mut workspace) = workspace();
    let path = dir.path().join("a.srt");
    std::fs::write(&path, "00:00:00,000 --> 00:00:01,000\nこんにちは\n").expect("write");
    let mut extensions = Extensions::load(&PathBuf::new());

    assert!(extensions.drop_file(&mut workspace, &path, 1, 0));
    assert_eq!(workspace.active().world().get_timeline_objects().len(), 1);
    assert_eq!(extensions.take_toasts().len(), 1);
}
