use arc_swap::ArcSwap;
use libloading::{Library, Symbol};
use std::{
    collections::HashSet,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};
use zexium_effect_api::{ENTRY_SYMBOL, EffectVTable, EntryFn, LEGACY_ENTRY_SYMBOLS};
use zexium_effect_lua::LuaEffectSource;
use zexium_shared_abi::{ParamRowOwned, PluginError};

pub struct EffectPlugin {
    pub id: String,
    pub name: String,
    pub category: String,
    #[allow(dead_code)]
    pub uuid: String,
    pub vtable: &'static EffectVTable,
    _lib: Library,
}

pub enum EffectSource {
    Native(EffectPlugin),
    Lua(LuaEffectSource),
}

impl EffectSource {
    pub fn id(&self) -> &str {
        match self {
            Self::Native(p) => &p.id,
            Self::Lua(s) => &s.id,
        }
    }

    #[allow(dead_code)]
    pub fn uuid(&self) -> &str {
        match self {
            Self::Native(p) => &p.uuid,
            Self::Lua(s) => &s.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Native(p) => &p.name,
            Self::Lua(s) => &s.name,
        }
    }

    pub fn category(&self) -> &str {
        match self {
            Self::Native(p) => &p.category,
            Self::Lua(s) => &s.category,
        }
    }

    /// 音声エフェクトの処理。画像エフェクトと Lua は `None`。
    #[must_use]
    pub fn audio(&self) -> Option<&'static zexium_effect_api::audio::AudioVTable> {
        match self {
            Self::Native(plugin) => plugin.vtable.audio,
            Self::Lua(_) => None,
        }
    }

    pub fn kind(&self) -> zexium_effect_api::EffectKind {
        match self {
            Self::Native(plugin) => unsafe { &*((plugin.vtable.meta)()) }.kind,
            Self::Lua(_) => zexium_effect_api::EffectKind::Image,
        }
    }

    pub fn slang_bytes(&self) -> &[u8] {
        match self {
            Self::Native(p) => {
                let src = unsafe { (p.vtable.slang)() };
                unsafe { src.as_slice() }
            }
            Self::Lua(s) => s.slang.as_bytes(),
        }
    }

    pub fn param_schema(&self) -> Vec<ParamRowOwned> {
        match self {
            Self::Native(p) => {
                let meta = unsafe { &*((p.vtable.meta)()) };
                let raw = unsafe { meta.param_schema.as_slice() };
                raw.iter().map(|s| unsafe { s.to_owned_row() }).collect()
            }
            Self::Lua(s) => s.param_schema.clone(),
        }
    }

    pub fn requires_texture_param_index(&self) -> Option<u32> {
        match self {
            Self::Native(p) => p.vtable.requires_texture_param.map(|f| unsafe { f() }),
            Self::Lua(_) => None,
        }
    }

    pub fn uniform_size(&self) -> u32 {
        match self {
            Self::Native(p) => unsafe { (p.vtable.uniform_size)() },
            Self::Lua(s) => zexium_effect_api::uniform_size_std(s.param_schema.len() as u32),
        }
    }

    pub fn pack_uniform(&self, params: &[f32], out: &mut [u8]) {
        match self {
            Self::Native(p) => unsafe {
                (p.vtable.pack_uniform)(params.as_ptr(), params.len() as u32, out.as_mut_ptr());
            },
            Self::Lua(_) => unsafe {
                zexium_effect_api::pack_uniform_std(
                    params.as_ptr(),
                    params.len() as u32,
                    out.as_mut_ptr(),
                );
            },
        }
    }

    /// 配置エフェクトなら `out` を書き換える。値は `params` をスキーマ順に渡す。
    pub fn place(
        &self,
        params: &std::collections::HashMap<String, f32>,
        out: &mut zexium_effect_api::placement::Placement,
    ) {
        let Self::Native(plugin) = self else {
            return;
        };
        let Some(apply) = plugin.vtable.placement else {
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
        let Self::Native(plugin) = self else {
            return bounds;
        };
        let Some(roi) = plugin.vtable.calc_roi else {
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
        matches!(self, Self::Native(p) if p.vtable.placement.is_some() || p.vtable.calc_roi.is_some())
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
        match self {
            Self::Native(p) => p.vtable.custom_render,
            Self::Lua(_) => None,
        }
    }

    pub fn compute_slang(&self) -> Option<&str> {
        match self {
            Self::Native(p) => p.vtable.compute_slang.map(|f| {
                let src = unsafe { f() };
                std::str::from_utf8(unsafe { src.as_slice() }).unwrap_or("")
            }),
            Self::Lua(_) => None,
        }
    }

    pub fn compute_dispatch(
        &self,
        values: &[f32],
        width: u32,
        height: u32,
    ) -> Option<zexium_shared_abi::ComputeDispatch> {
        match self {
            Self::Native(p) => p
                .vtable
                .compute_dispatch
                .map(|f| unsafe { f(values.as_ptr(), values.len() as u32, width, height) }),
            Self::Lua(_) => None,
        }
    }

    pub fn setup_accelerator(
        &self,
        handle: &zexium_effect_api::AcceleratorHandleV2,
    ) -> Result<(), u32> {
        match self {
            Self::Native(p) => {
                if let Some(f) = p.vtable.setup_accelerator {
                    let res = unsafe { f(handle as *const _) };
                    if res == 0 { Ok(()) } else { Err(res) }
                } else {
                    Ok(())
                }
            }
            Self::Lua(_) => Ok(()),
        }
    }
}

pub fn broadcast_setup_accelerator(handle: &zexium_effect_api::AcceleratorHandleV2) {
    let sources = registry();
    for source in sources.iter() {
        if let Err(code) = source.setup_accelerator(handle) {
            eprintln!(
                "[Zexium] エフェクトプラグイン '{}' のsetup_accelerator失敗: code={code}",
                source.id()
            );
        }
    }
}

fn registry_swap() -> &'static ArcSwap<Vec<Arc<EffectSource>>> {
    static SWAP: OnceLock<ArcSwap<Vec<Arc<EffectSource>>>> = OnceLock::new();
    SWAP.get_or_init(|| ArcSwap::new(Arc::new(Vec::new())))
}

