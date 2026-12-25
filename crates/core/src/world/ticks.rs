//! The world's own clock work: scheduled block ticks, random block ticks, and the tick order.

use super::{cell, tables, BlockCall, World};
use crate::block;
use crate::entity::{spawner, unseeded};
use crate::events::Event;
use crate::lighting::LightKind;
use crate::weather::DAY_LENGTH;
use std::collections::{BTreeMap, HashSet, VecDeque};

/// At most this many scheduled ticks run in one world tick.
const SCHEDULED_PER_TICK: usize = 1000;
/// Chunks this far from a player get random ticks.
const TICK_RADIUS: i32 = 9;
const RANDOM_TICKS_PER_CHUNK: usize = 80;
/// Blocks must have loaded chunks this far around to be ticked.
const TICK_MARGIN: i32 = 8;
/// Some of the changed chunks are written whenever this many ticks have passed.
pub const AUTOSAVE_PERIOD: i64 = 40;

/// A block update waiting in the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledTick { pub x: i32, pub y: i32, pub z: i32, pub id: u8, pub time: i64 }

/// Scheduled ticks ordered by due time, then by when they were asked for. One block ID can wait only
/// once per cell.
#[derive(Default)]
pub struct TickQueue {
    /// By due time. Blocks use few different delays, so there are few times, each with many ticks.
    due: BTreeMap<i64, VecDeque<ScheduledTick>>,
    waiting: HashSet<(i32, i32, i32, u8), super::CoordBuild>,
}

impl TickQueue {
    pub fn len(&self) -> usize { self.waiting.len() }
    pub fn is_empty(&self) -> bool { self.waiting.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = &ScheduledTick> { self.due.values().flatten() }

    fn push(&mut self, tick: ScheduledTick) {
        if self.waiting.insert((tick.x, tick.y, tick.z, tick.id)) { self.due.entry(tick.time).or_default().push_back(tick); }
    }

    fn pop(&mut self, now: Option<i64>) -> Option<ScheduledTick> {
        let mut first = self.due.first_entry()?;
        if now.is_some_and(|now| *first.key() > now) { return None; }
        let tick = first.get_mut().pop_front()?;
        if first.get().is_empty() { first.remove(); }
        self.waiting.remove(&(tick.x, tick.y, tick.z, tick.id));
        Some(tick)
    }
}

impl World {
    // --- scheduled ticks ---

    /// Ask for `block::update_tick` in `delay` ticks. Ignored if this block ID already waits here or
    /// if the surroundings are not loaded.
    pub fn schedule_tick(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32) {
        // Nothing ticks in the world of a server, so nobody would ever take these out again.
        if self.remote || !self.tickable(x, y, z) { return; }
        if self.immediate_ticks {
            self.run_scheduled(ScheduledTick { x, y, z, id, time: 0 });
        } else {
            // Beta leaves the due time of an air tick at zero.
            let time = if id > 0 { self.time + delay as i64 } else { 0 };
            self.ticks.push(ScheduledTick { x, y, z, id, time });
        }
    }

    pub fn scheduled_ticks(&self) -> &TickQueue { &self.ticks }

    /// Beta does not save scheduled ticks: leaving a dimension loses them.
    pub fn forget_scheduled_ticks(&mut self) { self.ticks = TickQueue::default(); }

    fn tickable(&self, x: i32, y: i32, z: i32) -> bool {
        const M: i32 = TICK_MARGIN;
        self.area_loaded(x - M, y - M, z - M, x + M, y + M, z + M)
    }

    /// Run what is due, oldest first. With `all`, due times are ignored. Returns true if any are left.
    pub fn run_scheduled_ticks(&mut self, all: bool) -> bool {
        for _ in 0..self.ticks.len().min(SCHEDULED_PER_TICK) {
            let Some(tick) = self.ticks.pop((!all).then_some(self.time)) else { break; };
            if self.tickable(tick.x, tick.y, tick.z) { self.run_scheduled(tick); }
        }
        !self.ticks.is_empty()
    }

