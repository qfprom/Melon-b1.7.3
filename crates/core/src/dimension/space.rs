//! Block edits with the neighbour reactions that generation and portals depend on.
//!
//! Nether populate is only exact if each placed block triggers what it triggers in the real game: springs flow
//! at once, still lava next to an edit wakes up, gravel drops, fire and mushrooms check their support.
//! [`Reactor`] provides those reactions on top of plain storage. A world with complete block dispatch can
//! implement [`EditSpace`] itself instead.

use super::blocks::*;
use super::portal;
use crate::java_random::JavaRandom;

/// Plain block storage. Coordinates outside loaded chunks are never written.
pub trait BlockStorage {
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool;
    /// Block id, 0 where nothing is loaded.
    fn id(&self, x: i32, y: i32, z: i32) -> u8;
    fn meta(&self, x: i32, y: i32, z: i32) -> u8;
    /// Stores a block. `keeps_meta` is false for the edit that resets metadata: that form also refreshes the
    /// height map in dimensions without sky light, the other form does not.
    fn store(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8, keeps_meta: bool);
    fn store_meta(&mut self, x: i32, y: i32, z: i32, meta: u8);
    /// Brightest of stored sky and block light, ignoring time of day.
    fn light(&self, x: i32, y: i32, z: i32) -> u8;
    /// The world's own generator (not the chunk generator's).
    fn rand(&mut self) -> &mut JavaRandom;
    fn schedule(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32);
    /// A block popped off and should drop its item. The draws for it have already been made.
    fn dropped(&mut self, _x: i32, _y: i32, _z: i32, _id: u8, _offset: [f64; 3]) {}
    /// Lava met something it burns or hardens: play `random.fizz` with this pitch and show smoke.
    fn fizzed(&mut self, _x: i32, _y: i32, _z: i32, _pitch: f32) {}
}

/// World edits used by populate, portals and the teleporter.
pub trait EditSpace {
    fn id(&self, x: i32, y: i32, z: i32) -> u8;
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool;
    fn light(&self, x: i32, y: i32, z: i32) -> u8;
    /// Sets a block with metadata 0 and tells its neighbours. False when the id was already there.
    fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// Same without telling the neighbours.
    fn set_quiet(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// While muted, no neighbour hears about any edit.
    fn mute(&mut self, on: bool);
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8);
    /// Runs a liquid block's tick now, and every tick it asks for as well.
    fn flow_now(&mut self, x: i32, y: i32, z: i32, id: u8, rand: &mut JavaRandom);
}

const LAVA_TICKS: i32 = 30;
const WATER_TICKS: i32 = 5;
const FIRE_TICKS: i32 = 40;
const FALL_TICKS: i32 = 3;
/// Cost of a direction in which no drop was found.
const NO_DROP: i32 = 1000;
/// -x, +x, -z, +z. Opposites are neighbours in this list.
const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

pub struct Reactor<'a, S: BlockStorage> {
    pub storage: &'a mut S,
    /// Liquids lose one level per block here instead of two when this is a Nether-like world.
    lava_flows_far: bool,
    muted: bool,
    instant: bool,
    /// Chosen flow directions. One array serves all flowing blocks, so a nested tick overwrites the choice of
    /// the tick that caused it. The real game shares it the same way and generated lava depends on that.
    flow_to: [bool; 4],
}

impl<'a, S: BlockStorage> Reactor<'a, S> {
    pub fn new(storage: &'a mut S, lava_flows_far: bool) -> Self {
        Self { storage, lava_flows_far, muted: false, instant: false, flow_to: [false; 4] }
    }

    fn area_loaded(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        if y + r < 0 || y - r >= 128 {
            return false;
        }
        ((x - r) >> 4..=(x + r) >> 4)
            .all(|cx| ((z - r) >> 4..=(z + r) >> 4).all(|cz| self.storage.chunk_loaded(cx, cz)))
    }

    fn writable(&self, x: i32, y: i32, z: i32) -> bool {
        (0..128).contains(&y) && self.storage.chunk_loaded(x >> 4, z >> 4)
    }

