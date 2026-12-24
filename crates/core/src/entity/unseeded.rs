//! Stand-ins for the two unseeded random sources Beta's entities use: `new Random()` and `Math.random()`.
//!
//! They start from the clock. A harness calls [`reset`] or [`start_from`] so a run can be replayed.

use crate::java_random::JavaRandom;
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

struct Sources { seeds: JavaRandom, math: JavaRandom }

impl Sources {
    fn new(seed: i64) -> Self { Self { seeds: JavaRandom::new(seed), math: JavaRandom::new(seed ^ 0x5DEEC) } }
}

/// Set by [`start_from`].
static FIXED: Mutex<Option<i64>> = Mutex::new(None);

thread_local! {
    static SOURCES: RefCell<Sources> = RefCell::new(Sources::new(
        FIXED.lock().ok().and_then(|f| *f)
            .unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64))));
}

pub fn reset(seed: i64) { SOURCES.with(|s| *s.borrow_mut() = Sources::new(seed)); }

/// Like [`reset`], and threads that have not drawn anything yet start from here as well.
pub fn start_from(seed: i64) {
    if let Ok(mut fixed) = FIXED.lock() { *fixed = Some(seed); }
    reset(seed);
}

/// A seed for something that Beta seeds from the clock.
pub fn new_seed() -> i64 { SOURCES.with(|s| s.borrow_mut().seeds.next_long()) }

/// A random source for something that was never given a seed.
pub fn new_random() -> JavaRandom { JavaRandom::new(new_seed()) }

/// Uniform in [0, 1).
pub fn math_random() -> f64 { SOURCES.with(|s| s.borrow_mut().math.next_f64()) }
