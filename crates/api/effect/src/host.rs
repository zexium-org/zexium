//! ホストが処理するエフェクト。シェーダーを持たず、宣言は識別子とパラメータだけ。

/// ホストが識別子で解決するエフェクトのエントリを定義する。行の形は `fragment_effect!` と同じ。
#[macro_export]
macro_rules! host_effect {
    (
        id: $id:literal,
        name: $name:literal,
        category: $category:literal,
        params: [$($row:tt),* $(,)?] $(,)?
    ) => {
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
                ptr: std::ptr::null(),
                len: 0,
            }
        }
        unsafe extern "C" fn uniform_size() -> u32 {
            0
        }
        unsafe extern "C" fn pack_uniform(_: *const f32, _: u32, _: *mut u8) {}

        static VTABLE: $crate::EffectVTable = $crate::EffectVTable {
            meta,
            slang,
            uniform_size,
            pack_uniform,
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
