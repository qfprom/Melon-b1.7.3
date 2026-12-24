//! Stand-ins for the two unseeded random sources Beta's entities use: `new Random()` and `Math.random()`.
//!
//! They start from the clock. A harness calls [`reset`] so a run can be replayed.

use crate::java_random::JavaRandom;
use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

struct Sources { seeds: JavaRandom, math: JavaRandom }

impl Sources {
    fn new(seed: i64) -> Self { Self { seeds: JavaRandom::new(seed), math: JavaRandom::new(seed ^ 0x5DEEC) } }
}

thread_local! {
    static SOURCES: RefCell<Sources> = RefCell::new(Sources::new(
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64)));
}

pub fn reset(seed: i64) { SOURCES.with(|s| *s.borrow_mut() = Sources::new(seed)); }

/// A seed for something that Beta seeds from the clock.
pub fn new_seed() -> i64 { SOURCES.with(|s| s.borrow_mut().seeds.next_long()) }

/// A random source for something that was never given a seed.
pub fn new_random() -> JavaRandom { JavaRandom::new(new_seed()) }

/// Uniform in [0, 1).
pub fn math_random() -> f64 { SOURCES.with(|s| s.borrow_mut().math.next_f64()) }
