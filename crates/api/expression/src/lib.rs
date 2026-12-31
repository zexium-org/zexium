use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use zexium_shared_abi::StrRef;

mod compile;
#[cfg(test)]
mod tests;

pub use compile::{CompiledExpression, Token};

#[repr(C)]
pub struct ExpressionHostVTable {
    pub get_property:
        unsafe extern "C" fn(object_id: usize, prop_name: StrRef, fallback: f32) -> f32,
    pub get_time_seconds: unsafe extern "C" fn() -> f64,
    pub get_frame: unsafe extern "C" fn() -> i32,
    pub get_fps: unsafe extern "C" fn() -> f32,
    pub get_object_layer: unsafe extern "C" fn(object_id: usize) -> i32,
}
unsafe impl Send for ExpressionHostVTable {}
unsafe impl Sync for ExpressionHostVTable {}

#[repr(C)]
pub struct ExpressionEngineMeta {
    pub id: StrRef,
    pub name: StrRef,
    pub version: StrRef,
}
unsafe impl Send for ExpressionEngineMeta {}
unsafe impl Sync for ExpressionEngineMeta {}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ExpressionEvalContext {
    pub object_id: usize,
    pub frame: i32,
    pub time_seconds: f64,
    pub current_value: f32,
}

#[repr(C)]
pub struct ExpressionEngineVTable {
    pub meta: unsafe extern "C" fn() -> *const ExpressionEngineMeta,
    pub bind_host: unsafe extern "C" fn(host: *const ExpressionHostVTable),
    pub compile: unsafe extern "C" fn(script: StrRef) -> u64,
    pub evaluate: unsafe extern "C" fn(handle: u64, ctx: *const ExpressionEvalContext) -> f32,
    pub release: unsafe extern "C" fn(handle: u64),
}
unsafe impl Send for ExpressionEngineVTable {}
unsafe impl Sync for ExpressionEngineVTable {}

pub const ENTRY_SYMBOL: &[u8] = b"zexium_expression_engine_entry\0";
pub type EntryFn = unsafe extern "C" fn() -> *const ExpressionEngineVTable;

pub fn bind_expression_host(engine: &ExpressionEngineVTable, host: &'static ExpressionHostVTable) {
    unsafe {
        (engine.bind_host)(host);
    }
}

// ---------------------------------------------------------------------------
// グローバルな標準Expressionエンジンインスタンス & VTable
// ---------------------------------------------------------------------------

struct GlobalEngineState {
    host: Option<*const ExpressionHostVTable>,
    compiled: HashMap<u64, CompiledExpression>,
}
unsafe impl Send for GlobalEngineState {}
unsafe impl Sync for GlobalEngineState {}

static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);
static GLOBAL_STATE: OnceLock<Mutex<GlobalEngineState>> = OnceLock::new();

fn global_state() -> &'static Mutex<GlobalEngineState> {
    GLOBAL_STATE.get_or_init(|| {
        Mutex::new(GlobalEngineState {
            host: None,
            compiled: HashMap::new(),
        })
    })
}

static ENGINE_META: ExpressionEngineMeta = ExpressionEngineMeta {
    id: StrRef::from_str("zexium.expression.standard"),
    name: StrRef::from_str("Zexium Standard Math Expression Engine"),
    version: StrRef::from_str("1.0.0"),
};

unsafe extern "C" fn std_meta() -> *const ExpressionEngineMeta {
    &raw const ENGINE_META
}

unsafe extern "C" fn std_bind_host(host: *const ExpressionHostVTable) {
    let mut state = global_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.host = Some(host);
}

unsafe extern "C" fn std_compile(script: StrRef) -> u64 {
    let script_str = unsafe { script.as_str() };
    match CompiledExpression::parse(script_str) {
        Ok(compiled) => {
            let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
            let mut state = global_state()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.compiled.insert(handle, compiled);
            handle
        }
        Err(err) => {
            eprintln!("[Expression] Compile error: {err}");
            0
        }
    }
}

unsafe extern "C" fn std_evaluate(handle: u64, ctx: *const ExpressionEvalContext) -> f32 {
    let context = if ctx.is_null() {
        ExpressionEvalContext {
            object_id: 0,
            frame: 0,
            time_seconds: 0.0,
            current_value: 0.0,
        }
    } else {
        unsafe { *ctx }
    };

    let state = global_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state
        .compiled
        .get(&handle)
        .map_or(context.current_value, |expr| {
            let host_ref = state.host.and_then(|p| unsafe { p.as_ref() });
            expr.evaluate(&context, host_ref)
        })
}

unsafe extern "C" fn std_release(handle: u64) {
    let mut state = global_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.compiled.remove(&handle);
}

pub static STANDARD_EXPRESSION_ENGINE_VTABLE: ExpressionEngineVTable = ExpressionEngineVTable {
    meta: std_meta,
    bind_host: std_bind_host,
    compile: std_compile,
    evaluate: std_evaluate,
    release: std_release,
};

#[unsafe(no_mangle)]
pub extern "C" fn zexium_expression_engine_entry() -> *const ExpressionEngineVTable {
    &raw const STANDARD_EXPRESSION_ENGINE_VTABLE
}