    fn set_with_meta(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8, tell: bool) -> bool {
        if !self.writable(x, y, z) || (self.id(x, y, z) == id && self.storage.meta(x, y, z) == meta) {
            return false;
        }
        self.storage.store(x, y, z, id, meta, true);
        self.placed(x, y, z, id);
        if tell {
            self.notify_neighbors(x, y, z, id);
        }
        true
    }

    fn schedule(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32) {
        if !self.area_loaded(x, y, z, 8) {
            return;
        }
        if !self.instant {
            self.storage.schedule(x, y, z, id, delay);
        } else if id != AIR && self.id(x, y, z) == id {
            match id {
                FLOWING_LAVA | FLOWING_WATER => self.flow(x, y, z, id, None),
                SAND | GRAVEL => self.fall(x, y, z, id),
                _ => {}
            }
        }
    }

    /// The block's own reaction to being placed.
    fn placed(&mut self, x: i32, y: i32, z: i32, id: u8) {
        match id {
            FLOWING_LAVA | FLOWING_WATER => {
                self.harden(x, y, z, id);
                if self.id(x, y, z) == id {
                    self.schedule(x, y, z, id, liquid_ticks(id));
                }
            }
            LAVA | WATER => self.harden(x, y, z, id),
            SAND | GRAVEL => self.schedule(x, y, z, id, FALL_TICKS),
            FIRE => {
                if self.id(x, y - 1, z) == OBSIDIAN && portal::try_ignite(self, x, y, z) {
                    return;
                }
                if portal::fire_can_stay(self, x, y, z) {
                    self.schedule(x, y, z, id, FIRE_TICKS);
                } else {
                    self.set(x, y, z, AIR);
                }
            }
            _ => {}
        }
    }

    /// The block's reaction to an edit next to it.
    fn disturbed(&mut self, x: i32, y: i32, z: i32) {
        let id = self.id(x, y, z);
        match id {
            FLOWING_LAVA | FLOWING_WATER => self.harden(x, y, z, id),
            LAVA | WATER => {
                self.harden(x, y, z, id);
                if self.id(x, y, z) == id {
                    self.wake(x, y, z, id);
                }
            }
            SAND | GRAVEL => self.schedule(x, y, z, id, FALL_TICKS),
            FIRE if !portal::fire_can_stay(self, x, y, z) => {
                self.set(x, y, z, AIR);
            }
            PORTAL if !portal::is_supported(self, x, y, z) => {
                self.set(x, y, z, AIR);
            }
            BROWN_MUSHROOM | RED_MUSHROOM if !mushroom_can_stay(self, x, y, z) => {
                self.drop_item(x, y, z, id);
                self.set(x, y, z, AIR);
            }
            _ => {}
        }
    }

    fn drop_item(&mut self, x: i32, y: i32, z: i32, id: u8) {
        let r = self.storage.rand();
        r.next_f32(); // drop chance, always met
        let offset = [0; 3].map(|_| (r.next_f32() * 0.7) as f64 + (1.0f32 - 0.7) as f64 * 0.5);
        self.storage.dropped(x, y, z, id, offset);
    }

    fn fizz(&mut self, x: i32, y: i32, z: i32) {
        let r = self.storage.rand();
        let pitch = 2.6 + (r.next_f32() - r.next_f32()) * 0.8;
        self.storage.fizzed(x, y, z, pitch);
    }

    /// Lava touching water turns to obsidian (source) or cobblestone (close flow).
    fn harden(&mut self, x: i32, y: i32, z: i32, id: u8) {
        if !is_lava(id) || self.id(x, y, z) != id {
            return;
        }
        let wet = is_water(self.id(x, y + 1, z)) || SIDES.iter().any(|&(dx, dz)| is_water(self.id(x + dx, y, z + dz)));
        if !wet {
            return;
        }
        match self.storage.meta(x, y, z) {
            0 => {
                self.set(x, y, z, OBSIDIAN);
            }
            1..=4 => {
                self.set(x, y, z, COBBLESTONE);
            }
            _ => {}
        }
        self.fizz(x, y, z);
    }

