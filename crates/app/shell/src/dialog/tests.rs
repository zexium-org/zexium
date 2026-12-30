use super::{Dialog, DialogKind};
use crate::control::Setting;
use zexium_actions::{AnyAction, SettingsAction};
use zexium_session::Workspace;

#[test]
fn system_dialog_submits_only_changed_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut workspace = Workspace::new(dir.path().to_path_buf());
    let mut dialog = Dialog::new(DialogKind::System, &workspace);
    assert_eq!(dialog.submit(&workspace), Ok(Vec::new()));
    let old = workspace.settings().theme_dark;
    dialog.set(2, Setting::Toggle(!old));
    let actions = dialog.submit(&workspace).unwrap();
    assert!(matches!(
        actions.as_slice(),
        [AnyAction::Settings(SettingsAction::SetSystemSetting { key, .. })] if key == "theme_dark"
    ));
    for action in actions {
        workspace.apply(action).unwrap();
    }
    assert_ne!(workspace.settings().theme_dark, old);
}

#[test]
fn invalid_input_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Workspace::new(dir.path().to_path_buf());
    let mut dialog = Dialog::new(DialogKind::MoveLayers(4), &workspace);
    dialog.set(1, Setting::Number(1.0));
    assert!(dialog.submit(&workspace).is_err());
}
