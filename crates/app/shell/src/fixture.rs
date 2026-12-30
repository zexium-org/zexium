//! 試験用のプロジェクト。

use std::sync::OnceLock;

use tempfile::TempDir;
use zexium_actions::{AnyAction, TimelineAction};
use zexium_object_api::{ObjectMeta, ObjectVTable, RenderContext, SlangSource, TEXT_STABLE_ID};
use zexium_session::{Workspace, object_kind};

// 登録だけに使う表。描画しないため、どの関数も呼ばれない。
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

/// フレーム 0・レイヤー 0 にテキストを 1 件持つ編集と、その id。
pub(crate) fn with_text(dir: &TempDir) -> (Workspace, usize) {
    static REGISTERED: OnceLock<()> = OnceLock::new();
    REGISTERED.get_or_init(|| {
        // 組み込みのイージングだけを登録する。
        zexium_easings::loader::load_all(std::path::Path::new(""));
        let _ = zexium_objects::loader::register_static(TEXT_STABLE_ID, TEXT_STABLE_ID, &VTABLE);
    });
    let mut workspace = Workspace::new(dir.path().to_path_buf());
    let kind = object_kind(TEXT_STABLE_ID).unwrap();
    workspace
        .apply(AnyAction::Timeline(TimelineAction::AddObject {
            frame: 0,
            layer: 0,
            kind,
        }))
        .unwrap();
    let id = workspace.active().selection()[0];
    (workspace, id)
}