    /// Still liquid becomes flowing liquid of the same level.
    fn wake(&mut self, x: i32, y: i32, z: i32, still: u8) {
        let meta = self.storage.meta(x, y, z);
        let flowing = still - 1;
        self.muted = true;
        self.set_with_meta(x, y, z, flowing, meta, false);
        self.schedule(x, y, z, flowing, liquid_ticks(flowing));
        self.muted = false;
    }

    /// Flowing liquid that found its level becomes still.
    fn settle(&mut self, x: i32, y: i32, z: i32, flowing: u8) {
        let meta = self.storage.meta(x, y, z);
        self.set_with_meta(x, y, z, flowing + 1, meta, false);
    }

    /// Level of the same liquid at a position: 0 source, 1..=7 thinner, 8 and up falling.
    fn level(&self, x: i32, y: i32, z: i32, liquid: u8) -> Option<i32> {
        same_liquid(self.id(x, y, z), liquid).then(|| self.storage.meta(x, y, z) as i32)
    }

    fn dams(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.id(x, y, z);
        matches!(id, 63 | 64 | 65 | 71 | 83) || (id != AIR && blocks_movement(id))
    }

    fn can_flow_into(&self, x: i32, y: i32, z: i32, liquid: u8) -> bool {
        let id = self.id(x, y, z);
        !same_liquid(id, liquid) && !is_lava(id) && !self.dams(x, y, z)
    }

    /// One tick of a flowing liquid. `rand` is `None` when the world's generator is to be used.
    fn flow(&mut self, x: i32, y: i32, z: i32, id: u8, rand: Option<&mut JavaRandom>) {
        let step = if is_lava(id) && !self.lava_flows_far { 2 } else { 1 };
        // Every step below runs on the level this tick settles on, which is -1 when the liquid dries up.
        let mut level = self.level(x, y, z, id).unwrap_or(-1);
        if level > 0 {
            let mut sources = 0;
            let mut best = -100;
            for (dx, dz) in SIDES {
                if let Some(l) = self.level(x + dx, y, z + dz, id) {
                    sources += (l == 0) as i32;
                    let l = if l >= 8 { 0 } else { l };
                    if best < 0 || l < best {
                        best = l;
                    }
                }
            }
            let mut next = if best < 0 || best + step >= 8 { -1 } else { best + step };
            if let Some(above) = self.level(x, y + 1, z, id) {
                next = if above >= 8 { above } else { above + 8 };
            }
            if sources >= 2 && is_water(id) {
                let below = self.id(x, y - 1, z);
                if is_solid(below) || (is_water(below) && self.storage.meta(x, y, z) == 0) {
                    next = 0;
                }
            }
            let mut settled = true;
            if is_lava(id) && level < 8 && next < 8 && next > level {
                let r = rand.unwrap_or_else(|| self.storage.rand());
                if r.next_i32_bound(4) != 0 {
                    next = level;
                    settled = false;
                }
            }
            if next != level {
                level = next;
                if level < 0 {
                    self.set(x, y, z, AIR);
                } else {
                    self.storage.store_meta(x, y, z, level as u8);
                    self.notify_neighbors(x, y, z, id);
                    self.schedule(x, y, z, id, liquid_ticks(id));
                    self.notify_neighbors(x, y, z, id);
                }
            } else if settled {
                self.settle(x, y, z, id);
            }
        } else {
            self.settle(x, y, z, id);
        }

        if self.can_flow_into(x, y - 1, z, id) {
            let below = if level >= 8 { level } else { level + 8 };
            self.set_with_meta(x, y - 1, z, id, below as u8, true);
        } else if level == 0 || (level > 0 && self.dams(x, y - 1, z)) {
            self.pick_directions(x, y, z, id);
            let next = if level >= 8 { 1 } else { level + step };
            if next >= 8 {
                return;
            }
            for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
                if self.flow_to[i] {
                    self.spill(x + dx, y, z + dz, id, next as u8);
                }
            }
        }
    }

    fn spill(&mut self, x: i32, y: i32, z: i32, id: u8, level: u8) {
        if !self.can_flow_into(x, y, z, id) {
            return;
        }
        let washed = self.id(x, y, z);
        if washed != AIR {
            if is_lava(id) {
                self.fizz(x, y, z);
            } else {
                self.drop_item(x, y, z, washed);
            }
        }
        self.set_with_meta(x, y, z, id, level, true);
    }

    /// Same liquid as a full source, or a dam: no path goes through it.
    fn closed(&self, x: i32, y: i32, z: i32, id: u8) -> bool {
        self.dams(x, y, z) || self.level(x, y, z, id) == Some(0)
    }

    /// Prefers the directions with the shortest walk to a drop.
    fn pick_directions(&mut self, x: i32, y: i32, z: i32, id: u8) {
        let mut cost = [NO_DROP; 4];
        for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
            let (nx, nz) = (x + dx, z + dz);
            if self.closed(nx, y, nz, id) {
                continue;
            }
            cost[i] = if self.dams(nx, y - 1, nz) { self.walk_to_drop(nx, y, nz, id, 1, i) } else { 0 };
        }
        let least = cost[0].min(cost[1]).min(cost[2]).min(cost[3]);
        self.flow_to = cost.map(|c| c == least);
    }

    fn walk_to_drop(&self, x: i32, y: i32, z: i32, id: u8, depth: i32, came: usize) -> i32 {
        let mut least = NO_DROP;
        for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
            let (nx, nz) = (x + dx, z + dz);
            if i == came ^ 1 || self.closed(nx, y, nz, id) {
                continue;
            }
            if !self.dams(nx, y - 1, nz) {
                return depth;
            }
            if depth < 4 {
                least = least.min(self.walk_to_drop(nx, y, nz, id, depth + 1, i));
            }
        }
        least
    }

    /// Sand or gravel dropping at once, as it does while terrain is generated.
    fn fall(&mut self, x: i32, mut y: i32, z: i32, id: u8) {
        if y < 0 || !self.falls_through(x, y - 1, z) {
            return;
        }
        self.set(x, y, z, AIR);
        while y > 0 && self.falls_through(x, y - 1, z) {
            y -= 1;
        }
        if y > 0 {
            self.set(x, y, z, id);
        }
    }

    fn falls_through(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.id(x, y, z);
        id == AIR || id == FIRE || is_water(id) || is_lava(id)
    }
}