fn push_unique(
    ids: &mut HashSet<String>,
    sources: &mut Vec<Arc<EffectSource>>,
    source: EffectSource,
) {
    if ids.insert(source.id().to_owned()) {
        sources.push(Arc::new(source));
    } else {
        eprintln!("{}", t!("[Zexium] エフェクトID重複、除外: %{arg0}"));
    }
}

pub fn load_all(effects_dir: &Path, scripts_dir: &Path) {
    let mut ids = HashSet::new();
    let mut sources: Vec<Arc<EffectSource>> = Vec::new();

    for plugin in load_native(effects_dir) {
        push_unique(&mut ids, &mut sources, EffectSource::Native(plugin));
    }
    for lua_source in zexium_effect_lua::load_dir(scripts_dir) {
        zexium_infra::localization::load_plugin_catalog(&lua_source.script_path);
        push_unique(&mut ids, &mut sources, EffectSource::Lua(lua_source));
    }

    sources.sort_by(|a, b| a.id().cmp(b.id()));
    for s in &sources {
        let kind = match s.as_ref() {
            EffectSource::Native(_) => "native",
            EffectSource::Lua(_) => "lua",
        };
        eprintln!(
            "{}",
            t!(
                "[Zexium] エフェクト登録: %{arg0} (%{arg1}) [%{arg2}]",
                arg0 = format!("{}", s.id()),
                arg1 = format!("{}", s.name()),
                arg2 = format!("{}", kind)
            )
        );
    }
    registry_swap().store(Arc::new(sources));
}

pub fn registry() -> Arc<Vec<Arc<EffectSource>>> {
    registry_swap().load_full()
}

pub fn by_id(id: &str) -> Option<Arc<EffectSource>> {
    registry().iter().find(|p| p.id() == id).cloned()
}

pub fn reload_one(path: &Path) -> Result<(), PluginError> {
    let new_plugin = load_one(path)?;
    let current = registry_swap().load_full();
    let Some(pos) = current.iter().position(|s| s.id() == new_plugin.id) else {
        return Err(PluginError::Load(format!(
            "既存エフェクト未検出、新規追加は対象外: {}",
            new_plugin.id
        )));
    };

    let id = new_plugin.id.clone();
    let mut new_plugin = Some(new_plugin);
    let next: Vec<Arc<EffectSource>> = current
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if i == pos {
                Arc::new(EffectSource::Native(
                    new_plugin.take().expect("posは一度のみ一致"),
                ))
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

pub fn reload_lua(sources: Vec<LuaEffectSource>) {
    let current = registry_swap().load_full();
    let mut ids = HashSet::new();
    let mut next: Vec<Arc<EffectSource>> = Vec::new();

    for s in current.iter() {
        if matches!(s.as_ref(), EffectSource::Native(_)) && ids.insert(s.id().to_owned()) {
            next.push(Arc::clone(s));
        }
    }
    for lua_source in sources {
        push_unique(&mut ids, &mut next, EffectSource::Lua(lua_source));
    }

    next.sort_by(|a, b| a.id().cmp(b.id()));
    let count = next.len();
    registry_swap().store(Arc::new(next));
    eprintln!(
        "{}",
        t!(
            "[Zexium] Luaエフェクト再ロード完了: %{arg0}件",
            arg0 = format!("{}", count)
        )
    );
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

pub fn default_effects_lua_dir() -> PathBuf {
    default_effects_dir()
        .parent()
        .map(|p| p.join("scripts"))
        .unwrap_or_else(|| PathBuf::from("scripts"))
}

fn load_one(path: &Path) -> Result<EffectPlugin, PluginError> {
    zexium_infra::localization::load_plugin_catalog(path);
    let lib = unsafe { Library::new(path) }.map_err(|e| PluginError::Load(e.to_string()))?;
    for legacy in LEGACY_ENTRY_SYMBOLS {
        if unsafe { lib.get::<EntryFn>(*legacy) }.is_ok() {
            return Err(PluginError::Load(
                "旧ABIプラグインは非対応（ABI v2で再ビルドが必要）".to_owned(),
            ));
        }
    }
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
