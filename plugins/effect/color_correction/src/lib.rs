use std::sync::OnceLock;
use zexium_effect_api::{
    EffectKind, EffectMeta, EffectParamSchema, EffectVTable, ParamKind, SlangSource, StrRef,
    pack_uniform_std, uniform_size_std,
};

static FRAGMENT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/color_correction.slang"));

static PARAM_SCHEMA: &[EffectParamSchema] = &[
    EffectParamSchema {
        key: StrRef::from_str("brightness"),
        label: StrRef::from_str("明度"),
        kind: ParamKind::Float,
        min: -1.0,
        max: 1.0,
        step: 0.02,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    EffectParamSchema {
        key: StrRef::from_str("contrast"),
        label: StrRef::from_str("コントラスト"),
        kind: ParamKind::Float,
        min: -1.0,
        max: 1.0,
        step: 0.02,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    EffectParamSchema {
        key: StrRef::from_str("saturation"),
        label: StrRef::from_str("彩度"),
        kind: ParamKind::Float,
        min: -1.0,
        max: 1.0,
        step: 0.02,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
    EffectParamSchema {
        key: StrRef::from_str("hue"),
        label: StrRef::from_str("色相"),
        kind: ParamKind::Float,
        min: -180.0,
        max: 180.0,
        step: 3.6,
        default_float: 0.0,
        enum_options: StrRef::from_str(""),
    },
];

static META: EffectMeta = EffectMeta {
    id: StrRef::from_str("color_correction"),
    name: StrRef::from_str("ColorCorrection"),
    category: StrRef::from_str("Color"),
    param_schema: zexium_effect_api::FfiSlice::from_static(PARAM_SCHEMA),
    kind: EffectKind::Image,
    author: StrRef::from_str("Zexium"),
    description: StrRef::empty(),
    uuid: StrRef::from_str("color_correction"),
    is_dummy: 0,
    use_composition_camera: 0,
};
static VTABLE: OnceLock<EffectVTable> = OnceLock::new();

unsafe extern "C" fn meta() -> *const EffectMeta {
    &raw const META
}
unsafe extern "C" fn slang() -> SlangSource {
    SlangSource {
        ptr: FRAGMENT_SPV.as_ptr(),
        len: FRAGMENT_SPV.len(),
    }
}
unsafe extern "C" fn uniform_size() -> u32 {
    uniform_size_std(u32::try_from(PARAM_SCHEMA.len()).unwrap_or(u32::MAX))
}
const unsafe extern "C" fn pack_uniform(params_ptr: *const f32, count: u32, out_ptr: *mut u8) {
    unsafe { pack_uniform_std(params_ptr, count, out_ptr) }
}

const unsafe extern "C" fn setup_accelerator(
    accelerator: *const zexium_effect_api::AcceleratorHandleV2,
) -> u32 {
    if accelerator.is_null() {
        return 1;
    }
    let handle = unsafe { &*accelerator };
    if handle.version != zexium_effect_api::AcceleratorHandleV2::CURRENT_VERSION {
        return 2;
    }
    0
}

/// # Safety
///
/// 呼び出しの前提条件は無い。返すポインタはライブラリを読み込んでいる間だけ有効。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zexium_effect_entry_abi2() -> *const EffectVTable {
    VTABLE.get_or_init(|| EffectVTable {
        meta,
        slang,
        uniform_size,
        pack_uniform,
        requires_texture_param: None,
        calc_roi: None,
        is_need_render_frame: None,
        audio: None,
        placement: None,
        on_property_edited: None,
        on_property_restored: None,
        poll_writeback: None,
        vertex_slang: None,
        compute_slang: None,
        compute_dispatch: None,
        custom_render: None,
        setup_accelerator: Some(setup_accelerator),
    })
}

const _: zexium_effect_api::EntryFn = zexium_effect_entry_abi2;
rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