fn liquid_ticks(id: u8) -> i32 {
    if is_lava(id) {
        LAVA_TICKS
    } else {
        WATER_TICKS
    }
}

/// Mushrooms need an opaque block below and light under 13.
pub(super) fn mushroom_can_stay(w: &impl EditSpace, x: i32, y: i32, z: i32) -> bool {
    (0..128).contains(&y) && w.light(x, y, z) < 13 && is_opaque_cube(w.id(x, y - 1, z))
}

impl<S: BlockStorage> EditSpace for Reactor<'_, S> {
    fn id(&self, x: i32, y: i32, z: i32) -> u8 {
        if (0..128).contains(&y) {
            self.storage.id(x, y, z)
        } else {
            AIR
        }
    }

    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool {
        self.storage.chunk_loaded(cx, cz)
    }

    fn light(&self, x: i32, y: i32, z: i32) -> u8 {
        self.storage.light(x, y, z)
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        let changed = self.set_quiet(x, y, z, id);
        if changed {
            self.notify_neighbors(x, y, z, id);
        }
        changed
    }

    fn set_quiet(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        if !self.writable(x, y, z) || self.id(x, y, z) == id {
            return false;
        }
        self.storage.store(x, y, z, id, 0, false);
        self.placed(x, y, z, id);
        true
    }

    fn mute(&mut self, on: bool) {
        self.muted = on;
    }

    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, _id: u8) {
        for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
            if !self.muted {
                self.disturbed(x + dx, y + dy, z + dz);
            }
        }
    }

    fn flow_now(&mut self, x: i32, y: i32, z: i32, id: u8, rand: &mut JavaRandom) {
        self.instant = true;
        self.flow(x, y, z, id, Some(rand));
        self.instant = false;
    }
}
