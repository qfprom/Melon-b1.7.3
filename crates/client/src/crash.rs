//! What happens when something goes wrong for good: the world is saved and the player is told why the game stopped.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

/// Where the last panic came from.
static PLACE: Mutex<String> = Mutex::new(String::new());

/// Remember the place of every panic, besides printing it.
pub fn watch() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let (Ok(mut place), Some(at)) = (PLACE.lock(), info.location()) {
            *place = at.to_string();
        }
        print(info);
    }));
}

/// Run `body`. A panic becomes an error that says what happened.
pub fn guard<R>(body: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(body)).map_err(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str).or(panic.downcast_ref::<&str>().copied());
        let place = PLACE.lock().map(|p| p.clone()).unwrap_or_default();
        format!("{}\n{place}", text.unwrap_or("unknown error"))
    })
}

/// Tell the player something in a box of its own and wait until he closes it. For when the game cannot draw.
pub fn show(text: &str) {
    eprintln!("melon-client: {text}");
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        const ERROR_ICON: u32 = 0x10;
        const TO_FRONT: u32 = 0x10000;
        let wide = |s: &str| s.replace('\0', " ").encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide("Minecraft"));
        // SAFETY: both texts end with a zero and live until the call returns.
        unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), ERROR_ICON | TO_FRONT) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_become_errors() {
        assert_eq!(guard(|| 5), Ok(5));
        assert!(guard(|| -> () { panic!("plain") }).unwrap_err().starts_with("plain\n"));
        assert!(guard(|| -> () { panic!("with {}", 1) }).unwrap_err().starts_with("with 1\n"));
    }
}
