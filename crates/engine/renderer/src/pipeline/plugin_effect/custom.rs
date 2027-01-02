//! 独自描画を行うプラグインへ渡す関数。

use super::super::{RenderEngine, Texture, create_effect_texture};
use super::EffectContext;
use crate::pipeline::to_byte;
use std::cell::RefCell;
use std::collections::HashMap;
use zexium_effect_api::{CacheHandle, CacheImageRef};
use zexium_shared_abi::{ComputeDispatch, ResourceKind, ResourceRef, StrRef};

pub(super) struct CustomState<'d> {
    pub(super) engine: *mut RenderEngine<'d>,
    pub(super) src: Texture<'d>,
    pub(super) dst: Texture<'d>,
    pub(super) resources: HashMap<String, Texture<'d>>,
    pub(super) context: EffectContext,
}

/// パスのシェーダーを識別するキー。呼び出し順ではなく内容で決める。
fn source_key(prefix: &str, source: &str) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(source, &mut hasher);
    format!("{prefix}:{:x}", std::hash::Hasher::finish(&hasher))
}

thread_local! {
    /// ブランドは消去して保持する。格納は `run_custom_render` の
    /// 同期呼び出し中だけであり、コールバックもその中でしか呼ばれない
    /// （ABI契約）。呼び出し終了時に必ず取り除く。
    pub(super) static CUSTOM_STATE: RefCell<Option<Box<CustomState<'static>>>> =
        const { RefCell::new(None) };
}

fn with_custom<'d, R>(
    f: impl FnOnce(&mut CustomState<'d>, &mut RenderEngine<'d>) -> R,
) -> Option<R> {
    CUSTOM_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        // Safety: 格納中の状態は現在の `run_custom_render` のブランド
        // `'d` のもので、コールバックはその同期呼び出し中だけに来る。
        let state: &mut CustomState<'d> = unsafe {
            &mut *std::ptr::from_mut::<CustomState<'static>>(state).cast::<CustomState<'d>>()
        };
        let engine = unsafe { &mut *state.engine };
        Some(f(state, engine))
    })
}

fn resource_key(resource: ResourceRef) -> String {
    let name = unsafe { resource.name.try_as_str() }.unwrap_or("");
    format!("{:?}:{name}", resource.kind)
}

/// リソースの画素寸法。名前の末尾 `/N` は縦横を 1/2^N にした一時バッファを表す。
fn resource_size(engine: &RenderEngine<'_>, resource: ResourceRef) -> (u32, u32) {
    // Safety: 名前はプラグインの静的領域を指し、呼び出し中有効。
    let name = unsafe { resource.name.try_as_str() }.unwrap_or("");
    let level = name
        .rsplit_once('/')
        .and_then(|(_, level)| level.parse::<u32>().ok())
        .filter(|_| resource.kind == ResourceKind::Named)
        .unwrap_or(0);
    let scaled = |length: u32| length.checked_shr(level).unwrap_or(0).max(1);
    (scaled(engine.render_width), scaled(engine.render_height))
}

fn resolve_resource<'d>(
    state: &mut CustomState<'d>,
    engine: &RenderEngine<'d>,
    resource: ResourceRef,
) -> Option<Texture<'d>> {
    match resource.kind {
        ResourceKind::Object => Some(state.src.clone()),
        ResourceKind::Framebuffer => Some(state.dst.clone()),
        ResourceKind::Random => Some(engine.dummy_map_texture.clone()),
        ResourceKind::Named | ResourceKind::TempBuffer | ResourceKind::Cache => {
            let key = resource_key(resource);
            if let Some(tex) = state.resources.get(&key) {
                return Some(tex.clone());
            }
            let (width, height) = resource_size(engine, resource);
            let tex = create_effect_texture(&engine.device, width, height)
                .inspect_err(|error| eprintln!("[Zexium] {error}"))
                .ok()?;
            state.resources.insert(key, tex.clone());
            Some(tex)
        }
        ResourceKind::Image => None,
    }
}

pub(super) unsafe extern "C" fn custom_exec_pixelshader(
    data: *const u8,
    data_len: usize,
    target: ResourceRef,
    resources: *const ResourceRef,
    resource_count: u32,
    constant: *const u8,
    constant_len: usize,
) -> u32 {
    let source = unsafe { std::slice::from_raw_parts(data, data_len) };
    let source = String::from_utf8_lossy(source).into_owned();
    let constant = unsafe { std::slice::from_raw_parts(constant, constant_len) }.to_vec();
    let refs: Vec<ResourceRef> = if resources.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(resources, resource_count as usize) }.to_vec()
    };
    let ok = with_custom(|state, engine| {
        let Some(dst) = resolve_resource(state, engine, target) else {
            return false;
        };
        let src = refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
            .unwrap_or_else(|| state.src.clone());
        let aux = refs
            .get(1)
            .and_then(|r| resolve_resource(state, engine, *r));
        let mut constant = constant.clone();
        state.context.append_to(&mut constant);
        let key = source_key("custom-pixel", &source);
        engine.run_slang_fragment(&key, &source, &src, aux.as_ref(), &constant, (&dst, None))
    })
    .unwrap_or(false);
    u32::from(!ok)
}

