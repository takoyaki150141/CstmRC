use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Registry::{
    RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};

pub const CONVERT_CLSID: &str = "{34765871-0a0b-436e-aac1-203015cd002c}";
pub const UPLOAD_CLSID: &str = "{aeb6f269-2728-4547-8edd-385be3445309}";

pub const CONVERT_HANDLER: &str =
    r"Software\Classes\*\shellex\ContextMenuHandlers\CstmRC";
pub const UPLOAD_HANDLER: &str =
    r"Software\Classes\*\shellex\ContextMenuHandlers\CstmRCUpload";

const LEGACY_ENTRIES: &[(&str, &str)] = &[
    (
        r"Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChange",
        "{1f3d8c2a-9e4b-4b7a-8c2d-6e5f4a3b2c10}",
    ),
    (
        r"Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChangeUpload",
        "{7b1e4a2c-3d5f-4a6b-9c8d-1e2f3a4b5c6d}",
    ),
];

/// True when the path is inside the MSIX package directory (`WindowsApps`).
pub fn is_packaged_path(path: &Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .contains("\\windowsapps\\")
}

/// Point the classic right-click menu COM registration at the given DLL.
///
/// The package install path contains the version number, so it changes on
/// every update. Re-running this after an update keeps the classic menu alive.
pub fn register_classic_menu(dll: &Path) -> bool {
    if !dll.is_file() {
        return false;
    }
    cleanup_legacy_menu();
    let dll_text = dll.to_string_lossy();
    let entries = [
        (CONVERT_HANDLER, CONVERT_CLSID, "CstmRC"),
        (UPLOAD_HANDLER, UPLOAD_CLSID, "CstmRC Upload"),
    ];
    let mut ok = true;
    for (handler, clsid, name) in entries {
        let class_key = format!(r"Software\Classes\CLSID\{clsid}");
        let inproc_key = format!(r"{class_key}\InprocServer32");
        ok &= set_hkcu(handler, None, clsid);
        ok &= set_hkcu(&class_key, None, name);
        ok &= set_hkcu(&inproc_key, None, &dll_text);
        ok &= set_hkcu(&inproc_key, Some("ThreadingModel"), "Apartment");
    }
    ok
}

/// Remove the context menu entries that older versions (Extension Change)
/// registered under the previous name.
pub fn cleanup_legacy_menu() {
    for (handler, clsid) in LEGACY_ENTRIES {
        delete_hkcu(handler);
        delete_hkcu(&format!(r"Software\Classes\CLSID\{clsid}"));
    }
}

fn delete_hkcu(subkey: &str) {
    let subkey: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()));
    }
}

fn set_hkcu(subkey: &str, value_name: Option<&str>, value: &str) -> bool {
    let subkey: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let name: Vec<u16> = value_name
        .map(|name| name.encode_utf16().chain(std::iter::once(0)).collect())
        .unwrap_or_default();
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let name_ptr = if value_name.is_some() {
        PCWSTR(name.as_ptr())
    } else {
        PCWSTR::null()
    };
    let status: WIN32_ERROR = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            name_ptr,
            REG_SZ.0,
            Some(data.as_ptr() as *const core::ffi::c_void),
            (data.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    status.0 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_path_detection() {
        assert!(is_packaged_path(Path::new(
            r"C:\Program Files\WindowsApps\CstmRC_0.14.0.0_x64__7hxfma3nw1tqj\CstmRC.exe"
        )));
        assert!(!is_packaged_path(Path::new(
            r"C:\Projects\extension_change\target\release\CstmRC.exe"
        )));
    }
}
