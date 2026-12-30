use arc_swap::ArcSwap;
use libloading::{Library, Symbol};
use std::{
    collections::HashSet,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};
use zexium_effect_api::{ENTRY_SYMBOL, EffectVTable, EntryFn};
use zexium_shared_abi::{ParamRowOwned, PluginError};

/// エフェクトが受け付ける次元と、掛けた後の次元。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// 2D だけに掛かる。画像を処理する。
    Flat,
    /// 2D だけに掛かり、3D にする。
    Raise,
    /// 2D にも 3D にも掛かり、3D にする。
    Solid,
    /// 2D にも 3D にも掛かり、2D にする。
    Project,
    /// 次元を変えず、どちらにも掛かる。配置、音声、合成の設定。
    Neutral,
}

pub struct EffectPlugin {
    pub id: String,
    pub name: String,
    pub category: String,
    pub uuid: String,
    pub vtable: &'static EffectVTable,
    _lib: Library,
}

impl EffectPlugin {
    fn meta(&self) -> &'static zexium_effect_api::EffectMeta {
        // Safety: `vtable` はライブラリとともに生存し、`meta` は静的な値を返す。
        unsafe { &*((self.vtable.meta)()) }
    }

    /// 音声エフェクトの処理。画像エフェクトは `None`。
    #[must_use]
    pub fn audio(&self) -> Option<&'static zexium_effect_api::audio::AudioVTable> {
        self.vtable.audio
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        match self.id.as_str() {
            "extrude" => Stage::Raise,
            "rt_material" => Stage::Solid,
            "flatten" => Stage::Project,
            id if id.starts_with("rt_") => Stage::Neutral,
            _ if self.audio().is_some() || self.vtable.placement.is_some() => Stage::Neutral,
            _ => Stage::Flat,
        }
    }

    pub fn kind(&self) -> zexium_effect_api::EffectKind {
        self.meta().kind
    }

    pub fn slang_bytes(&self) -> &[u8] {
        // Safety: 返る断片は `vtable` を持つライブラリが生存する間有効。
        unsafe { (self.vtable.slang)().as_slice() }
    }

    pub fn param_schema(&self) -> Vec<ParamRowOwned> {
        // Safety: スキーマは静的な配列で、各行の文字列も静的。
        unsafe { self.meta().param_schema.as_slice() }
            .iter()
            .map(|row| unsafe { row.to_owned_row() })
            .collect()
    }

    pub fn requires_texture_param_index(&self) -> Option<u32> {
        // Safety: 引数を取らず、値を返すだけの関数。
        self.vtable.requires_texture_param.map(|f| unsafe { f() })
    }

    pub fn uniform_size(&self) -> u32 {
        // Safety: 引数を取らず、値を返すだけの関数。
        unsafe { (self.vtable.uniform_size)() }
    }

    pub fn pack_uniform(&self, params: &[f32], out: &mut [u8]) {
        let count = u32::try_from(params.len()).unwrap_or(u32::MAX);
        // Safety: `out` は `uniform_size` 以上で、`params` は `count` 個の値を持つ。
        unsafe { (self.vtable.pack_uniform)(params.as_ptr(), count, out.as_mut_ptr()) }
    }

    /// 配置エフェクトなら `out` を書き換える。値は `params` をスキーマ順に渡す。
    pub fn place(
        &self,
        params: &std::collections::HashMap<String, f32>,
        out: &mut zexium_effect_api::placement::Placement,
    ) {
        let Some(apply) = self.vtable.placement else {
            return;
        };
        let values = self.values(params);
        let count = u32::try_from(values.len()).unwrap_or(u32::MAX);
        // Safety: `out` はこの呼び出しだけが書き、`values` は `len` 個の値を持つ。
        unsafe { apply(out, values.as_ptr(), count) }
    }

    /// 後のエフェクトへ渡す外接矩形。矩形を変えないエフェクトは `bounds` のまま。
    #[must_use]
    pub fn bounds(
        &self,
        params: &std::collections::HashMap<String, f32>,
        bounds: zexium_effect_api::Roi,
    ) -> zexium_effect_api::Roi {
        let Some(roi) = self.vtable.calc_roi else {
            return bounds;
        };
        let values = self.values(params);
        let count = u32::try_from(values.len()).unwrap_or(u32::MAX);
        // Safety: `values` は `len` 個の値を持つ。
        unsafe { roi(bounds, values.as_ptr(), count, 0, 1.0, 1.0) }
    }

    /// 画素を処理せず、配置か外接矩形だけを変えるエフェクトか。
    #[must_use]
    pub fn is_geometry_only(&self) -> bool {
        (self.vtable.placement.is_some() || self.vtable.calc_roi.is_some())
            && self.slang_bytes().is_empty()
    }

    fn values(&self, params: &std::collections::HashMap<String, f32>) -> Vec<f32> {
        self.param_schema()
            .iter()
            .map(|row| params.get(&row.key).copied().unwrap_or(row.default_float))
            .collect()
    }

    pub fn custom_render(
        &self,
    ) -> Option<
        unsafe extern "C" fn(*const zexium_effect_api::EffectRenderContext, *const f32, u32) -> u32,
    > {
        self.vtable.custom_render
    }

    pub fn compute_slang(&self) -> Option<&str> {
        self.vtable.compute_slang.map(|f| {
            // Safety: 返る断片は `vtable` を持つライブラリが生存する間有効。
            std::str::from_utf8(unsafe { f().as_slice() }).unwrap_or("")
        })
    }

    pub fn compute_dispatch(
        &self,
        values: &[f32],
        width: u32,
        height: u32,
    ) -> Option<zexium_shared_abi::ComputeDispatch> {
        let count = u32::try_from(values.len()).unwrap_or(u32::MAX);
        self.vtable
            .compute_dispatch
            // Safety: `values` は `count` 個の値を持つ。
            .map(|f| unsafe { f(values.as_ptr(), count, width, height) })
    }

    pub fn setup_accelerator(
        &self,
        handle: &zexium_effect_api::AcceleratorHandleV2,
    ) -> Result<(), u32> {
        let Some(setup) = self.vtable.setup_accelerator else {
            return Ok(());
        };
        // Safety: `handle` は呼び出しの間有効な参照。
        match unsafe { setup(handle) } {
            0 => Ok(()),
            code => Err(code),
        }
    }
}

