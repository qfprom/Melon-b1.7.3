//! `--stepped`: time stands still unless a script moves it, and every random number has a fixed start.
//!
//! tools/visual_parity.py plays the same script on the real client (tools/oracle/capture), which counts
//! ticks, frames and random draws in the same way, and compares the pictures.

use crate::timer::Now;
use melon_core::block::glue::seed_block_rand;
use melon_core::entity::{unseeded, EntityKind};
use melon_core::java_random::JavaRandom;
use melon_core::tile_entity::TileEntity;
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

    fn tick_seed(&self) -> i64 {
        self.seed.wrapping_mul(31).wrapping_add(self.ticks)
    }

    /// Also for threads that start later, such as the one that loads a world.
    pub fn reseed(&self) {
        unseeded::start_from(self.tick_seed());
        seed_block_rand(self.tick_seed());
    }

    /// The two games load different chunks at different times, which draws from the world as well.
    pub fn reseed_world(&self, world: &mut World) {
        let seed = self.tick_seed();
        (world.rand, world.tick_seed) = (JavaRandom::new(seed ^ 0x77), seed as i32);
        let is_dispenser = |t: &TileEntity| matches!(t, TileEntity::Dispenser(_));
        let dispensers: Vec<_> = world.tile_entities.iter().filter(|(_, t)| is_dispenser(t)).map(|(at, _)| at).collect();
        for at in dispensers {
            if let Some(TileEntity::Dispenser(d)) = world.tile_entities.get_mut(&at) {
                d.rand = JavaRandom::new(seed);
            }
        }
    }

    /// What a new world and its player draw from.
    pub fn enter(&self, world: &mut World) {
        self.reseed_world(world);
        world.cave_sound_wait = 6000;
        // Entities got theirs in the order the chunks were loaded, so each starts from its place instead.
        for e in &mut world.entities {
            let place = |c: f64| (c * 32.0).floor() as i64;
            let own = if matches!(&e.kind, EntityKind::Player(p) if p.local) { 77 } else { place(e.x) * 341_873 + place(e.z) * 132_897 };
            e.rand = JavaRandom::new(self.seed.wrapping_add(own));
            // These two have drawn a pace from it already.
            match &mut e.kind {
                EntityKind::Slime(s) => s.jump_delay = 10,
                EntityKind::Squid(s) => s.phase_speed = 0.15,
                _ => {}
            }
        }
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
