pub use zexium_shared_abi::{
    AcceleratorBackend, AcceleratorHandleV2, Dimensionality, FfiSlice, ParamKind, ParamSchema,
    SlangSource, StrRef,
};

#[repr(C)]
pub struct PropertyGroup {
    pub group_id: StrRef,
    pub schema: FfiSlice<ParamSchema>,
}
unsafe impl Send for PropertyGroup {}
unsafe impl Sync for PropertyGroup {}

pub const DEFAULT_PROPERTY_GROUP_ID: &str = "default";

#[repr(C)]
pub struct ObjectMeta {
    pub stable_id: StrRef,
    pub name: StrRef,
    pub dimensionality: Dimensionality,
    pub property_groups: FfiSlice<PropertyGroup>,
}
unsafe impl Send for ObjectMeta {}
unsafe impl Sync for ObjectMeta {}

/// Render hook context (ABI v2). The host calls this immediately after
/// standard drawing. Raw backend pointers are gone: drawing itself is
/// declared through the plugin Slang source, and this context only
/// carries per-draw values. `version` is 2.
#[repr(C)]
pub struct RenderContext {
    pub version: u32,
    pub vertex_count: u32,
    pub mvp_matrix: [f32; 16],
    pub opacity: f32,
    pub depth_enabled: bool,
    pub ref_layer_texture_count: u32,
}

impl RenderContext {
    pub const CURRENT_VERSION: u32 = 2;
}

#[repr(C)]
pub struct ObjectVTable {
    pub meta: unsafe extern "C" fn() -> *const ObjectMeta,
    pub vertex_count: unsafe extern "C" fn() -> u32,
    pub slang: unsafe extern "C" fn() -> SlangSource,
    pub render: unsafe extern "C" fn(ctx: *const RenderContext),

    /// 参照レイヤーが利用可能か（1=可）。テクスチャ自体はホストが
    /// Slangの `map_tex` 相当として束縛する。
    pub read_ref_layer: Option<unsafe extern "C" fn(ctx: *const RenderContext, index: u32) -> u32>,

    pub setup_accelerator:
        Option<unsafe extern "C" fn(accelerator: *const AcceleratorHandleV2) -> u32>,
}

pub const UNIT_SIZE_PX: f32 = 200.0;

pub const ENTRY_SYMBOL: &[u8] = b"zexium_object_entry_abi2\0";
/// ABI v2 以前のエントリシンボル。見つけた場合は旧ABIとして拒否する。
pub const LEGACY_ENTRY_SYMBOLS: &[&[u8]] = &[
    b"zexium_object_entry_v2\0",
    b"zexium_object_entry_v1\0",
    b"zexium_object_entry\0",
];
pub type EntryFn = unsafe extern "C" fn() -> *const ObjectVTable;

pub const TEXT_STABLE_ID: &str = "zexium.object.text";

pub const SHAPE_STABLE_ID: &str = "zexium.object.shape";

pub const VIDEO_STABLE_ID: &str = "zexium.object.video";

pub const IMAGE_STABLE_ID: &str = "zexium.object.image";

pub const AUDIO_STABLE_ID: &str = "zexium.object.audio";

pub const SCENE_STABLE_ID: &str = "zexium.object.scene";

pub const GROUP_CONTROL_STABLE_ID: &str = "zexium.object.group_control";

pub const CAMERA_STABLE_ID: &str = "zexium.object.camera";

pub const LIGHT_STABLE_ID: &str = "zexium.object.light";

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn dummy_setup_accelerator(acc: *const AcceleratorHandleV2) -> u32 {
        if acc.is_null() {
            return 1;
        }
        let h = unsafe { &*acc };
        if h.version != AcceleratorHandleV2::CURRENT_VERSION {
            return 2;
        }
        0
    }

    unsafe extern "C" fn dummy_meta() -> *const ObjectMeta {
        std::ptr::null()
    }
    unsafe extern "C" fn dummy_vertex_count() -> u32 {
        0
    }
    unsafe extern "C" fn dummy_slang() -> SlangSource {
        SlangSource {
            ptr: std::ptr::null(),
            len: 0,
        }
    }
    unsafe extern "C" fn dummy_render(_: *const RenderContext) {}

    #[test]
    fn test_object_vtable_setup_accelerator_invocation() {
        let vtable = ObjectVTable {
            meta: dummy_meta,
            vertex_count: dummy_vertex_count,
            slang: dummy_slang,
            render: dummy_render,
            read_ref_layer: None,
            setup_accelerator: Some(dummy_setup_accelerator),
        };

        let handle = AcceleratorHandleV2::new(AcceleratorBackend::Metal, 1);
        let f = vtable.setup_accelerator.unwrap();
        assert_eq!(unsafe { f(&handle as *const _) }, 0);
        assert_eq!(unsafe { f(std::ptr::null()) }, 1);
    }
}
