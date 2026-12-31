use std::sync::OnceLock;
use zexium_object_api::{
    Dimensionality, EntryFn, ObjectMeta, ObjectVTable, ParamKind, ParamSchema, RenderContext,
    SlangSource, StrRef, TEXT_STABLE_ID,
};

static PARAM_SCHEMA: &[ParamSchema] = &[
    ParamSchema {
        key: StrRef::from_str("font_size"),
        label: StrRef::from_str("フォントサイズ"),
        kind: ParamKind::Float,
        min: 1.0,
        max: 500.0,
        step: 1.0,
        default_float: 48.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("bold"),
        label: StrRef::from_str("太字"),
        kind: ParamKind::Bool,
        min: 0.0,
        max: 1.0,
        step: 1.0,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("italic"),
        label: StrRef::from_str("斜体"),
        kind: ParamKind::Bool,
        min: 0.0,
        max: 1.0,
        step: 1.0,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("line_height"),
        label: StrRef::from_str("行間"),
        kind: ParamKind::Float,
        min: 0.5,
        max: 3.0,
        step: 0.1,
        default_float: 1.2,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("outline_width"),
        label: StrRef::from_str("縁取り幅"),
        kind: ParamKind::Float,
        min: 0.0,
        max: 50.0,
        step: 1.0,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("timer_format"),
        label: StrRef::from_str("時刻表示"),
        kind: ParamKind::Enum,
        min: 0.0,
        max: 9.0,
        step: 1.0,
        default_float: 0.0,
        enum_options: StrRef::from_str(
            "本文\0s\0ss\0sss\0ssss\0ss.ff\0mm:ss\0mm:ss.ff\0hh:mm:ss\0hh:mm:ss.ff",
        ),
    },
    ParamSchema {
        key: StrRef::from_str("timer_count_down"),
        label: StrRef::from_str("カウントダウン"),
        kind: ParamKind::Bool,
        min: 0.0,
        max: 1.0,
        step: 1.0,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("timer_start"),
        label: StrRef::from_str("初期値(秒)"),
        kind: ParamKind::Float,
        min: -86400.0,
        max: 86400.0,
        step: 0.01,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    ParamSchema {
        key: StrRef::from_str("timer_rate"),
        label: StrRef::from_str("再生速度(%)"),
        kind: ParamKind::Float,
        min: 0.0,
        max: 1000.0,
        step: 0.1,
        default_float: 100.0,
        enum_options: StrRef::from_str(""),
    },
];

static PROPERTY_GROUPS: &[zexium_object_api::PropertyGroup] = &[zexium_object_api::PropertyGroup {
    group_id: zexium_object_api::StrRef::from_str(zexium_object_api::DEFAULT_PROPERTY_GROUP_ID),
    schema: zexium_object_api::FfiSlice::from_static(PARAM_SCHEMA),
}];
static META: ObjectMeta = ObjectMeta {
    stable_id: zexium_object_api::StrRef::from_str(TEXT_STABLE_ID),
    name: zexium_object_api::StrRef::from_str("Text"),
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
