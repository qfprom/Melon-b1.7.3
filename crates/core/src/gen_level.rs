//! A small world that runs overworld generation exactly like the Beta chunk cache does: chunks are
//! generated on load and populated once their three neighbours exist. It holds the parts of world
//! behaviour that generation can observe: light, block hooks, falling sand and fluid flow.

use crate::java_random::JavaRandom;
use crate::populate::{self, plant_can_stay, props, GenWorld};
use crate::worldgen::OverworldGenerator;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Light removed per block, by ID.
fn opacity(id: u8) -> i32 {
    match id {
        8 | 9 | 79 => 3,
        18 | 30 => 1,
        10 | 11 | 43 | 44 | 53 | 60 | 67 => 255,
        id if props::is_opaque_cube(id) => 255,
        _ => 0,
    }
}

fn emission(id: u8) -> i32 {
    match id {
        10 | 11 | 51 | 89 | 91 | 95 => 15,
        50 => 14,
        62 => 13,
        90 => 11,
        74 | 94 => 9,
        76 => 7,
        39 => 1,
        _ => 0,
    }
}

/// Block array index within a chunk.
fn index(x: i32, y: i32, z: i32) -> usize {
    ((x & 15) << 11 | (z & 15) << 7 | y) as usize
}

fn column(x: i32, z: i32) -> usize {
    ((z & 15) << 4 | (x & 15)) as usize
}

fn nibble(data: &[u8], i: usize) -> u8 {
    data[i >> 1] >> ((i & 1) * 4) & 15
}

