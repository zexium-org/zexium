pub mod audio;
mod host;
pub mod passes;
pub mod placement;

pub use zexium_shared_abi::{
    AcceleratorBackend, AcceleratorHandleV2, CacheHandle, CacheImageRef, ComputeDispatch,
    EffectKind, FfiSlice, ParamKind, PropertyWriteback, ResourceKind, ResourceRef, Roi,
    SlangSource, StrRef,
};
pub type EffectParamSchema = zexium_shared_abi::ParamSchema;

#[repr(C)]
pub struct EffectMeta {
    pub id: StrRef,
    pub name: StrRef,
    pub category: StrRef,
    pub param_schema: FfiSlice<EffectParamSchema>,
    pub kind: EffectKind,
    pub author: StrRef,
    pub description: StrRef,
    pub uuid: StrRef,
    pub is_dummy: u8,
    pub use_composition_camera: u8,
}
unsafe impl Send for EffectMeta {}
unsafe impl Sync for EffectMeta {}

/// フィルタ処理中に呼び出せるGPUリソースアクセス関数群。
/// `AviUtl2の` `exec_pixelshader_data` / `exec_computeshader_data` / `get_image_resource_*` /
/// `set_image_resource_data` に相当する。CPU転送はRGBA8、GPU target/storageはRGBA16F。すべて戻り値は成功時0、失敗時非0。
#[repr(C)]
pub struct EffectRenderContext {
    /// クリップ内の時刻4値と外接矩形4値（prelude の `EffectFrame`）。
    pub frame: [f32; 8],

    /// フレーム間キャッシュ。`cache_identifier` は呼び出し元エフェクトの識別に使う任意の静的ポインタ。
    pub cache: *const CacheHandle,
    pub cache_identifier: *const (),

    /// ピクセルシェーダーを実行する（ABI v2）。
    /// `data` はSlangフラグメント（prelude込み、または `fs_main(VertexOutput)` のみ）。
    /// resources[0] が `input_tex`、resources[1] が `map_tex`、constant が `u` uniform。
    pub exec_pixelshader: unsafe extern "C" fn(
        data: *const u8,
        data_len: usize,
        target: ResourceRef,
        resources: *const ResourceRef,
        resource_count: u32,
        constant: *const u8,
        constant_len: usize,
    ) -> u32,

    /// コンパイル済みコンピュートシェーダーを実行する。
    pub exec_computeshader: unsafe extern "C" fn(
        data: *const u8,
        data_len: usize,
        targets: *const ResourceRef,
        target_count: u32,
        resources: *const ResourceRef,
        resource_count: u32,
        constant: *const u8,
        constant_len: usize,
        dispatch: ComputeDispatch,
    ) -> u32,

    pub get_resource_size:
        unsafe extern "C" fn(resource: ResourceRef, width: *mut u32, height: *mut u32) -> u32,

    pub get_resource_data: unsafe extern "C" fn(
        resource: ResourceRef,
        buffer: *mut u8,
        width: u32,
        height: u32,
        pitch: u32,
    ) -> u32,

    pub set_resource_data: unsafe extern "C" fn(
        resource: ResourceRef,
        buffer: *const u8,
        width: u32,
        height: u32,
        pitch: u32,
    ) -> u32,

    /// `Named`/`TempBuffer`/`Cache` 種別のリソースを明示的に解放する。
    pub release_resource: unsafe extern "C" fn(resource: ResourceRef) -> u32,
}
unsafe impl Send for EffectRenderContext {}
unsafe impl Sync for EffectRenderContext {}

#[repr(C)]
pub struct EffectVTable {
    pub meta: unsafe extern "C" fn() -> *const EffectMeta,
    pub slang: unsafe extern "C" fn() -> SlangSource,
    pub uniform_size: unsafe extern "C" fn() -> u32,
    pub pack_uniform: unsafe extern "C" fn(params_ptr: *const f32, count: u32, out_ptr: *mut u8),
    pub requires_texture_param: Option<unsafe extern "C" fn() -> u32>,

    /// 頂点シェーダーソース。`None` の場合ホスト標準の全画面矩形頂点シェーダーを使う。
    pub vertex_slang: Option<unsafe extern "C" fn() -> SlangSource>,

