//! 試験用の、描画しないオブジェクトの登録。

use zexium_object_api::{ObjectMeta, ObjectVTable, RenderContext, SlangSource};

// 登録だけに使う表。描画しないため、どの関数も呼ばれない。
const unsafe extern "C" fn meta() -> *const ObjectMeta {
    std::ptr::null()
}
const unsafe extern "C" fn vertex_count() -> u32 {
    0
}
const unsafe extern "C" fn slang() -> SlangSource {
    SlangSource {
        ptr: std::ptr::null(),
        len: 0,
    }
}
const unsafe extern "C" fn render(_: *const RenderContext) {}

static VTABLE: ObjectVTable = ObjectVTable {
    meta,
    vertex_count,
    slang,
    render,
    read_ref_layer: None,
    setup_accelerator: None,
};

/// `stable_ids` の種別を、プラグインを読み込まずに使えるようにする。
pub fn register(stable_ids: &[&str]) {
    for id in stable_ids {
        let _ = crate::loader::register_static(id, id, &VTABLE);
    }
}
