//! Text from the system clipboard, read only when the player pastes.

/// The clipboard's text, or `None` when it holds something else or cannot be opened.
#[cfg(windows)]
pub fn read() -> Option<String> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(window: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(memory: *mut c_void) -> *const u16;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }
    const UNICODE_TEXT: u32 = 13;

    // SAFETY: the handle and its lock are only used between opening and closing the clipboard, and the text is
    // read up to the size of its block.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let memory = GetClipboardData(UNICODE_TEXT);
        let start = if memory.is_null() { std::ptr::null() } else { GlobalLock(memory) };
        let text = (!start.is_null()).then(|| {
            let units = std::slice::from_raw_parts(start, GlobalSize(memory) / 2);
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            let text = String::from_utf16_lossy(&units[..end]);
            GlobalUnlock(memory);
            text
        });
        CloseClipboard();
        text
    }
}

#[cfg(not(windows))]
pub fn read() -> Option<String> {
    None
}
