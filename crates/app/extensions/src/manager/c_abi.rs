//! C ABI の拡張を読み込む表とアダプタ。

use std::ffi::{CStr, CString, c_char, c_int};
use zexium_sdk::extension::{
    ExtensionContext, ExtensionMetadata, ExtensionPlugin, MenuBarSection, MenuItemDescriptor,
    MenuLocation,
};

#[repr(C)]
pub(super) struct CHostAppTable {
    struct_size: c_int,
    app_name: *const c_char,
    version: c_int,
    show_toast: Option<unsafe extern "C" fn(*const c_char)>,
    log_info: Option<unsafe extern "C" fn(*const c_char)>,
    log_error: Option<unsafe extern "C" fn(*const c_char)>,
}
unsafe impl Sync for CHostAppTable {}

#[repr(C)]
pub(super) struct CCommonPluginTable {
    pub(super) struct_size: c_int,
    pub(super) plugin_id: *const c_char,
    pub(super) name: *const c_char,
    pub(super) version: *const c_char,
    pub(super) author: *const c_char,
    pub(super) description: *const c_char,
    pub(super) init: Option<unsafe extern "C" fn(*const CHostAppTable) -> c_int>,
    pub(super) exit: Option<unsafe extern "C" fn() -> c_int>,
    pub(super) command: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
}

static C_HOST_TABLE: CHostAppTable = CHostAppTable {
    struct_size: std::mem::size_of::<CHostAppTable>() as c_int,
    app_name: c"Zexium".as_ptr(),
    version: 0x0008_0009,
    show_toast: Some(c_host_toast),
    log_info: Some(c_host_log_info),
    log_error: Some(c_host_log_error),
};

unsafe extern "C" fn c_host_toast(message: *const c_char) {
    if let Some(message) = unsafe { c_string(message) } {
        eprintln!("[Zexium C plugin notification] {message}");
    }
}
unsafe extern "C" fn c_host_log_info(message: *const c_char) {
    if let Some(message) = unsafe { c_string(message) } {
        eprintln!("[Zexium C plugin] {message}");
    }
}
unsafe extern "C" fn c_host_log_error(message: *const c_char) {
    if let Some(message) = unsafe { c_string(message) } {
        eprintln!("[Zexium C plugin error] {message}");
    }
}
unsafe fn c_string<'a>(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned(),
    )
}

pub(super) struct CExtensionAdapter {
    pub(super) table: *const CCommonPluginTable,
    pub(super) metadata: ExtensionMetadata,
    pub(super) command_id: String,
    pub(super) initialized: bool,
}
unsafe impl Send for CExtensionAdapter {}
unsafe impl Sync for CExtensionAdapter {}

impl CExtensionAdapter {
    pub(super) unsafe fn from_table(table: *const CCommonPluginTable) -> Result<Self, String> {
        let table_ref = unsafe { table.as_ref() }.ok_or("C extension entry returned null")?;
        let required = std::mem::size_of::<CCommonPluginTable>() as c_int;
        if table_ref.struct_size < required {
            return Err(format!(
                "C extension table is too small: {} < {required}",
                table_ref.struct_size
            ));
        }
        let id = unsafe { c_string(table_ref.plugin_id) }
            .filter(|s| !s.is_empty())
            .ok_or("C extension has no plugin_id")?;
        let name = unsafe { c_string(table_ref.name) }
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        let mut metadata = ExtensionMetadata::new(id.clone(), name.clone());
        if let Some(value) = unsafe { c_string(table_ref.version) } {
            metadata.version = value;
        }
        if let Some(value) = unsafe { c_string(table_ref.author) } {
            metadata.author = value;
        }
        if let Some(value) = unsafe { c_string(table_ref.description) } {
            metadata.description = value;
        }
        Ok(Self {
            table,
            metadata,
            command_id: format!("{id}.command"),
            initialized: false,
        })
    }
}
impl ExtensionPlugin for CExtensionAdapter {
    fn metadata(&self) -> ExtensionMetadata {
        self.metadata.clone()
    }

    fn init(&mut self, ctx: &mut ExtensionContext) -> Result<(), String> {
        let table = unsafe { &*self.table };
        if let Some(init) = table.init {
            let code = unsafe { init(&C_HOST_TABLE) };
            if code != 0 {
                return Err(format!("C extension init returned {code}"));
            }
        }
        self.initialized = true;
        if table.command.is_some() {
            ctx.register_menu(MenuItemDescriptor {
                id: self.command_id.clone(),
                location: MenuLocation::MenuBar(MenuBarSection::Plugins),
                label: self.metadata.name.clone(),
                shortcut_hint: None,
                command_id: self.command_id.clone(),
                enabled: true,
                checked: None,
            });
        }
        Ok(())
    }

    fn on_command(&mut self, command_id: &str, _ctx: &mut ExtensionContext) -> Result<(), String> {
        if command_id != self.command_id {
            return Err("unknown C extension command".to_owned());
        }
        let table = unsafe { &*self.table };
        let Some(command) = table.command else {
            return Err("C extension has no command callback".to_owned());
        };
        let command_name = CString::new(command_id).map_err(|e| e.to_string())?;
        let code = unsafe { command(command_name.as_ptr()) };
        if code == 0 {
            Ok(())
        } else {
            Err(format!("C extension command returned {code}"))
        }
    }
}
impl Drop for CExtensionAdapter {
    fn drop(&mut self) {
        if self.initialized {
            if let Some(exit) = unsafe { &*self.table }.exit {
                let _ = unsafe { exit() };
            }
            self.initialized = false;
        }
    }
}
