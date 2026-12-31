use std::sync::OnceLock;
use zexium_object_api::{
    Dimensionality, EntryFn, GROUP_CONTROL_STABLE_ID, ObjectMeta, ObjectVTable, ParamSchema,
    RenderContext, SlangSource,
};

static PARAM_SCHEMA: &[ParamSchema] = &[];

static PROPERTY_GROUPS: &[zexium_object_api::PropertyGroup] = &[zexium_object_api::PropertyGroup {
    group_id: zexium_object_api::StrRef::from_str(zexium_object_api::DEFAULT_PROPERTY_GROUP_ID),
    schema: zexium_object_api::FfiSlice::from_static(PARAM_SCHEMA),
}];
static META: ObjectMeta = ObjectMeta {
    stable_id: zexium_object_api::StrRef::from_str(GROUP_CONTROL_STABLE_ID),
    name: zexium_object_api::StrRef::from_str("Group Control"),
    dimensionality: Dimensionality::TwoD,
    property_groups: zexium_object_api::FfiSlice::from_static(PROPERTY_GROUPS),
};
static VTABLE: OnceLock<ObjectVTable> = OnceLock::new();

unsafe extern "C" fn meta() -> *const ObjectMeta {
    &raw const META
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
const unsafe extern "C" fn render(_ctx: *const RenderContext) {}
const unsafe extern "C" fn setup_accelerator(
    accelerator: *const zexium_object_api::AcceleratorHandleV2,
) -> u32 {
    if accelerator.is_null() {
        return 1;
    }
    let handle = unsafe { &*accelerator };
    if handle.version != zexium_object_api::AcceleratorHandleV2::CURRENT_VERSION {
        return 2;
    }
    0
}

/// # Safety
///
/// 呼び出しの前提条件は無い。返すポインタはライブラリを読み込んでいる間だけ有効。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zexium_object_entry_abi2() -> *const ObjectVTable {
    VTABLE.get_or_init(|| ObjectVTable {
        meta,
        vertex_count,
        slang,
        render,
        read_ref_layer: None,
        setup_accelerator: Some(setup_accelerator),
    })
}

const _: EntryFn = zexium_object_entry_abi2;
