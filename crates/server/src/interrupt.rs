//! Ctrl+C, a closed console window and requests to end, so that the program saves before it stops.

use std::sync::atomic::{AtomicBool, Ordering};

/// Someone wants the program to end.
pub static REQUESTED: AtomicBool = AtomicBool::new(false);
/// Everything is saved.
pub static SAVED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod system {
    use super::*;
    use std::time::Duration;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }

    /// Windows calls this on a thread of its own.
    unsafe extern "system" fn on_event(kind: u32) -> i32 {
        const CTRL_CLOSE: u32 = 2;
        REQUESTED.store(true, Ordering::SeqCst);
        // From here on Windows ends the program as soon as this returns, or after some seconds.
        while kind >= CTRL_CLOSE && !SAVED.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        1
    }

    pub fn watch() -> bool {
        // SAFETY: the handler is a plain function that lives as long as the program and only touches atomics.
        unsafe { SetConsoleCtrlHandler(Some(on_event), 1) != 0 }
    }
}

#[cfg(unix)]
mod system {
    use super::*;

    extern "C" {
        fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    }

    extern "C" fn on_signal(_: i32) {
        REQUESTED.store(true, Ordering::SeqCst);
    }

    pub fn watch() -> bool {
        const FAILED: usize = usize::MAX;
        // Hangup, interrupt and terminate have these numbers on every Unix.
        // SAFETY: the handler only stores to an atomic, which is allowed in a signal handler.
        [1, 2, 15].iter().all(|&number| unsafe { signal(number, on_signal) } != FAILED)
    }
}

#[cfg(not(any(windows, unix)))]
mod system {
    pub fn watch() -> bool {
        false
    }
}

/// Set [`REQUESTED`] from now on instead of dying. False when the system refuses.
pub fn watch() -> bool {
    system::watch()
}
