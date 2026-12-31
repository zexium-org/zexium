//! C ABI の拡張。

use std::ffi::{CStr, CString, c_char, c_int};
use zexium_foundation::num;

use libloading::Library;
use zexium_sdk::extension::{
    ExtensionContext, ExtensionMetadata, ExtensionPlugin, MenuBarSection, MenuItemDescriptor,
    MenuLocation,
};

const ENTRY_SYMBOL: &[u8] = b"zexium_c_extension_entry\0";

#[repr(C)]
struct HostTable {
    struct_size: c_int,
    app_name: *const c_char,
    version: c_int,
    show_toast: unsafe extern "C" fn(*const c_char),
    log_info: unsafe extern "C" fn(*const c_char),
    log_error: unsafe extern "C" fn(*const c_char),
}
// Safety: 全項目が不変の静的データと関数を指す。
unsafe impl Sync for HostTable {}

#[repr(C)]
struct PluginTable {
    struct_size: c_int,
    plugin_id: *const c_char,
    name: *const c_char,
    version: *const c_char,
    author: *const c_char,
    description: *const c_char,
    init: Option<unsafe extern "C" fn(*const HostTable) -> c_int>,
    exit: Option<unsafe extern "C" fn() -> c_int>,
    command: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
}

static HOST_TABLE: HostTable = HostTable {
    struct_size: num::struct_size::<HostTable>(),
    app_name: c"Zexium".as_ptr(),
    version: 0x0008_000b,
    show_toast: log,
    log_info: log,
    log_error: log,
};

/// Safety: `message` は null か、NUL 終端の文字列。
unsafe extern "C" fn log(message: *const c_char) {
    // Safety: 呼び出し規約どおり。
    if let Some(message) = unsafe { string(message) } {
        eprintln!("[Zexium C plugin] {message}");
    }
}

/// Safety: `value` は null か、NUL 終端の文字列。
unsafe fn string(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    // Safety: null でないことを確認済み。
    Some(
        unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned(),
    )
}

pub struct CExtension {
    table: &'static PluginTable,
    metadata: ExtensionMetadata,
    initialized: bool,
}
// Safety: 表は不変で、関数は UI スレッドからのみ呼ぶ。
unsafe impl Send for CExtension {}
// Safety: 同上。共有参照から呼ぶ関数はない。
unsafe impl Sync for CExtension {}

impl CExtension {
    /// Safety: `lib` は返る値より長く保持する。
    pub(crate) unsafe fn load(lib: &Library) -> Result<Self, String> {
        // Safety: シンボルの型は C ヘッダが定める。
        let entry =
            unsafe { lib.get::<unsafe extern "C" fn() -> *const PluginTable>(ENTRY_SYMBOL) }
                .map_err(|e| format!("拡張のエントリがありません: {e}"))?;
        // Safety: 表はライブラリの静的データで、呼び出し元が `lib` を保持する。
        let table = unsafe { entry().as_ref() }.ok_or("拡張の表が null です")?;
        if usize::try_from(table.struct_size).is_ok_and(|size| size < size_of::<PluginTable>()) {
            return Err("拡張の表が小さすぎます".to_owned());
        }
        // Safety: 表の文字列は null か NUL 終端。
        let text = |value| unsafe { string(value) };
        let id = text(table.plugin_id)
            .filter(|s| !s.is_empty())
            .ok_or("plugin_id がありません")?;
        let name = text(table.name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        let mut metadata = ExtensionMetadata::new(id, name);
        metadata.version = text(table.version).unwrap_or(metadata.version);
        metadata.author = text(table.author).unwrap_or(metadata.author);
        metadata.description = text(table.description).unwrap_or(metadata.description);
        Ok(Self {
            table,
            metadata,
            initialized: false,
        })
    }

    fn command_id(&self) -> String {
        format!("{}.command", self.metadata.id)
    }
}

impl ExtensionPlugin for CExtension {
    fn metadata(&self) -> ExtensionMetadata {
        self.metadata.clone()
    }

    fn init(&mut self, ctx: &mut ExtensionContext) -> Result<(), String> {
        if let Some(init) = self.table.init {
            // Safety: 表は静的で、呼び出しの間有効。
            let code = unsafe { init(&raw const HOST_TABLE) };
            if code != 0 {
                return Err(format!("初期化が {code} を返しました"));
            }
        }
        self.initialized = true;
        if self.table.command.is_some() {
            ctx.register_menu(MenuItemDescriptor {
                location: MenuLocation::MenuBar(MenuBarSection::Plugins),
                label: self.metadata.name.clone(),
                command_id: self.command_id(),
            });
        }
        Ok(())
    }

    fn on_command(&mut self, command_id: &str, _ctx: &mut ExtensionContext) -> Result<(), String> {
        let command = self.table.command.ok_or("コマンドがありません")?;
        let name = CString::new(command_id).map_err(|e| e.to_string())?;
        // Safety: `name` は呼び出しの間有効な NUL 終端文字列。
        match unsafe { command(name.as_ptr()) } {
            0 => Ok(()),
            code => Err(format!("コマンドが {code} を返しました")),
        }
    }
}

impl Drop for CExtension {
    fn drop(&mut self) {
        if let Some(exit) = self.table.exit.filter(|_| self.initialized) {
            // Safety: 初期化に成功した拡張の終了処理を 1 回だけ呼ぶ。
            let code = unsafe { exit() };
            if code != 0 {
                eprintln!("[Zexium C plugin] 終了処理が {code} を返しました");
            }
        }
    }
}