    /// コンピュートシェーダーソース（Slang）。指定時は `compute_dispatch` も併せて指定する。
    /// 規約: `[ngpu_compute] cs_main(DirectSpatial<float4> target,
    /// Interpolated<float4> input_tex, Filter input_sampler,
    /// BufRO<Uniforms> uniforms, uint index, ThreadId id)`。
    pub compute_slang: Option<unsafe extern "C" fn() -> SlangSource>,

    /// `compute_slang` 実行時のスレッドグループ数を算出する。
    pub compute_dispatch: Option<
        unsafe extern "C" fn(
            params_ptr: *const f32,
            count: u32,
            width: u32,
            height: u32,
        ) -> ComputeDispatch,
    >,

    /// 固定パイプライン(`slang`/`uniform_size`/`pack_uniform`)を介さず、
    /// `EffectRenderContext` を通じてリソースアクセスとSlang実行を行う。
    /// `Some` の場合、ホストは `slang` の代わりにこちらを呼び出す。
    pub custom_render: Option<
        unsafe extern "C" fn(
            ctx: *const EffectRenderContext,
            params_ptr: *const f32,
            count: u32,
        ) -> u32,
    >,

    /// ROIを計算する。戻り値の領域は後続の画像効果に累積され、ホストのフラグメント描画範囲に反映される。
    pub calc_roi: Option<
        unsafe extern "C" fn(
            base: Roi,
            params_ptr: *const f32,
            count: u32,
            layer_time_us: i64,
            downsample_x: f32,
            downsample_y: f32,
        ) -> Roi,
    >,

    /// 0を返すフレームでは画像/音声処理を省略する。
    pub is_need_render_frame:
        Option<unsafe extern "C" fn(params_ptr: *const f32, count: u32, layer_time_us: i64) -> u32>,

    /// 音声エフェクトの処理。画像エフェクトは `None`。
    pub audio: Option<&'static audio::AudioVTable>,

    /// 配置を変えるエフェクトの処理。
    pub placement: Option<placement::PlacementFn>,

    pub on_property_edited: Option<unsafe extern "C" fn(params_ptr: *const f32, count: u32)>,

    pub on_property_restored: Option<unsafe extern "C" fn(params_ptr: *const f32, count: u32)>,

    pub poll_writeback:
        Option<unsafe extern "C" fn(out_ptr: *mut PropertyWriteback, out_cap: u32) -> u32>,

    pub setup_accelerator:
        Option<unsafe extern "C" fn(accelerator: *const AcceleratorHandleV2) -> u32>,
}

pub const ENTRY_SYMBOL: &[u8] = b"zexium_effect_entry_abi2\0";
pub type EntryFn = unsafe extern "C" fn() -> *const EffectVTable;

#[must_use]
pub const fn uniform_size_std(count: u32) -> u32 {
    count.div_ceil(4) * 16
}

/// Packs scalar parameters into the standard 16-byte uniform layout.
///
/// # Safety
///
/// `params_ptr` must point to at least `count` initialized `f32` values, and
/// `out_ptr` must point to a writable buffer of at least
/// `uniform_size_std(count)` bytes. The source and destination must be valid
/// for the duration of this call and must not overlap.
pub const unsafe fn pack_uniform_std(params_ptr: *const f32, count: u32, out_ptr: *mut u8) {
    let total = uniform_size_std(count) as usize;
    if total == 0 {
        return;
    }
    unsafe {
        std::ptr::write_bytes(out_ptr, 0, total);
        let params = std::slice::from_raw_parts(params_ptr, count as usize);
        std::ptr::copy_nonoverlapping(params.as_ptr().cast::<u8>(), out_ptr, params.len() * 4);
    }
}