fn set_nibble(data: &mut [u8], i: usize, v: u8) {
    let shift = (i & 1) * 4;
    data[i >> 1] = data[i >> 1] & !(15 << shift) | (v & 15) << shift;
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenChunk {
    /// Index `x << 11 | z << 7 | y`. The three nibble arrays use the same index.
    pub blocks: Vec<u8>,
    pub meta: Vec<u8>,
    pub sky: Vec<u8>,
    pub light: Vec<u8>,
    /// Index `z << 4 | x`.
    pub heights: [u8; 256],
    pub populated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenTile {
    /// Slot to (item, count, damage).
    Chest(std::collections::BTreeMap<i32, (i16, i8, i16)>),
    Spawner(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Light {
    Sky,
    Block,
}

/// Queued light recalculation for a box of blocks (inclusive bounds).
#[derive(Debug, Clone)]
struct LightBox {
    kind: Light,
    min: [i32; 3],
    max: [i32; 3],
}

impl LightBox {
    fn volume(min: [i32; 3], max: [i32; 3]) -> i32 {
        (0..3).map(|i| max[i] - min[i]).product()
    }

    /// Grows to cover another box if that box is inside or barely larger.
    fn absorb(&mut self, min: [i32; 3], max: [i32; 3]) -> bool {
        if (0..3).all(|i| min[i] >= self.min[i] && max[i] <= self.max[i]) {
            return true;
        }
        if (0..3).any(|i| min[i] < self.min[i] - 1 || max[i] > self.max[i] + 1) {
            return false;
        }
        let new_min = [0, 1, 2].map(|i| min[i].min(self.min[i]));
        let new_max = [0, 1, 2].map(|i| max[i].max(self.max[i]));
        // Beta compares products of side lengths, not block counts.
        if Self::volume(new_min, new_max) - Self::volume(self.min, self.max) > 2 {
            return false;
        }
        (self.min, self.max) = (new_min, new_max);
        true
    }
}

/// Block tick that generation left for the running world to perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PendingTick {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub id: u8,
    pub delay: i32,
}

/// Beta seeds the world random from the clock. A fixed seed makes our output repeatable.
pub const WORLD_RAND_SEED: i64 = 42;

pub struct GenLevel {
    pub generator: Arc<OverworldGenerator>,
    pub chunks: HashMap<(i32, i32), GenChunk>,
    pub tiles: HashMap<(i32, i32, i32), GenTile>,
    /// In scheduling order, without duplicates.
    pub pending_ticks: Vec<PendingTick>,
    known_ticks: HashSet<PendingTick>,
    /// The world's own random. Beta seeds it from the clock; it only affects nested lava ticks.
    pub world_rand: JavaRandom,
    /// Accesses to chunks that were not loaded. Beta would generate them; it must stay 0.
    pub missing_accesses: Cell<u64>,
    light_queue: Vec<LightBox>,
    instant_fall: bool,
    immediate_ticks: bool,
    /// Set while still liquid turns into flowing liquid. Neighbour updates are dropped meanwhile.
    updates_suppressed: bool,
    /// Last flow directions of water and lava. Beta keeps them per block type, so a nested tick
    /// changes the directions the outer tick is still working through.
    flow_dirs: [[bool; 4]; 2],
}

const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

impl GenLevel {
    pub fn new(seed: i64) -> Self {
        Self {
            generator: Arc::new(OverworldGenerator::new(seed)),
            chunks: HashMap::new(),
            tiles: HashMap::new(),
            pending_ticks: Vec::new(),
            known_ticks: HashSet::new(),
            world_rand: JavaRandom::new(WORLD_RAND_SEED),
            missing_accesses: Cell::new(0),
            light_queue: Vec::new(),
            instant_fall: false,
            immediate_ticks: false,
            updates_suppressed: false,
            flow_dirs: [[false; 4]; 2],
        }
    }

    // ---- Chunk loading -------------------------------------------------------------------------

    /// Generates a chunk if needed, then populates every chunk whose 2x2 square became complete.
    pub fn load_chunk(&mut self, cx: i32, cz: i32) {
        if self.loaded(cx, cz) {
            return;
        }
        let blocks = self.generator.generate_chunk(cx, cz);
        let chunk = self.first_light(cx, cz, blocks);
        self.chunks.insert((cx, cz), chunk);
        for (px, pz) in [(cx, cz), (cx - 1, cz), (cx, cz - 1), (cx - 1, cz - 1)] {
            let complete = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|&(dx, dz)| self.loaded(px + dx, pz + dz));
            if complete && !self.chunks[&(px, pz)].populated {
                self.chunks.get_mut(&(px, pz)).unwrap().populated = true;
                let generator = self.generator.clone();
                populate::populate(&generator, self, px, pz);
            }
        }
    }

    pub fn loaded(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }

    /// Every chunk that shares blocks within `r` of a position is loaded.
    fn area_loaded(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        y + r >= 0
            && y - r < 128
            && ((x - r) >> 4..=(x + r) >> 4).all(|cx| ((z - r) >> 4..=(z + r) >> 4).all(|cz| self.loaded(cx, cz)))
    }

    fn chunk_at(&self, x: i32, z: i32) -> Option<&GenChunk> {
        let c = self.chunks.get(&(x >> 4, z >> 4));
        if c.is_none() {
            self.missing_accesses.set(self.missing_accesses.get() + 1);
        }
        c
    }

    fn chunk_at_mut(&mut self, x: i32, z: i32) -> Option<&mut GenChunk> {
        self.chunks.get_mut(&(x >> 4, z >> 4))
    }

    // ---- Light ---------------------------------------------------------------------------------

    /// Height map and straight-down sky light. The chunk is not in the level yet, so only columns
    /// next to other chunks queue light updates.
    fn first_light(&mut self, cx: i32, cz: i32, blocks: Vec<u8>) -> GenChunk {
        let mut c = GenChunk { blocks, meta: vec![0; 16384], sky: vec![0; 16384], light: vec![0; 16384], heights: [0; 256], populated: false };
        for x in 0..16 {
            for z in 0..16 {
                let base = index(x, 0, z);
                let top = (0..127).rev().find(|&y| opacity(c.blocks[base + y]) != 0);
                c.heights[column(x, z)] = top.map_or(0, |y| y as u8 + 1);
                let mut sky = 15;
                for y in (1..128).rev() {
                    sky -= opacity(c.blocks[base + y]);
                    if sky <= 0 {
                        break;
                    }
                    set_nibble(&mut c.sky, base + y, sky as u8);
                }
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                self.level_neighbours(cx * 16 + x, cz * 16 + z, c.heights[column(x, z)] as i32);
            }
        }
        c
    }

    /// Queues sky light for the height difference between a column and its four neighbours.
    fn level_neighbours(&mut self, x: i32, z: i32, height: i32) {
        for (dx, dz) in SIDES {
            let (nx, nz) = (x + dx, z + dz);
            let other = if self.loaded(nx >> 4, nz >> 4) { self.height(nx, nz) } else { 0 };
            if other != height {
                self.queue_light(Light::Sky, [nx, height.min(other), nz], [nx, height.max(other), nz]);
            }
        }
    }

    fn queue_light(&mut self, kind: Light, min: [i32; 3], max: [i32; 3]) {
        let (mx, mz) = ((min[0] + max[0]) / 2, (min[2] + max[2]) / 2);
        if !self.loaded(mx >> 4, mz >> 4) {
            return;
        }
        for b in self.light_queue.iter_mut().rev().take(5) {
            if b.kind == kind && b.absorb(min, max) {
                return;
            }
        }
        self.light_queue.push(LightBox { kind, min, max });
        if self.light_queue.len() > 1_000_000 {
            self.light_queue.clear();
        }
    }

    /// Processes queued light until none is left, newest first.
    pub fn drain_light(&mut self) {
        while let Some(b) = self.light_queue.pop() {
            self.relight_box(b);
        }
    }

    fn relight_box(&mut self, b: LightBox) {
        let size: i32 = (0..3).map(|i| b.max[i] - b.min[i] + 1).product();
        if size > 32768 {
            return;
        }
        let (y0, y1) = (b.min[1].max(0), b.max[1].min(127));
        for x in b.min[0]..=b.max[0] {
            for z in b.min[2]..=b.max[2] {
                if !self.area_loaded(x, 0, z, 1) {
                    continue;
                }
                for y in y0..=y1 {
                    let old = self.light(b.kind, x, y, z);
                    let id = self.id(x, y, z);
                    let loss = opacity(id).max(1);
                    let source = match b.kind {
                        Light::Sky if self.can_see_sky(x, y, z) => 15,
                        Light::Sky => 0,
                        Light::Block => emission(id),
                    };
                    let new = if loss >= 15 && source == 0 {
                        0
                    } else {
                        let brightest = [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)]
                            .iter()
                            .map(|&(dx, dy, dz)| self.light(b.kind, x + dx, y + dy, z + dz))
                            .max()
                            .unwrap();
                        (brightest - loss).max(0).max(source)
                    };
                    if new == old {
                        continue;
                    }
                    self.set_light(b.kind, x, y, z, new as u8);
                    let spread = (new - 1).max(0);
                    self.offer_light(b.kind, x - 1, y, z, spread);
                    self.offer_light(b.kind, x, y - 1, z, spread);
                    self.offer_light(b.kind, x, y, z - 1, spread);
                    // Cells further along in this box are visited anyway.
                    if x + 1 >= b.max[0] {
                        self.offer_light(b.kind, x + 1, y, z, spread);
                    }
                    if y + 1 >= y1 {
                        self.offer_light(b.kind, x, y + 1, z, spread);
                    }
                    if z + 1 >= b.max[2] {
                        self.offer_light(b.kind, x, y, z + 1, spread);
                    }
                }
            }
        }
    }

    /// Takes the ticks scheduled so far.
    pub fn take_pending_ticks(&mut self) -> Vec<PendingTick> {
        self.known_ticks.clear();
        std::mem::take(&mut self.pending_ticks)
    }

    /// Queues a cell whose light differs from what a neighbour now gives it.
    fn offer_light(&mut self, kind: Light, x: i32, y: i32, z: i32, level: i32) {
        if !(0..128).contains(&y) || !self.loaded(x >> 4, z >> 4) {
            return;
        }
        let expected = match kind {
            Light::Sky if self.can_see_sky(x, y, z) => 15,
            Light::Sky => level,
            Light::Block => level.max(emission(self.id(x, y, z))),
        };
        if self.light(kind, x, y, z) != expected {
            self.queue_light(kind, [x, y, z], [x, y, z]);
        }
    }

    fn light(&self, kind: Light, x: i32, y: i32, z: i32) -> i32 {
        let Some(c) = self.chunks.get(&(x >> 4, z >> 4)) else { return 0 };
        let data = if kind == Light::Sky { &c.sky } else { &c.light };
        nibble(data, index(x, y.clamp(0, 127), z)) as i32
    }

    fn set_light(&mut self, kind: Light, x: i32, y: i32, z: i32, v: u8) {
        if let Some(c) = self.chunk_at_mut(x, z) {
            let data = if kind == Light::Sky { &mut c.sky } else { &mut c.light };
            set_nibble(data, index(x, y, z), v);
        }
    }

    /// Updates the height map and sky light of a column after its block at `y - 1` or `y` changed.
    fn relight_column(&mut self, x: i32, y: i32, z: i32) {
        let c = self.chunks.get_mut(&(x >> 4, z >> 4)).unwrap();
        let base = index(x, 0, z);
        let old = c.heights[column(x, z)] as i32;
        let clear = |c: &GenChunk, y: i32| opacity(c.blocks[base + y as usize]) == 0;
        let mut top = old.max(y);
        while top > 0 && clear(c, top - 1) {
            top -= 1;
        }
        if top == old {
            return;
        }
        c.heights[column(x, z)] = top as u8;
        for y in top.min(old)..top.max(old) {
            set_nibble(&mut c.sky, base + y as usize, if top < old { 15 } else { 0 });
        }
        let mut level = 15;
        let mut bottom = top;
        while bottom > 0 && level > 0 {
            bottom -= 1;
            level = (level - opacity(c.blocks[base + bottom as usize]).max(1)).max(0);
            set_nibble(&mut c.sky, base + bottom as usize, level as u8);
        }
        while bottom > 0 && clear(c, bottom - 1) {
            bottom -= 1;
        }
        if top > old {
            self.queue_light(Light::Sky, [x, old, z], [x, top, z]);
        }
        if bottom != top {
            self.queue_light(Light::Sky, [x - 1, bottom, z - 1], [x + 1, top, z + 1]);
        }
    }

    // ---- Block changes -------------------------------------------------------------------------

    fn set_meta(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        if (0..128).contains(&y) {
            if let Some(c) = self.chunk_at_mut(x, z) {
                set_nibble(&mut c.meta, index(x, y, z), meta);
            }
        }
    }

    fn notify_neighbours(&mut self, x: i32, y: i32, z: i32) {
        for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
            if !self.updates_suppressed {
                self.on_neighbour_change(x + dx, y + dy, z + dz);
            }
        }
    }

    fn on_removed(&mut self, id: u8, x: i32, y: i32, z: i32) {
        // Leaves near a lost log or leaf are marked for a decay check.
        let reach = match id {
            17 => 4,
            18 => 1,
            52 | 54 => {
                self.tiles.remove(&(x, y, z));
                return;
            }
            _ => return,
        };
        if !self.area_loaded(x, y, z, reach + 1) {
            return;
        }
        for lx in x - reach..=x + reach {
            for ly in y - reach..=y + reach {
                for lz in z - reach..=z + reach {
                    if self.id(lx, ly, lz) == 18 {
                        self.set_meta(lx, ly, lz, self.meta(lx, ly, lz) | 8);
                    }
                }
            }
        }
    }

    fn on_added(&mut self, id: u8, x: i32, y: i32, z: i32) {
        match id {
            8..=11 => {
                self.harden_lava(id, x, y, z);
                if matches!(id, 8 | 10) && self.id(x, y, z) == id {
                    self.schedule(id, x, y, z);
                }
            }
            12 | 13 => self.schedule(id, x, y, z),
            52 => {
                self.tiles.insert((x, y, z), GenTile::Spawner("Pig"));
            }
            54 => {
                self.tiles.insert((x, y, z), GenTile::Chest(Default::default()));
            }
            _ => {}
        }
    }

    fn on_neighbour_change(&mut self, x: i32, y: i32, z: i32) {
        let id = self.id(x, y, z);
        match id {
            8 | 10 => self.harden_lava(id, x, y, z),
            9 | 11 => {
                self.harden_lava(id, x, y, z);
                if self.id(x, y, z) == id {
                    let meta = self.meta(x, y, z);
                    self.updates_suppressed = true;
                    self.set_block_raw(x, y, z, id - 1, meta);
                    self.schedule(id - 1, x, y, z);
                    self.updates_suppressed = false;
                }
            }
            12 | 13 => self.schedule(id, x, y, z),
            78 => {
                // Snow needs a full solid cube below. Leaves fail with fancy graphics, the default.
                let below = self.id(x, y - 1, z);
                if below == 18 || !(props::is_opaque_cube(below) || below == 43) {
                    self.place_notify(x, y, z, 0);
                }
            }
            _ if !plant_can_stay(self, id, x, y, z) => {
                self.count_drop(id);
                self.place_notify(x, y, z, 0);
            }
            _ => {}
        }
    }

    /// Consumes the world random draws that dropping a block as an item takes.
    fn count_drop(&mut self, id: u8) {
        let r = &mut self.world_rand;
        let drops = match id {
            78 => return,
            31 => {
                r.next_f32();
                r.next_i32_bound(8) == 0
            }
            32 => {
                r.next_f32();
                false
            }
            _ => {
                r.next_f32();
                true
            }
        };
        if drops {
            (0..3).for_each(|_| {
                r.next_f32();
            });
        }
    }

    fn schedule(&mut self, id: u8, x: i32, y: i32, z: i32) {
        if !self.area_loaded(x, y, z, 8) {
            return;
        }
        if self.immediate_ticks {
            if self.id(x, y, z) == id {
                self.tick(id, x, y, z, None);
            }
            return;
        }
        let delay = match id {
            8 | 9 => 5,
            10 | 11 => 30,
            _ => 3,
        };
        let tick = PendingTick { x, y, z, id, delay };
        if self.known_ticks.insert(tick) {
            self.pending_ticks.push(tick);
        }
    }

    // ---- Falling sand and fluids ---------------------------------------------------------------

    /// `rand` is the caller's random for a spring's first tick; `None` uses the world's.
    fn tick(&mut self, id: u8, x: i32, y: i32, z: i32, rand: Option<&mut JavaRandom>) {
        match id {
            8 | 10 => self.flow(id, x, y, z, rand),
            12 | 13 => self.fall(id, x, y, z),
            _ => {}
        }
    }

    fn fall(&mut self, id: u8, x: i32, mut y: i32, z: i32) {
        assert!(self.instant_fall, "falling block entities belong to the running world");
        let open = |l: &Self, y: i32| matches!(l.id(x, y, z), 0 | 8..=11 | 51);
        if y < 0 || !open(self, y - 1) {
            return;
        }
        self.place_notify(x, y, z, 0);
        while y > 0 && open(self, y - 1) {
            y -= 1;
        }
        if y > 0 {
            self.place_notify(x, y, z, id);
        }
    }

    /// Lava that touches water becomes obsidian (source) or cobblestone (fast flow).
    fn harden_lava(&mut self, id: u8, x: i32, y: i32, z: i32) {
        if !props::is_lava(id) || self.id(x, y, z) != id {
            return;
        }
        let touches = [(0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0), (0, 1, 0)];
        if !touches.iter().any(|&(dx, dy, dz)| props::is_water(self.id(x + dx, y + dy, z + dz))) {
            return;
        }
        match self.meta(x, y, z) {
            0 => self.place_notify(x, y, z, 49),
            1..=4 => self.place_notify(x, y, z, 4),
            _ => {}
        }
        self.fizz();
    }

    /// The fizz sound draws its pitch from the world random.
    fn fizz(&mut self) {
        self.world_rand.next_f32();
        self.world_rand.next_f32();
    }

    fn id(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.chunk_at(x, z).map_or(0, |c| c.blocks[index(x, y, z)])
    }

    fn meta(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.chunk_at(x, z).map_or(0, |c| nibble(&c.meta, index(x, y, z)))
    }

    /// Fluid level of the same liquid as `id`: 0 is a source, 8 and up is falling, -1 is none.
    fn fluid_level(&self, id: u8, x: i32, y: i32, z: i32) -> i32 {
        if same_liquid(id, self.id(x, y, z)) {
            self.meta(x, y, z) as i32
        } else {
            -1
        }
    }

    fn blocks_flow(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.id(x, y, z);
        matches!(id, 63 | 64 | 65 | 71 | 83) || props::is_solid(id)
    }

    fn can_flow_into(&self, id: u8, x: i32, y: i32, z: i32) -> bool {
        let there = self.id(x, y, z);
        !same_liquid(id, there) && !props::is_lava(there) && !self.blocks_flow(x, y, z)
    }

    fn settle(&mut self, id: u8, x: i32, y: i32, z: i32) {
        let meta = self.meta(x, y, z);
        self.set_block_raw(x, y, z, id + 1, meta);
    }

    fn flow(&mut self, id: u8, x: i32, y: i32, z: i32, rand: Option<&mut JavaRandom>) {
        let water = id == 8;
        let mut level = self.fluid_level(id, x, y, z);
        let loss = if water { 1 } else { 2 };
        if level > 0 {
            let mut settles = true;
            let mut sources = 0;
            let mut strongest = -100;
            for (dx, dz) in SIDES {
                let l = self.fluid_level(id, x + dx, y, z + dz);
                if l < 0 {
                    continue;
                }
                sources += (l == 0) as i32;
                let l = if l >= 8 { 0 } else { l };
                strongest = if strongest < 0 { l } else { strongest.min(l) };
            }
            let mut next = strongest + loss;
            if next >= 8 || strongest < 0 {
                next = -1;
            }
            let above = self.fluid_level(id, x, y + 1, z);
            if above >= 0 {
                next = if above >= 8 { above } else { above + 8 };
            }
            if sources >= 2 && water {
                let below = self.id(x, y - 1, z);
                if props::is_solid(below) || same_liquid(id, below) && self.meta(x, y, z) == 0 {
                    next = 0;
                }
            }
            if !water && level < 8 && next < 8 && next > level {
                // Lava retreats slowly.
                let draw = match rand {
                    Some(r) => r.next_i32_bound(4),
                    None => self.world_rand.next_i32_bound(4),
                };
                if draw != 0 {
                    next = level;
                    settles = false;
                }
            }
            if next != level {
                level = next;
                if level < 0 {
                    self.place_notify(x, y, z, 0);
                } else {
                    self.set_meta(x, y, z, level as u8);
                    self.notify_neighbours(x, y, z);
                    self.schedule(id, x, y, z);
                    self.notify_neighbours(x, y, z);
                }
            } else if settles {
                self.settle(id, x, y, z);
            }
        } else {
            self.settle(id, x, y, z);
        }

        if self.can_flow_into(id, x, y - 1, z) {
            // Beta also does this when the liquid just dried up, which leaves a level of 7 below.
            let falling = if level >= 8 { level } else { level + 8 };
            self.set_block_notify(x, y - 1, z, id, falling as u8);
        } else if level == 0 || level > 0 && self.blocks_flow(x, y - 1, z) {
            let kind = !water as usize;
            self.flow_dirs[kind] = self.best_directions(id, x, y, z);
            let next = if level >= 8 { 1 } else { level + loss };
            if next >= 8 {
                return;
            }
            for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
                if self.flow_dirs[kind][i] {
                    self.flow_into(id, x + dx, y, z + dz, next as u8);
                }
            }
        }
    }

    fn flow_into(&mut self, id: u8, x: i32, y: i32, z: i32, level: u8) {
        if !self.can_flow_into(id, x, y, z) {
            return;
        }
        let there = self.id(x, y, z);
        if there > 0 {
            if id == 10 {
                self.fizz();
            } else {
                self.count_drop(there);
            }
        }
        self.set_block_notify(x, y, z, id, level);
    }

    /// Cell that liquid at (x, y, z) could pass through sideways.
    fn passable(&self, id: u8, x: i32, y: i32, z: i32) -> bool {
        !self.blocks_flow(x, y, z) && self.fluid_level(id, x, y, z) != 0
    }

    /// Directions with the shortest way to a drop, looking up to four blocks ahead.
    fn best_directions(&self, id: u8, x: i32, y: i32, z: i32) -> [bool; 4] {
        let mut cost = [1000; 4];
        for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
            let (nx, nz) = (x + dx, z + dz);
            if self.passable(id, nx, y, nz) {
                cost[i] = if self.blocks_flow(nx, y - 1, nz) { self.drop_distance(id, nx, y, nz, 1, i) } else { 0 };
            }
        }
        let best = *cost.iter().min().unwrap();
        cost.map(|c| c == best)
    }

    fn drop_distance(&self, id: u8, x: i32, y: i32, z: i32, depth: i32, came: usize) -> i32 {
        let mut best = 1000;
        for (i, (dx, dz)) in SIDES.into_iter().enumerate() {
            let (nx, nz) = (x + dx, z + dz);
            // `i ^ 1` is the direction opposite to `i`.
            if i ^ 1 == came || !self.passable(id, nx, y, nz) {
                continue;
            }
            if !self.blocks_flow(nx, y - 1, nz) {
                return depth;
            }
            if depth < 4 {
                best = best.min(self.drop_distance(id, nx, y, nz, depth + 1, i));
            }
        }
        best
    }
}

