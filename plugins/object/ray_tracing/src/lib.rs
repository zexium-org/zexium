use std::sync::OnceLock;
use zexium_object_api::{
    Dimensionality, EntryFn, ObjectMeta, ObjectVTable, ParamSchema, RAY_TRACING_STABLE_ID,
    RenderContext, SlangSource,
};

static PARAM_SCHEMA: &[ParamSchema] = &[];

static PROPERTY_GROUPS: &[zexium_object_api::PropertyGroup] = &[zexium_object_api::PropertyGroup {
    group_id: zexium_object_api::StrRef::from_str(zexium_object_api::DEFAULT_PROPERTY_GROUP_ID),
    schema: zexium_object_api::FfiSlice::from_static(PARAM_SCHEMA),
}];
static META: ObjectMeta = ObjectMeta {
    stable_id: zexium_object_api::StrRef::from_str(RAY_TRACING_STABLE_ID),
    name: zexium_object_api::StrRef::from_str("Ray Tracing"),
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
/// 引数を取らない。返す表は静的領域にあり、ライブラリの生存中有効。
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