pub fn broadcast_setup_accelerator(handle: &zexium_effect_api::AcceleratorHandleV2) {
    let sources = registry();
    for source in sources.iter() {
        if let Err(code) = source.setup_accelerator(handle) {
            eprintln!(
                "[Zexium] エフェクトプラグイン '{}' のsetup_accelerator失敗: code={code}",
                source.id
            );
        }
    }
}

fn registry_swap() -> &'static ArcSwap<Vec<Arc<EffectPlugin>>> {
    static SWAP: OnceLock<ArcSwap<Vec<Arc<EffectPlugin>>>> = OnceLock::new();
    SWAP.get_or_init(|| ArcSwap::new(Arc::new(Vec::new())))
}

pub fn load_all(effects_dir: &Path) {
    let mut ids = HashSet::new();
    let mut plugins: Vec<Arc<EffectPlugin>> = Vec::new();
    for plugin in load_native(effects_dir) {
        if ids.insert(plugin.id.clone()) {
            plugins.push(Arc::new(plugin));
        } else {
            eprintln!(
                "{}",
                t!("[Zexium] エフェクトID重複、除外: %{arg0}", arg0 = plugin.id)
            );
        }
    }
    plugins.sort_by(|a, b| a.id.cmp(&b.id));
    for plugin in &plugins {
        eprintln!(
            "{}",
            t!(
                "[Zexium] エフェクト登録: %{arg0} (%{arg1})",
                arg0 = plugin.id,
                arg1 = plugin.name
            )
        );
    }
    registry_swap().store(Arc::new(plugins));
}