fn same_liquid(a: u8, b: u8) -> bool {
    props::is_water(a) && props::is_water(b) || props::is_lava(a) && props::is_lava(b)
}

impl GenWorld for GenLevel {
    fn block_id(&mut self, x: i32, y: i32, z: i32) -> u8 {
        self.id(x, y, z)
    }

    fn block_meta(&mut self, x: i32, y: i32, z: i32) -> u8 {
        self.meta(x, y, z)
    }

    fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        if !(0..128).contains(&y) || self.chunk_at(x, z).is_none() {
            return false;
        }
        let old = self.block_id(x, y, z);
        if old == id && self.block_meta(x, y, z) == meta {
            return false;
        }
        let height = self.height(x, z);
        self.chunk_at_mut(x, z).unwrap().blocks[index(x, y, z)] = id;
        if old != 0 {
            self.on_removed(old, x, y, z);
        }
        self.set_meta(x, y, z, meta);
        if opacity(id) != 0 {
            if y >= height {
                self.relight_column(x, y + 1, z);
            }
        } else if y == height - 1 {
            self.relight_column(x, y, z);
        }
        self.queue_light(Light::Sky, [x, y, z], [x, y, z]);
        self.queue_light(Light::Block, [x, y, z], [x, y, z]);
        self.level_neighbours(x, z, self.height(x, z));
        self.set_meta(x, y, z, meta);
        if id != 0 {
            self.on_added(id, x, y, z);
        }
        true
    }

    fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        let changed = self.set_block_raw(x, y, z, id, meta);
        if changed {
            self.notify_neighbours(x, y, z);
        }
        changed
    }

    fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 {
        self.light(Light::Sky, x, y, z) as u8
    }

    fn full_light(&mut self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return 0;
        }
        self.light(Light::Sky, x, y, z).max(self.light(Light::Block, x, y, z)) as u8
    }

    fn can_see_sky(&mut self, x: i32, y: i32, z: i32) -> bool {
        y >= 0 && y >= self.height(x, z)
    }

    fn height(&self, x: i32, z: i32) -> i32 {
        self.chunk_at(x, z).map_or(0, |c| c.heights[column(x, z)] as i32)
    }

    fn set_instant_fall(&mut self, on: bool) {
        self.instant_fall = on;
    }

    fn tick_immediately(&mut self, id: u8, x: i32, y: i32, z: i32, rand: &mut JavaRandom) {
        self.immediate_ticks = true;
        self.tick(id, x, y, z, Some(rand));
        self.immediate_ticks = false;
    }

    fn set_chest_slot(&mut self, x: i32, y: i32, z: i32, slot: i32, item: i16, count: i8, damage: i16) {
        if let Some(GenTile::Chest(slots)) = self.tiles.get_mut(&(x, y, z)) {
            slots.insert(slot, (item, count, damage));
        }
    }

    fn set_spawner_mob(&mut self, x: i32, y: i32, z: i32, mob: &'static str) {
        self.tiles.insert((x, y, z), GenTile::Spawner(mob));
    }
}

/// A finished overworld chunk: everything that population writes into it is done.
///
/// SWARM-STUB: this keeps one level per thread for callers that still ask for single chunks, and
/// drops scheduled ticks and tile contents. Features that cross chunk borders depend on load order,
/// so the live world should call `generate_chunk` and `populate` itself, in `load_chunk`'s order.
pub fn finished_chunk(seed: i64, cx: i32, cz: i32) -> GenChunk {
    /// About 80 KB each. Starting over costs time and can change features at old borders.
    const MAX_CHUNKS: usize = 2048;
    thread_local! {
        static LEVEL: RefCell<Option<GenLevel>> = const { RefCell::new(None) };
    }
    LEVEL.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_none_or(|l| l.generator.seed != seed || l.chunks.len() > MAX_CHUNKS) {
            *slot = Some(GenLevel::new(seed));
        }
        let level = slot.as_mut().unwrap();
        level.world_rand = JavaRandom::new(WORLD_RAND_SEED);
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                level.load_chunk(x, z);
                level.drain_light();
            }
        }
        level.take_pending_ticks();
        level.chunks[&(cx, cz)].clone()
    })
}
