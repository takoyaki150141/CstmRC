use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// Put `text` on the Windows clipboard as UTF-16.
pub fn set_text(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        OpenClipboard(None).map_err(|error| format!("OpenClipboard: {error}"))?;

        let result = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|error| format!("EmptyClipboard: {error}"))?;
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes)
                .map_err(|error| format!("GlobalAlloc: {error}"))?;
            let pointer = GlobalLock(handle) as *mut u16;
            if pointer.is_null() {
                return Err("GlobalLock returned null".to_string());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
            let _ = GlobalUnlock(handle);
            SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(handle.0)))
                .map_err(|error| format!("SetClipboardData: {error}"))?;
            Ok(())
        })();

        let _ = CloseClipboard();
        result
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn copies_text() {
        super::set_text("extension-change-clipboard-test").unwrap();
    }
}
