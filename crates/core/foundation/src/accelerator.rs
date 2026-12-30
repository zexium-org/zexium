use std::sync::{Mutex, OnceLock, PoisonError};

/// プラグインへ ABI v2 アクセラレータを通知するコールバック。
/// infraがeffects/objectsを直接参照しないよう、合成ルート（main）が登録する。
pub type AcceleratorBroadcastFn = fn(&zexium_shared_abi::AcceleratorHandleV2);

fn broadcasts() -> &'static Mutex<Vec<AcceleratorBroadcastFn>> {
    static BROADCASTS: OnceLock<Mutex<Vec<AcceleratorBroadcastFn>>> = OnceLock::new();
    BROADCASTS.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn register_broadcast(f: AcceleratorBroadcastFn) {
    let mut guard = broadcasts().lock().unwrap_or_else(PoisonError::into_inner);
    if !guard.iter().any(|g| std::ptr::fn_addr_eq(*g, f)) {
        guard.push(f);
    }
}

pub fn broadcast(handle: &zexium_shared_abi::AcceleratorHandleV2) {
    let fns: Vec<AcceleratorBroadcastFn> = broadcasts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    for f in fns {
        f(handle);
    }
}