pub fn registry() -> Arc<Vec<Arc<EffectPlugin>>> {
    registry_swap().load_full()
}

pub fn by_id(id: &str) -> Option<Arc<EffectPlugin>> {
    registry().iter().find(|p| p.id == id).cloned()
}

pub fn reload_one(path: &Path) -> Result<(), PluginError> {
    let new_plugin = load_one(path)?;
    let current = registry_swap().load_full();
    let Some(pos) = current.iter().position(|s| s.id == new_plugin.id) else {
        return Err(PluginError::Load(format!(
            "既存エフェクト未検出、新規追加は対象外: {}",
            new_plugin.id
        )));
    };

    let id = new_plugin.id.clone();
    let mut new_plugin = Some(new_plugin);
    let next: Vec<Arc<EffectPlugin>> = current
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if i == pos {
                Arc::new(new_plugin.take().expect("posは一度のみ一致"))
            } else {
                Arc::clone(s)
            }
        })
        .collect();
    registry_swap().store(Arc::new(next));
    eprintln!(
        "{}",
        t!(
            "[Zexium] エフェクト再ロード完了: %{arg0}",
            arg0 = format!("{}", id)
        )
    );
    Ok(())
}

fn load_native(effects_dir: &Path) -> Vec<EffectPlugin> {
    let entries = match std::fs::read_dir(effects_dir) {
        Ok(e) => e,
        Err(err) => {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] effects/ 読み込み失敗: %{arg0}",
                    arg0 = format!("{}", err)
                )
            );
            return Vec::new();
        }
    };
    let candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_dylib(p))
        .collect();

    candidates
        .iter()
        .filter_map(|path| match load_one(path) {
            Ok(p) => Some(p),
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] エフェクト読み込み失敗 %{arg0}: %{arg1}",
                        arg1 = format!("{}", err)
                    )
                );
                None
            }
        })
        .collect()
}

pub fn default_effects_dir() -> PathBuf {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return PathBuf::from("effects");
    };

    #[cfg(target_os = "macos")]
    {
        let resources_dir = exe_dir.join("../Resources/effects");
        if resources_dir.is_dir() {
            return resources_dir;
        }
    }

    exe_dir.join("effects")
}

fn load_one(path: &Path) -> Result<EffectPlugin, PluginError> {
    zexium_infra::localization::load_plugin_catalog(path);
    let lib = unsafe { Library::new(path) }.map_err(|e| PluginError::Load(e.to_string()))?;
    let entry: Symbol<EntryFn> = unsafe { lib.get(ENTRY_SYMBOL) }
        .map_err(|_| PluginError::Load("ABI v2エントリが無いため拒否".to_owned()))?;
    let vtable: &'static EffectVTable = unsafe { &*entry() };
    let meta = unsafe { &*((vtable.meta)()) };
    let id = unsafe { meta.id.try_as_str() }
        .ok_or(PluginError::InvalidField("meta.id"))?
        .to_owned();
    let name = unsafe { meta.name.try_as_str() }
        .ok_or(PluginError::InvalidField("meta.name"))?
        .to_owned();
    let category = unsafe { meta.category.try_as_str() }
        .ok_or(PluginError::InvalidField("meta.category"))?
        .to_owned();
    let uuid_str =
        unsafe { meta.uuid.try_as_str() }.ok_or(PluginError::InvalidField("meta.uuid"))?;
    let uuid = if uuid_str.is_empty() {
        id.clone()
    } else {
        uuid_str.to_owned()
    };
    Ok(EffectPlugin {
        id,
        name,
        category,
        uuid,
        vtable,
        _lib: lib,
    })
}

fn is_dylib(path: &Path) -> bool {
    matches!(
        path.extension().and_then(OsStr::to_str),
        Some("so" | "dylib" | "dll")
    )
}
