//! 試験用のプロジェクト。

use std::sync::OnceLock;

use tempfile::TempDir;
use zexium_actions::{AnyAction, TimelineAction};
use zexium_object_api::TEXT_STABLE_ID;
use zexium_session::{Workspace, object_kind};

/// フレーム 0・レイヤー 0 にテキストを 1 件持つ編集と、その id。
pub fn with_text(dir: &TempDir) -> (Workspace, usize) {
    static REGISTERED: OnceLock<()> = OnceLock::new();
    REGISTERED.get_or_init(|| {
        // 組み込みのイージングだけを登録する。
        zexium_easings::loader::load_all(std::path::Path::new(""));
        zexium_objects::stub::register(&[TEXT_STABLE_ID]);
    });
    let mut workspace = Workspace::new(dir.path().to_path_buf());
    let kind = object_kind(TEXT_STABLE_ID).unwrap();
    workspace
        .apply(AnyAction::Timeline(TimelineAction::AddObject {
            frame: 0,
            layer: 0,
            kind,
            duration: None,
        }))
        .unwrap();
    let id = workspace.active().selection().first().copied().unwrap();
    (workspace, id)
}