    fn run_scheduled(&mut self, t: ScheduledTick) {
        if t.id != 0 && self.block_id(t.x, t.y, t.z) == t.id { self.call_block(BlockCall::Tick, t.x, t.y, t.z, t.id); }
    }

    // --- random ticks ---

    /// Step the generator that picks cells for random ticks and return its new value, low bits cut.
    fn next_cell(&mut self) -> i32 {
        self.tick_seed = self.tick_seed.wrapping_mul(3).wrapping_add(1_013_904_223);
        self.tick_seed >> 2
    }

    fn run_random_ticks(&mut self) {
        let mut area = std::mem::take(&mut self.tick_area);
        area.clear();
        for e in self.players() {
            let (px, pz) = ((e.x / 16.0).floor() as i32, (e.z / 16.0).floor() as i32);
            for dx in -TICK_RADIUS..=TICK_RADIUS {
                for dz in -TICK_RADIUS..=TICK_RADIUS { area.insert(px + dx, pz + dz); }
            }
        }
        if self.cave_sound_wait > 0 { self.cave_sound_wait -= 1; }
        for (cx, cz) in area.iter() {
            if self.load_chunk(cx, cz) { self.tick_chunk(cx, cz); }
        }
        self.tick_area = area;
    }

    fn tick_chunk(&mut self, cx: i32, cz: i32) {
        let (bx, bz) = (cx * 16, cz * 16);
        if self.cave_sound_wait == 0 {
            let r = self.next_cell();
            self.try_cave_sound(bx + (r & 15), r >> 16 & 127, bz + (r >> 8 & 15));
        }
        if self.rand.next_i32_bound(100_000) == 0 && self.weather.is_raining() && self.weather.is_thundering() {
            let r = self.next_cell();
            let (x, z) = (bx + (r & 15), bz + (r >> 8 & 15));
            let y = self.rain_height(x, z);
            if self.is_rained_on(x, y, z) {
                self.strike_lightning(x as f64, y as f64, z as f64);
                self.weather.since_strike = 2;
            }
        }
        if self.rand.next_i32_bound(16) == 0 {
            let r = self.next_cell();
            self.try_freeze(bx + (r & 15), bz + (r >> 8 & 15));
        }
        let mut cells = [0i32; RANDOM_TICKS_PER_CHUNK];
        cells.fill_with(|| self.next_cell());
        // Most cells hold blocks that do not care, and most lie in layers without any block that does. Those are
        // left out without a look at the blocks, which would have to come from slow memory.
        let mut from = 0;
        while let Some(chunk) = self.chunks.edit(&(cx, cz)) {
            let layers = chunk.tick_layers();
            let id = |r: i32| chunk.blocks[cell((r & 15) as usize, (r >> 16 & 127) as usize, (r >> 8 & 15) as usize)];
            let (mut maybe, mut count) = ([0u8; RANDOM_TICKS_PER_CHUNK], 0);
            for (n, r) in cells.iter().enumerate().skip(from) {
                maybe[count] = n as u8;
                count += (layers >> (r >> 18 & 31) & 1) as usize;
            }
            // A block tick may change blocks further on, so the rest is looked at again after each.
            let Some(n) = maybe[..count].iter().map(|&n| n as usize).find(|&n| tables::ticks_randomly(id(cells[n]))) else { break; };
            let r = cells[n];
            let id = id(r);
            self.call_block(BlockCall::Tick, bx + (r & 15), r >> 16 & 127, bz + (r >> 8 & 15), id);
            from = n + 1;
        }
    }

