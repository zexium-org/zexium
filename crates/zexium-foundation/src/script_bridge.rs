use std::sync::{Mutex, OnceLock};

/// rendererがextensionsを直接参照しないよう、合成ルート（main）が登録する
/// スクリプト関数ブリッジ。
pub type ScriptBridgeFn = zexium_lua_runtime::ScriptBridgeFn;

fn bridge() -> &'static Mutex<Option<ScriptBridgeFn>> {
    static BRIDGE: OnceLock<Mutex<Option<ScriptBridgeFn>>> = OnceLock::new();
    BRIDGE.get_or_init(|| Mutex::new(None))
}

pub fn register_script_bridge(f: ScriptBridgeFn) {
    *bridge().lock().unwrap() = Some(f);
}

pub fn script_bridge() -> Option<ScriptBridgeFn> {
    bridge().lock().unwrap().clone()
}