/// `fragment_effect!` の行を `EffectParamSchema` の並びへ展開する。色の1行は R, G, B, A の4行になる。
#[doc(hidden)]
#[macro_export]
macro_rules! param_rows {
    ([$($done:expr,)*]) => {
        &[$($done),*]
    };
    (
        [$($done:expr,)*]
        ($key:literal, $label:literal, Color, [$r:expr, $g:expr, $b:expr, $a:expr])
        $($rest:tt)*
    ) => {
        $crate::param_rows!([
            $($done,)*
            $crate::param_row!(concat!($key, "_r"), $label, Color, 0.0, 1.0, 0.0, $r, ""),
            $crate::param_row!(concat!($key, "_g"), $label, Color, 0.0, 1.0, 0.0, $g, ""),
            $crate::param_row!(concat!($key, "_b"), $label, Color, 0.0, 1.0, 0.0, $b, ""),
            $crate::param_row!(concat!($key, "_a"), $label, Color, 0.0, 1.0, 0.0, $a, ""),
        ] $($rest)*)
    };
    (
        [$($done:expr,)*]
        ($key:literal, $label:literal, $kind:ident, $min:expr, $max:expr, $step:expr, $default:expr $(, $options:literal)?)
        $($rest:tt)*
    ) => {
        $crate::param_rows!([
            $($done,)*
            $crate::param_row!($key, $label, $kind, $min, $max, $step, $default, concat!($($options)?)),
        ] $($rest)*)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! param_row {
    ($key:expr, $label:literal, $kind:ident, $min:expr, $max:expr, $step:expr, $default:expr, $options:expr) => {
        $crate::EffectParamSchema {
            key: $crate::StrRef::from_str($key),
            label: $crate::StrRef::from_str($label),
            kind: $crate::ParamKind::$kind,
            min: $min,
            max: $max,
            step: $step,
            default_float: $default,
            enum_options: $crate::StrRef::from_str($options),
        }
    };
}

/// 透明な画素を透明のまま返すエフェクトの外接矩形。入力と同じ。
///
/// # Safety
///
/// ポインタを読まないため、どの引数でも安全。`EffectVTable::calc_roi` の型に合わせて `unsafe`。
#[must_use]
pub const unsafe extern "C" fn keep_bounds(
    bounds: Roi,
    _params: *const f32,
    _count: u32,
    _time_us: i64,
    _scale_x: f32,
    _scale_y: f32,
) -> Roi {
    bounds
}

/// 全画面フラグメントで完結する画像エフェクトのエントリを定義する。
///
/// `$shader` は `build.rs` が生成する Slang のファイル名。各行は
/// `key, label, kind, min, max, step, default` の順。色は `key, label, Color, [r, g, b, a]`。
/// uniform へは宣言順に1値ずつ詰める（色は4値）。
#[macro_export]
macro_rules! fragment_effect {
    (
        id: $id:literal,
        name: $name:literal,
        category: $category:literal,
        shader: $shader:literal,
        $(render: $render:path,)?
        // `map_tex` に読む画像を指定する `FilePath` パラメータの位置。
        $(texture: $texture:literal,)?
        // 出力が入力の外へ広がらないことの宣言。`keep_bounds` を指定する。
        $(roi: $roi:path,)?
        params: [$($row:tt),* $(,)?] $(,)?
    ) => {
        static SLANG: &[u8] = include_str!(concat!(env!("OUT_DIR"), "/", $shader, ".slang")).as_bytes();

        static PARAM_SCHEMA: &[$crate::EffectParamSchema] = $crate::param_rows!([] $($row)*);

        static META: $crate::EffectMeta = $crate::EffectMeta {
            id: $crate::StrRef::from_str($id),
            name: $crate::StrRef::from_str($name),
            category: $crate::StrRef::from_str($category),
            param_schema: $crate::FfiSlice::from_static(PARAM_SCHEMA),
            kind: $crate::EffectKind::Image,
            author: $crate::StrRef::from_str("Zexium"),
            description: $crate::StrRef::empty(),
            uuid: $crate::StrRef::from_str($id),
            is_dummy: 0,
            use_composition_camera: 0,
        };

        unsafe extern "C" fn meta() -> *const $crate::EffectMeta {
            &raw const META
        }
        unsafe extern "C" fn slang() -> $crate::SlangSource {
            $crate::SlangSource {
                ptr: SLANG.as_ptr(),
                len: SLANG.len(),
            }
        }
        unsafe extern "C" fn uniform_size() -> u32 {
            $crate::uniform_size_std(PARAM_SCHEMA.len() as u32)
        }
        unsafe extern "C" fn pack_uniform(params_ptr: *const f32, count: u32, out_ptr: *mut u8) {
            // Safety: ホストは `count` 個の値と `uniform_size()` バイトの出力先を渡す。
            unsafe { $crate::pack_uniform_std(params_ptr, count, out_ptr) }
        }

        static VTABLE: $crate::EffectVTable = $crate::EffectVTable {
            meta,
            slang,
            uniform_size,
            pack_uniform,
            requires_texture_param: {
                let texture: Option<unsafe extern "C" fn() -> u32> = None;
                $(
                    unsafe extern "C" fn texture_param() -> u32 {
                        $texture
                    }
                    let texture: Option<unsafe extern "C" fn() -> u32> = Some(texture_param);
                )?
                texture
            },
            vertex_slang: None,
            compute_slang: None,
            compute_dispatch: None,
            custom_render: {
                let custom: Option<
                    unsafe extern "C" fn(*const $crate::EffectRenderContext, *const f32, u32) -> u32,
                > = None;
                $(
                    unsafe extern "C" fn entry(
                        context: *const $crate::EffectRenderContext,
                        params_ptr: *const f32,
                        count: u32,
                    ) -> u32 {
                        // Safety: ホストは呼び出し中有効な文脈と `count` 個の値を渡す。
                        let Some(passes) = (unsafe {
                            $crate::passes::Passes::new(context, SLANG, params_ptr, count)
                        }) else {
                            return 1;
                        };
                        match $render(&passes) {
                            Ok(()) => 0,
                            Err($crate::passes::PassError(code)) => code,
                        }
                    }
                    let custom: Option<
                        unsafe extern "C" fn(*const $crate::EffectRenderContext, *const f32, u32) -> u32,
                    > = Some(entry);
                )?
                custom
            },
            calc_roi: {
                let roi: Option<
                    unsafe extern "C" fn($crate::Roi, *const f32, u32, i64, f32, f32) -> $crate::Roi,
                > = None;
                $(
                    let roi: Option<
                        unsafe extern "C" fn($crate::Roi, *const f32, u32, i64, f32, f32) -> $crate::Roi,
                    > = Some($roi);
                )?
                roi
            },
            is_need_render_frame: None,
            audio: None,
            placement: None,
            on_property_edited: None,
            on_property_restored: None,
            poll_writeback: None,
            setup_accelerator: None,
        };

        /// ホストが解決するエントリ。返す表は静的領域にあり、ライブラリの生存中有効。
        #[unsafe(no_mangle)]
        pub extern "C" fn zexium_effect_entry_abi2() -> *const $crate::EffectVTable {
            &raw const VTABLE
        }

        const _: $crate::EntryFn = zexium_effect_entry_abi2;
    };
}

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

    unsafe extern "C" fn dummy_meta() -> *const EffectMeta {
        std::ptr::null()
    }
    unsafe extern "C" fn dummy_slang() -> SlangSource {
        SlangSource {
            ptr: std::ptr::null(),
            len: 0,
        }
    }
    unsafe extern "C" fn dummy_uniform_size() -> u32 {
        0
    }
    unsafe extern "C" fn dummy_pack_uniform(_: *const f32, _: u32, _: *mut u8) {}

    #[test]
    fn test_vtable_setup_accelerator_invocation() {
        let vtable = EffectVTable {
            meta: dummy_meta,
            slang: dummy_slang,
            uniform_size: dummy_uniform_size,
            pack_uniform: dummy_pack_uniform,
            requires_texture_param: None,
            vertex_slang: None,
            compute_slang: None,
            compute_dispatch: None,
            custom_render: None,
            calc_roi: None,
            is_need_render_frame: None,
            audio: None,
            placement: None,
            on_property_edited: None,
            on_property_restored: None,
            poll_writeback: None,
            setup_accelerator: Some(dummy_setup_accelerator),
        };

        let handle = AcceleratorHandleV2::new(AcceleratorBackend::Vulkan, 1);
        let f = vtable.setup_accelerator.unwrap();
        assert_eq!(unsafe { f(&raw const handle) }, 0);
        assert_eq!(unsafe { f(std::ptr::null()) }, 1);
    }
}