    /// Eerie noise from a dark air pocket near, but not next to, a player.
    fn try_cave_sound(&mut self, x: i32, y: i32, z: i32) {
        if self.block_id(x, y, z) != 0 || self.stored_light(x, y, z) as i32 > self.rand.next_i32_bound(8) { return; }
        if self.sky_light(x, y, z) > 0 { return; }
        let (fx, fy, fz) = (x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
        let Some(near) = self.closest_player(fx, fy, fz, 8.0) else { return; };
        if self.entity_or_departed(near).is_some_and(|p| super::distance_sq(p, fx, fy, fz) > 4.0) {
            let pitch = 0.8 + self.rand.next_f32() * 0.2;
            self.play_sound(fx, fy, fz, "ambient.cave.cave", 0.7, pitch);
            self.cave_sound_wait = self.rand.next_i32_bound(12_000) + 6_000;
        }
    }

    /// In cold biomes: lay snow while it snows, and turn still water to ice.
    fn try_freeze(&mut self, x: i32, z: i32) {
        let y = self.rain_height(x, z);
        if !self.climate(x, z).snows || !(0..128).contains(&y) || self.block_light(x, y, z) >= 10 { return; }
        let (below, here) = (self.block_id(x, y - 1, z), self.block_id(x, y, z));
        const ICE: u8 = 79;
        if self.weather.is_raining() && here == 0 && block::can_place_at(self, x, y, z, 78)
            && below != ICE && tables::blocks_movement(below)
        {
            self.set_block_id_notify(x, y, z, 78);
        }
        if below == 9 && self.block_meta(x, y - 1, z) == 0 { self.set_block_id_notify(x, y - 1, z, ICE); }
    }

    // --- the tick ---

    /// One world tick, apart from entities: weather, sleeping, spawning, sky, time, block ticks.
    pub fn tick(&mut self) {
        if self.has_sky() { self.weather.tick(&mut self.rand); }
        if self.all_players_asleep() {
            let disturbed = self.spawn_hostile && self.difficulty >= 1 && spawner::disturb_sleepers(self);
            if !disturbed {
                let next_day = self.time + DAY_LENGTH;
                self.time = next_day - next_day % DAY_LENGTH;
                self.wake_players();
            }
        }
        spawner::spawn_tick(self, self.spawn_hostile, self.spawn_peaceful);
        if self.refresh_sky_darkening() { self.events.push(Event::SkyDarkeningChanged); }
        // The save still carries the time before this tick.
        if (self.time + 1) % AUTOSAVE_PERIOD == 0 && !self.hold_saves { self.save_chunks(false); }
        self.time += 1;
        self.run_scheduled_ticks(false);
        self.run_random_ticks();
    }

    /// Recompute `sky_darkening`. Returns true if it changed.
    pub fn refresh_sky_darkening(&mut self) -> bool {
        let now = self.compute_sky_darkening(1.0);
        std::mem::replace(&mut self.sky_darkening, now) != now
    }

    fn all_players_asleep(&self) -> bool {
        let mut players = self.players().peekable();
        !self.remote && players.peek().is_some() && players.all(|p| p.is_sleeping() && p.is_fully_asleep())
    }

    fn wake_players(&mut self) {
        let sleepers: Vec<i32> = self.players().filter(|e| e.is_sleeping()).map(|e| e.id).collect();
        for id in sleepers { self.with_entity(id, |e, world| e.wake_up(world)); }
        self.weather.clear();
    }

    /// Smoke, drips and other idle block effects around the viewer.
    pub fn display_ticks(&mut self, x: i32, y: i32, z: i32) {
        // The world's own generator picks the cells. The effects draw from one made for this call.
        let mut effects = unseeded::new_random();
        for _ in 0..1000 {
            let mut near = |c: i32| c + self.rand.next_i32_bound(16) - self.rand.next_i32_bound(16);
            let (x, y, z) = (near(x), near(y), near(z));
            if (0..128).contains(&y) { self.reach(x, z); }
            let id = self.block_id(x, y, z);
            if id == 0 { continue; }
            // Redstone ore is the one block whose sparks draw from the world's generator.
            let own = id != block::redstone::ORE_LIT;
            if own { std::mem::swap(&mut self.rand, &mut effects); }
            block::random_display_tick(self, x, y, z, id);
            if own { std::mem::swap(&mut self.rand, &mut effects); }
        }
    }

    /// Brighter of stored sky and block light, ignoring the time of day.
    pub fn stored_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 { return 0; }
        self.chunk_read((x >> 4, z >> 4));
        self.light(LightKind::Sky, x, y, z).max(self.light(LightKind::Block, x, y, z))
    }
}
