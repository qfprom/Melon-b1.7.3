//! `--stepped`: time stands still unless a script moves it, and every random number has a fixed start.
//!
//! tools/visual_parity.py plays the same script on the real client (tools/oracle/capture), which counts
//! ticks, frames and random draws in the same way, and compares the pictures.

use crate::timer::Now;
use melon_core::entity::unseeded;
use melon_core::java_random::JavaRandom;
use melon_core::world::World;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

/// 2026-07-15 12:00:00 UTC, in milliseconds. The title screen has no special splash on that day.
const START_MS: i64 = 1_784_116_800_000;
const TICK_MS: i64 = 50;

/// One frame that a script asked for, and the ticks before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    pub ticks: i32,
    pub partial: f32,
}

pub struct Stepped {
    now: Rc<Cell<Now>>,
    ticks: i64,
    seed: i64,
    pub partial: f32,
    pub turns: VecDeque<Turn>,
}

impl Stepped {
    pub fn new(seed: i64) -> Self {
        let stepped = Self {
            now: Rc::new(Cell::new(Now { wall_ms: START_MS, mono_ns: 0 })),
            ticks: 0,
            seed,
            partial: 1.0,
            turns: VecDeque::new(),
        };
        stepped.reseed();
        stepped
    }

    pub fn clock(&self) -> impl FnMut() -> Now {
        let now = self.now.clone();
        move || now.get()
    }

    /// Call before each tick: fifty milliseconds pass, and unseeded randomness starts over, so that
    /// one draw too many shifts nothing in later ticks.
    pub fn advance(&mut self) {
        self.ticks += 1;
        self.now.set(Now { wall_ms: START_MS + self.ticks * TICK_MS, mono_ns: self.ticks * TICK_MS * 1_000_000 });
        self.reseed();
    }

    /// Also for threads that start later, such as the one that loads a world.
    pub fn reseed(&self) {
        unseeded::start_from(self.start());
    }

    /// The world's own random numbers start over with each tick too.
    pub fn reseed_world(&self, world: &mut World) {
        world.rand = JavaRandom::new(self.start() ^ 0x77);
        world.tick_seed = self.start() as i32;
    }

    fn start(&self) -> i64 {
        self.seed.wrapping_mul(31).wrapping_add(self.ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_is_fifty_milliseconds_and_repeats() {
        let run = || {
            let mut s = Stepped::new(7);
            let mut clock = s.clock();
            s.advance();
            (clock(), unseeded::math_random(), unseeded::new_seed())
        };
        let first = run();
        assert_eq!(first.0, Now { wall_ms: START_MS + 50, mono_ns: 50_000_000 });
        assert_eq!(first, run());
    }
}
