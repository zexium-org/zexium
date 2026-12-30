//! 独自描画を行うプラグインへ渡す関数。

use super::super::{RenderEngine, Texture, create_effect_texture};
use super::EffectContext;
use std::cell::RefCell;
use std::collections::HashMap;
use zexium_effect_api::{CacheHandle, CacheImageRef};
use zexium_shared_abi::{ComputeDispatch, ResourceKind, ResourceRef, StrRef};

pub(super) struct CustomState {
    pub(super) engine: *mut RenderEngine,
    pub(super) src: Texture,
    pub(super) dst: Texture,
    pub(super) resources: HashMap<String, Texture>,
    pub(super) context: EffectContext,
}

/// パスのシェーダーを識別するキー。呼び出し順ではなく内容で決める。
fn source_key(prefix: &str, source: &str) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(source, &mut hasher);
    format!("{prefix}:{:x}", std::hash::Hasher::finish(&hasher))
}

thread_local! {
    pub(super) static CUSTOM_STATE: RefCell<Option<Box<CustomState>>> = const { RefCell::new(None) };
}

fn with_custom<R>(f: impl FnOnce(&mut CustomState, &mut RenderEngine) -> R) -> Option<R> {
    CUSTOM_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        let engine = unsafe { &mut *state.engine };
        Some(f(state, engine))
    })
}

fn resource_key(resource: ResourceRef) -> String {
    let name = unsafe { resource.name.try_as_str() }.unwrap_or("");
    format!("{:?}:{name}", resource.kind)
}

/// リソースの画素寸法。名前の末尾 `/N` は縦横を 1/2^N にした一時バッファを表す。
fn resource_size(engine: &RenderEngine, resource: ResourceRef) -> (u32, u32) {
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

fn resolve_resource(
    state: &mut CustomState,
    engine: &mut RenderEngine,
    resource: ResourceRef,
) -> Option<Texture> {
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
            let tex = create_effect_texture(&engine.device, width, height);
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
        let size = resource_size(engine, target);
        engine.run_slang_fragment(&key, &source, &src, aux.as_ref(), &dst, size, &constant)
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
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
    if ok { 0 } else { 1 }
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
    if ok { 0 } else { 1 }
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
        for y in 0..height as usize {
            for x in 0..width as usize {
                let i = (y * width as usize + x) * 4;
                let out = unsafe { buffer.add(y * pitch as usize + x * 4) };
                for c in 0..4 {
                    let v = (flat[i + c].clamp(0.0, 1.0) * 255.0).round() as u8;
                    unsafe { *out.add(c) = v };
                }
            }
        }
        true
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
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
        let mut bytes = Vec::with_capacity((width * height * 8) as usize);
        for y in 0..height as usize {
            for x in 0..width as usize {
                let inp = unsafe { buffer.add(y * pitch as usize + x * 4) };
                for c in 0..4 {
                    let v = f32::from(unsafe { *inp.add(c) }) / 255.0;
                    bytes.extend_from_slice(&half::f16::from_f32(v).to_le_bytes());
                }
            }
        }
        engine
            .queue
            .write_texture(
                &tex,
                &bytes,
                &ngpu::api::TextureDataLayout {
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
    if ok { 0 } else { 1 }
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
    with_custom(|state, engine| {
        let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
        let tex = create_effect_texture(&engine.device, width.max(1), height.max(1));
        state.resources.insert(key, tex);
    });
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