pub(super) unsafe extern "C" fn custom_exec_computeshader(
    data: *const u8,
    data_len: usize,
    targets: *const ResourceRef,
    target_count: u32,
    resources: *const ResourceRef,
    resource_count: u32,
    constant: *const u8,
    constant_len: usize,
    dispatch: ComputeDispatch,
) -> u32 {
    let source = unsafe { std::slice::from_raw_parts(data, data_len) };
    let source = String::from_utf8_lossy(source).into_owned();
    let constant = unsafe { std::slice::from_raw_parts(constant, constant_len) }.to_vec();
    let target_refs: Vec<ResourceRef> = if targets.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(targets, target_count as usize) }.to_vec()
    };
    let refs: Vec<ResourceRef> = if resources.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(resources, resource_count as usize) }.to_vec()
    };
    let ok = with_custom(|state, engine| {
        let Some(dst) = target_refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
        else {
            return false;
        };
        let src = refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
            .unwrap_or_else(|| state.src.clone());
        let key = source_key("custom-compute", &source);
        engine.run_slang_compute(&key, &source, &src, &dst, &constant, Some(dispatch))
    })
    .unwrap_or(false);
    u32::from(!ok)
}

pub(super) unsafe extern "C" fn custom_get_resource_size(
    _resource: ResourceRef,
    width: *mut u32,
    height: *mut u32,
) -> u32 {
    let ok = with_custom(|_state, engine| {
        unsafe {
            *width = engine.render_width;
            *height = engine.render_height;
        }
        true
    })
    .unwrap_or(false);
    u32::from(!ok)
}

pub(super) unsafe extern "C" fn custom_get_resource_data(
    resource: ResourceRef,
    buffer: *mut u8,
    width: u32,
    height: u32,
    pitch: u32,
) -> u32 {
    let ok = with_custom(|state, engine| {
        let Some(tex) = resolve_resource(state, engine, resource) else {
            return false;
        };
        let flat = engine.read_texture_f32(&tex, width, height);
        let row = (width as usize).saturating_mul(4).max(1);
        for (y, texels) in flat.chunks_exact(row).take(height as usize).enumerate() {
            // Safety: ABI の契約により、`buffer` は `height` 行あり、各行は `pitch` バイト離れた
            // `width * 4` バイトの書き込み領域。借用はこの繰り返しの中で終わる。
            let out = unsafe {
                std::slice::from_raw_parts_mut(buffer.add(y.saturating_mul(pitch as usize)), row)
            };
            for (byte, &value) in out.iter_mut().zip(texels) {
                *byte = to_byte(value);
            }
        }
        true
    })
    .unwrap_or(false);
    u32::from(!ok)
}

pub(super) unsafe extern "C" fn custom_set_resource_data(
    resource: ResourceRef,
    buffer: *const u8,
    width: u32,
    height: u32,
    pitch: u32,
) -> u32 {
    let ok = with_custom(|state, engine| {
        let Some(tex) = resolve_resource(state, engine, resource) else {
            return false;
        };
        let row = (width as usize).saturating_mul(4);
        let bytes: Vec<u8> = (0..height as usize)
            .flat_map(|y| {
                // Safety: ABI の契約により、`buffer` は `height` 行あり、各行は `pitch` バイト
                // 離れた `width * 4` バイトの読み取り領域。呼び出しの間は変更されない。
                let texels = unsafe {
                    std::slice::from_raw_parts(buffer.add(y.saturating_mul(pitch as usize)), row)
                };
                texels
                    .iter()
                    .flat_map(|&c| half::f16::from_f32(f32::from(c) / 255.0).to_le_bytes())
            })
            .collect();
        engine
            .queue
            .write_texture_sync(
                &tex,
                &bytes,
                &ngpu::api::resource::TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            )
            .is_ok()
    })
    .unwrap_or(false);
    u32::from(!ok)
}

pub(super) unsafe extern "C" fn custom_release_resource(resource: ResourceRef) -> u32 {
    with_custom(|state, _engine| {
        state.resources.remove(&resource_key(resource));
    });
    0
}

unsafe extern "C" fn cache_get_image(_id: *const (), name: StrRef) -> CacheImageRef {
    let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
    let found = with_custom(|state, engine| {
        state
            .resources
            .get(&key)
            .map(|_| (engine.render_width, engine.render_height))
    })
    .flatten();
    match found {
        Some((width, height)) => CacheImageRef {
            resource: ResourceRef::cache(name),
            width,
            height,
            valid: 1,
        },
        None => CacheImageRef::empty(),
    }
}

unsafe extern "C" fn cache_create_image(
    _id: *const (),
    name: StrRef,
    width: u32,
    height: u32,
) -> CacheImageRef {
    let mut created = false;
    with_custom(|state, engine| {
        let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
        match create_effect_texture(&engine.device, width.max(1), height.max(1)) {
            Ok(tex) => {
                state.resources.insert(key, tex);
                created = true;
            }
            Err(error) => eprintln!("[Zexium] {error}"),
        }
    });
    if !created {
        return CacheImageRef::empty();
    }
    CacheImageRef {
        resource: ResourceRef::cache(name),
        width,
        height,
        valid: 1,
    }
}

unsafe extern "C" fn cache_clear_image(_id: *const (), name: StrRef) {
    with_custom(|state, _engine| {
        let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
        state.resources.remove(&key);
    });
}

pub(super) static CACHE_HANDLE: CacheHandle = CacheHandle {
    get_image: cache_get_image,
    create_image: cache_create_image,
    clear_image: cache_clear_image,
};
