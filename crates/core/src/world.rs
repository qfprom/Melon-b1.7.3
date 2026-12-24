//! The simulated world: chunks, blocks, light, scheduled ticks, entities and time.
//!
//! Every rule that changes a block goes through [`World::set_block_raw`] or one of the `notify`
//! variants, so heights, light, block callbacks and redraw events cannot get out of step.

use crate::dimension::{evaporate_pitch, Dimension, EVAPORATE_VOLUME};
use crate::entity::{unseeded, Entity};
use crate::item::MapStore;
use crate::events::Event;
use crate::java_random::JavaRandom;
use crate::lighting::LightQueue;
use crate::weather::{Bolt, Weather};
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::{Arc, LazyLock};

mod chunk;
mod coord_set;
mod entities;
mod provider;
mod reactions;
pub mod tables;
mod ticks;
mod tiles;
mod trace;

pub use tiles::TileEntities;

pub use chunk::*;
pub use coord_set::{chunk_key, ChunkCoordSet};
use entities::distance_sq;
pub use provider::*;
pub use ticks::{ScheduledTick, TickQueue};
pub use trace::{clip_box, RayHit};

/// Multiply-mix hasher for chunk coordinates. Block access goes through this map all the time.
#[derive(Default, Clone, Copy)]
pub struct CoordHasher(u64);

impl Hasher for CoordHasher {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 32) }
    fn write(&mut self, bytes: &[u8]) { for b in bytes { self.write_i32(*b as i32); } }
    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(29) ^ v as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_u8(&mut self, v: u8) { self.write_i32(v as i32); }
}

pub type CoordBuild = BuildHasherDefault<CoordHasher>;
pub type ChunkMap = HashMap<(i32, i32), Chunk, CoordBuild>;

/// A callback the world makes to the block in a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockCall {
    Placed,
    Removed,
    /// A neighbour changed and is now this block ID.
    Neighbor(u8),
    Tick,
}

/// `(world, call, x, y, z, id)`
pub type BlockHook = Arc<dyn Fn(&mut World, BlockCall, i32, i32, i32, u8) + Send + Sync>;

pub struct World {
    pub chunks: ChunkMap,
    /// The shared world random. Block ticks, spawning and weather all draw from it, in tick order.
    pub rand: JavaRandom,
    pub seed: i64,
    /// Dimension ID as in saves and packets. [`World::rules`] says what it means for the world.
    pub dimension: i32,
    /// Total ticks since the world was made. Time of day is this modulo 24000.
    pub time: i64,
    /// Spawn point in block coordinates.
    pub spawn: (i32, i32, i32),
    pub entities: Vec<Entity>,
    // SWARM-STUB: added by agent 5 for agent 2 to take over.
    /// Players who died and vanished but have not respawned: Beta still finds them as the closest player.
    /// Also whoever left while something they shot is still around: they still get the blame.
    pub departed: Vec<Entity>,
    /// Lightning bolts. They tick before `entities`.
    pub bolts: Vec<Bolt>,
    /// Includes the blocks pistons are moving.
    pub tile_entities: TileEntities,
    pub events: Vec<Event>,
    pub weather: Weather,
    /// True on a client joined to a server: no block callbacks, no ticks, the server decides.
    pub remote: bool,
    /// Run scheduled ticks at once instead of queueing them (used while populating chunks).
    pub immediate_ticks: bool,
    /// Suppresses neighbour notifications while a block edits several cells.
    pub editing_blocks: bool,
    pub difficulty: u8,
    pub spawn_hostile: bool,
    pub spawn_peaceful: bool,
    /// 0 in full day to 11 at night: taken off sky light for gameplay light checks.
    pub sky_darkening: i32,
    /// State of the generator that picks cells for random ticks.
    pub tick_seed: i32,
    /// Ticks until the next cave noise may play.
    pub cave_sound_wait: i32,
    /// The random all items share.
    pub item_rand: JavaRandom,
    pub maps: MapStore,
    pub generator: Option<Arc<dyn Generator>>,
    pub store: Option<Box<dyn ChunkStore>>,
    // SWARM-STUB: these two serve the client of a server.
    /// With `remote`: blocks that were changed here and not by the server, with what was there before. The
    /// connection takes them back unless the server confirms them.
    pub guesses: Vec<((i32, i32, i32), (u8, u8))>,
    /// With `remote`: entities that left in their tick. The server may still have them.
    pub left: Vec<Entity>,
    /// For harnesses and tests: when set, gets the callbacks the world makes instead of the blocks.
    pub block_hook: Option<BlockHook>,
    pub(crate) light: LightQueue,
    ticks: TickQueue,
    tick_area: ChunkCoordSet,
    pub(crate) spawner: crate::entity::spawner::NaturalSpawner,
    next_entity_id: i32,
    next_chunk: u32,
    /// Entity ID to position in `entities`. Only a hint: checked on use.
    entity_index: HashMap<i32, usize>,
    /// Entity ID to the chunk section that lists it.
    entity_home: HashMap<i32, (i32, i32, i32)>,
    /// Where shared reads found no chunk although Beta would have made one. See [`World::reach`].
    missed: Cell<(u32, (i32, i32))>,
    first_missed: Cell<Option<(i32, i32)>>,
}

impl Default for World {
    fn default() -> Self { Self::new() }
}

/// Beta refuses block access beyond this distance from the origin.
const EDGE: i32 = 32_000_000;

/// Is this cell inside the playable area?
fn in_bounds(x: i32, y: i32, z: i32) -> bool {
    (0..128).contains(&y) && (-EDGE..EDGE).contains(&x) && (-EDGE..=EDGE).contains(&z)
}

fn split(x: i32, z: i32) -> ((i32, i32), usize, usize) {
    ((x >> 4, z >> 4), (x & 15) as usize, (z & 15) as usize)
}

impl World {
    pub fn new() -> Self { Self::with_seed(0) }

    /// An empty overworld. Its randoms derive from the world seed, which makes tests repeatable. Real play
    /// calls [`World::seed_from_clock`].
    pub fn with_seed(seed: i64) -> Self {
        let mut rand = JavaRandom::new(seed);
        let tick_seed = rand.next_i32();
        let cave_sound_wait = rand.next_i32_bound(12_000);
        Self {
            chunks: ChunkMap::default(), rand, seed, dimension: 0, time: 0, spawn: (0, 64, 0),
            entities: Vec::new(), departed: Vec::new(), bolts: Vec::new(), tile_entities: TileEntities::default(), events: Vec::new(),
            weather: Weather::default(), remote: false, immediate_ticks: false, editing_blocks: false,
            difficulty: 2, spawn_hostile: true, spawn_peaceful: true, sky_darkening: 0, tick_seed, cave_sound_wait,
            item_rand: JavaRandom::new(seed ^ 0x17E3), maps: MapStore::default(),
            generator: None, store: None, guesses: Vec::new(), left: Vec::new(), block_hook: None, light: LightQueue::default(),
            ticks: TickQueue::default(), tick_area: ChunkCoordSet::new(), spawner: Default::default(), next_entity_id: 1, next_chunk: 0,
            entity_index: HashMap::new(), entity_home: HashMap::new(), missed: Cell::default(), first_missed: Cell::default(),
        }
    }

    /// Start the world's randoms from the clock, as Beta does whenever it makes a world object: on opening a
    /// save and on every change of dimension. Without this each load would replay the same events.
    pub fn seed_from_clock(&mut self) {
        self.tick_seed = unseeded::new_random().next_i32();
        self.rand = unseeded::new_random();
        self.cave_sound_wait = self.rand.next_i32_bound(12_000);
    }

    /// A world that makes its own terrain. Chunks appear as they are asked for.
    pub fn with_generator(seed: i64, generator: Arc<dyn Generator>) -> Self {
        Self { generator: Some(generator), ..Self::with_seed(seed) }
    }

    /// What is special about this dimension: sky, sun, brightness, water, beds.
    pub fn rules(&self) -> Dimension { Dimension::from_id(self.dimension).unwrap_or(Dimension::Overworld) }

    /// False in the Nether: no sky light, no weather.
    pub fn has_sky(&self) -> bool { self.rules().has_sky_light() }

    /// Another dimension of the same save: same seed, clock, weather and spawn point, nothing loaded.
    pub fn sibling(&self, dimension: Dimension, generator: Arc<dyn Generator>, store: Option<Box<dyn ChunkStore>>) -> Self {
        let mut world = Self::with_generator(self.seed, generator);
        world.seed_from_clock();
        (world.store, world.spawn, world.difficulty) = (store, self.spawn, self.difficulty);
        world.dimension = dimension.id();
        world.follow_clock(self);
        world
    }

    /// Take over time, weather and the count of entities from the dimension the player comes from. All
    /// dimensions share them.
    pub fn follow_clock(&mut self, from: &World) {
        self.next_entity_id = self.next_entity_id.max(from.next_entity_id);
        self.time = from.time;
        self.weather = Weather::default();
        let (now, then) = (&mut self.weather, &from.weather);
        (now.raining, now.rain_time, now.thundering, now.thunder_time) = (then.raining, then.rain_time, then.thundering, then.thunder_time);
        self.weather.resume();
        self.refresh_sky_darkening();
    }

    pub fn set_dimension(&mut self, dimension: i32) {
        self.dimension = dimension;
        self.refresh_sky_darkening();
    }

    // --- reading blocks ---

    /// Make sure the chunk of a column is there. Beta makes a missing chunk whenever a block in it is read or
    /// changed, wherever that is. Changing does so here too, but reading borrows the world and cannot, so code
    /// that may read past the loaded area calls this first.
    pub fn reach(&mut self, x: i32, z: i32) {
        if in_bounds(x, 0, z) && !self.remote { self.load_chunk(x >> 4, z >> 4); }
    }

    /// How many reads found no chunk that [`World::reach`] should have made, and where the last one was.
    pub fn missed_reads(&self) -> (u32, (i32, i32)) { self.missed.get() }

    /// Work something out from the world, making the chunks it looks at as Beta does. `f` must only look: it
    /// starts again after a chunk was missing.
    pub fn look<R>(&mut self, f: impl Fn(&World) -> R) -> R {
        let before = self.missed.get();
        loop {
            self.missed.set((0, before.1));
            self.first_missed.set(None);
            let found = f(self);
            let missing = self.first_missed.take();
            if let Some((cx, cz)) = missing.filter(|_| !self.remote) {
                self.missed.set(before);
                self.load_chunk(cx, cz);
                if self.has_chunk(cx, cz) { continue; }
            }
            self.missed.set(before);
            return found;
        }
    }

    /// The chunk for a read that would make it in Beta.
    fn chunk_read(&self, at: (i32, i32)) -> Option<&Chunk> {
        let chunk = self.chunks.get(&at);
        if chunk.is_none() && self.generator.is_some() {
            self.missed.set((self.missed.get().0 + 1, at));
            if self.first_missed.get().is_none() { self.first_missed.set(Some(at)); }
        }
        chunk
    }

    /// Block ID, or 0 outside the world or in a chunk that is not loaded.
    pub fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, y, z) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunk_read(key).map_or(0, |c| c.blocks[cell(lx, y as usize, lz)])
    }

    pub fn block_meta(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, y, z) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunk_read(key).map_or(0, |c| c.data.get(lx, y as usize, lz))
    }

    pub fn is_air(&self, x: i32, y: i32, z: i32) -> bool { self.block_id(x, y, z) == 0 }

    /// Is the block's chunk loaded and `y` inside the world?
    pub fn is_loaded(&self, x: i32, y: i32, z: i32) -> bool {
        (0..128).contains(&y) && self.counts_as_loaded(x >> 4, z >> 4)
    }

    /// In a server's world every chunk counts as loaded, as in Beta. One that is not there reads as air.
    pub fn counts_as_loaded(&self, cx: i32, cz: i32) -> bool { self.remote || self.has_chunk(cx, cz) }

    /// Are all chunks touching this inclusive block box loaded?
    pub fn area_loaded(&self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> bool {
        if y1 < 0 || y0 >= 128 { return false; }
        self.remote || (x0 >> 4..=x1 >> 4).all(|cx| (z0 >> 4..=z1 >> 4).all(|cz| self.has_chunk(cx, cz)))
    }

    /// The y above the highest light-dimming block of a column; 0 if its chunk is not loaded.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        if !in_bounds(x, 0, z) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.height_map[lz << 4 | lx] as i32)
    }

    pub fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        self.chunk_read((x >> 4, z >> 4));
        y >= self.height(x, z)
    }

    /// Full cube of an opaque material: conducts power, carries torches, suffocates.
    pub fn is_normal_cube(&self, x: i32, y: i32, z: i32) -> bool { tables::is_normal_cube(self.block_id(x, y, z)) }

    // --- changing blocks ---

    /// Store a block and metadata: heights, light and the placed/removed callbacks run, but the
    /// neighbours are not told. Returns false when nothing changed.
    pub fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        self.reach(x, z);
        let before = (self.block_id(x, y, z), self.block_meta(x, y, z));
        if before == (id, meta) { return false; }
        // On a joined client the old block is not told, but the new one is.
        let stored = self.store_block(x, y, z, id, meta, !self.remote, true, self.has_sky());
        self.guess(stored, (x, y, z), before)
    }

    /// Like [`set_block_raw`](Self::set_block_raw) with metadata 0, except that a cell already
    /// holding this ID is left alone, metadata included.
    pub fn set_block_id(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        self.reach(x, z);
        let before = (self.block_id(x, y, z), self.block_meta(x, y, z));
        if before.0 == id { return false; }
        // The two Beta setters disagree on who is told on a joined client, and on whether heights
        // are kept up to date without a sky.
        let stored = self.store_block(x, y, z, id, 0, true, !self.remote, true);
        self.guess(stored, (x, y, z), before)
    }

    /// Note a change that the server has not confirmed. Passes `stored` on.
    fn guess(&mut self, stored: bool, at: (i32, i32, i32), before: (u8, u8)) -> bool {
        if stored && self.remote { self.guesses.push((at, before)); }
        stored
    }

    #[allow(clippy::too_many_arguments)]
    fn store_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8, tell_old: bool, tell_new: bool, heights: bool) -> bool {
        if !in_bounds(x, y, z) { return false; }
        let height = self.height(x, z);
        let (key, lx, lz) = split(x, z);
        let Some(c) = self.chunks.get_mut(&key) else { return false; };
        let i = cell(lx, y as usize, lz);
        let old = std::mem::replace(&mut c.blocks[i], id);
        c.modified = true;
        if old != 0 && tell_old { self.call_block(BlockCall::Removed, x, y, z, old); }
        self.store_meta(x, y, z, meta);
        self.relight_after_edit(x, y, z, id, heights.then_some(height));
        self.store_meta(x, y, z, meta);
        if id != 0 && tell_new { self.call_block(BlockCall::Placed, x, y, z, id); }
        true
    }

    /// Run a block callback, or hand it to the hook if one is set.
    fn call_block(&mut self, call: BlockCall, x: i32, y: i32, z: i32, id: u8) {
        if let Some(hook) = self.block_hook.clone() { return hook(self, call, x, y, z, id); }
        match call {
            BlockCall::Placed => crate::block::on_placed(self, x, y, z, id),
            BlockCall::Removed => crate::block::on_removed(self, x, y, z, id),
            BlockCall::Neighbor(from) => crate::block::on_neighbor_change(self, x, y, z, id, from),
            BlockCall::Tick => crate::block::update_tick(self, x, y, z, id),
        }
    }

    /// [`set_block_raw`](Self::set_block_raw), then redraw and tell the six neighbours.
    pub fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        let changed = self.set_block_raw(x, y, z, id, meta);
        if changed { self.block_changed(x, y, z, id); }
        changed
    }

    /// [`set_block_id`](Self::set_block_id), then redraw and tell the six neighbours.
    pub fn set_block_id_notify(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        let changed = self.set_block_id(x, y, z, id);
        if changed { self.block_changed(x, y, z, id); }
        changed
    }

    fn block_changed(&mut self, x: i32, y: i32, z: i32, id: u8) {
        self.mark_block_changed(x, y, z);
        self.notify_neighbors(x, y, z, id);
    }

    /// Ask for this block to be drawn (and sent) again.
    pub fn mark_block_changed(&mut self, x: i32, y: i32, z: i32) { self.events.push(Event::BlockChanged { x, y, z }); }

    /// Change metadata only, without any callback or notification. Returns false if there is no such
    /// cell.
    pub fn set_meta_raw(&mut self, x: i32, y: i32, z: i32, meta: u8) -> bool {
        let before = (self.block_id(x, y, z), self.block_meta(x, y, z));
        let stored = self.store_meta(x, y, z, meta);
        self.guess(stored, (x, y, z), before)
    }

    fn store_meta(&mut self, x: i32, y: i32, z: i32, meta: u8) -> bool {
        if !in_bounds(x, y, z) { return false; }
        self.reach(x, z);
        let (key, lx, lz) = split(x, z);
        let Some(c) = self.chunks.get_mut(&key) else { return false; };
        c.data.set(lx, y as usize, lz, meta);
        c.modified = true;
        true
    }

    /// Change metadata and tell the neighbours. Blocks that look the same either way are not redrawn.
    pub fn set_meta_notify(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        if !self.set_meta_raw(x, y, z, meta) { return; }
        let id = self.block_id(x, y, z);
        if tables::meta_redraws(id) { self.mark_block_changed(x, y, z); }
        self.notify_neighbors(x, y, z, id);
    }

    /// Tell the six neighbours that the block here is now `id`.
    pub fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8) {
        for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
            self.notify_block(x + dx, y + dy, z + dz, id);
        }
    }

    /// Tell one block that a neighbour is now `id`.
    pub fn notify_block(&mut self, x: i32, y: i32, z: i32, id: u8) {
        if self.editing_blocks || self.remote { return; }
        if (0..128).contains(&y) { self.reach(x, z); }
        let here = self.block_id(x, y, z);
        if here != 0 { self.call_block(BlockCall::Neighbor(id), x, y, z, here); }
    }

    // --- light ---

    /// Stored sky light. Below and above the world the nearest layer counts.
    pub fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, 0, z) { return 15; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.sky_light.at(cell(lx, y.clamp(0, 127) as usize, lz)))
    }

    pub fn block_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, 0, z) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.block_light.at(cell(lx, y.clamp(0, 127) as usize, lz)))
    }

    /// Light used by game rules and drawing: the brighter of block light and sky light darkened by
    /// night and weather. Slabs, stairs and farmland take it from the brightest of the cells above
    /// and beside them.
    pub fn light_value(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, 0, z) { return 15; }
        if tables::borrows_light(self.block_id(x, y, z)) {
            return [(0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)].into_iter()
                .map(|(dx, dy, dz)| self.own_light_value(x + dx, y + dy, z + dz)).max().unwrap_or(0);
        }
        self.own_light_value(x, y, z)
    }

    fn own_light_value(&self, x: i32, y: i32, z: i32) -> u8 {
        if !in_bounds(x, 0, z) { return 15; }
        if y < 0 { return 0; }
        let sky = self.sky_light(x, y, z) as i32 - self.sky_darkening;
        sky.max(self.block_light(x, y, z) as i32) as u8
    }

    /// Drawn brightness of a cell, 0 to 1. `glow` is the least light level to assume.
    pub fn brightness(&self, x: i32, y: i32, z: i32, glow: u8) -> f32 {
        static TABLES: LazyLock<[[f32; 16]; 2]> = LazyLock::new(|| [Dimension::Overworld.brightness(), Dimension::Nether.brightness()]);
        TABLES[(self.rules() == Dimension::Nether) as usize][self.light_value(x, y, z).max(glow) as usize]
    }

    // --- effects ---

    pub fn play_sound(&mut self, x: f64, y: f64, z: f64, name: &'static str, volume: f32, pitch: f32) {
        self.events.push(Event::Sound { name, x, y, z, volume, pitch });
    }
    pub fn spawn_particle(&mut self, name: &'static str, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) {
        self.events.push(Event::Particle { name, x, y, z, vx, vy, vz });
    }
    /// Water poured out at a cell where it cannot stay (`rules().evaporates_water()`) boils away.
    pub fn evaporate(&mut self, x: i32, y: i32, z: i32) {
        let pitch = evaporate_pitch(&mut self.rand);
        self.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "random.fizz", EVAPORATE_VOLUME, pitch);
        self.smoke(x, y, z, None);
    }

    /// Eight puffs of steam spread over a cell, at a fixed height above its floor or any height.
    /// Beta places them with a random of their own, so the shared one must not be touched.
    pub(crate) fn smoke(&mut self, x: i32, y: i32, z: i32, height: Option<f64>) {
        let mut rand = JavaRandom::new(self.time ^ (x as i64) << 40 ^ (z as i64) << 16 ^ y as i64);
        for _ in 0..8 {
            let [dx, dy, dz] = [(); 3].map(|_| rand.next_f64());
            self.spawn_particle("largesmoke", x as f64 + dx, y as f64 + height.unwrap_or(dy), z as f64 + dz, 0.0, 0.0, 0.0);
        }
    }

    pub fn play_aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        self.events.push(Event::Aux { except: None, kind, x, y, z, data });
    }
    /// [`play_aux`](Self::play_aux) for something entity `except` already heard and saw locally.
    pub fn play_aux_except(&mut self, except: i32, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        self.events.push(Event::Aux { except: Some(except), kind, x, y, z, data });
    }
    /// A block does something by itself: note block, piston.
    pub fn block_action(&mut self, x: i32, y: i32, z: i32, a: i32, b: i32) {
        self.events.push(Event::BlockAction { x, y, z, a, b });
        let id = self.block_id(x, y, z);
        if id != 0 { crate::block::on_block_action(self, x, y, z, id, a, b); }
    }
    pub fn drain_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }

    // --- chunks ---

    pub fn has_chunk(&self, cx: i32, cz: i32) -> bool { self.chunks.contains_key(&(cx, cz)) }
    pub fn get_chunk(&self, cx: i32, cz: i32) -> Option<&Chunk> { self.chunks.get(&(cx, cz)) }
    /// Store a chunk as it is, light included (network, tests). Nothing is populated.
    pub fn put_chunk(&mut self, mut chunk: Chunk) {
        chunk.order = self.next_chunk;
        self.next_chunk += 1;
        self.chunks.insert((chunk.x, chunk.z), chunk);
    }
    pub fn remove_chunk(&mut self, cx: i32, cz: i32) -> Option<Chunk> { self.chunks.remove(&(cx, cz)) }

    // --- names used by older code; new code uses the methods above ---

    pub fn get_or_create_chunk(&mut self, cx: i32, cz: i32) -> &mut Chunk {
        self.chunks.entry((cx, cz)).or_insert_with(|| Chunk::new(cx, cz))
    }
    pub fn get_light(&self, x: i32, y: i32, z: i32) -> u8 { self.sky_light(x, y, z).max(self.block_light(x, y, z)) }
    pub fn get_block(&self, x: i32, y: i32, z: i32) -> Option<u8> { self.is_loaded(x, y, z).then(|| self.block_id(x, y, z)) }
    pub fn get_block_meta(&self, x: i32, y: i32, z: i32) -> Option<u8> { self.is_loaded(x, y, z).then(|| self.block_meta(x, y, z)) }
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        if !(0..128).contains(&y) { return; }
        self.get_or_create_chunk(x >> 4, z >> 4);
        self.set_block_raw(x, y, z, id, meta);
    }
    pub fn set_block_meta(&mut self, x: i32, y: i32, z: i32, meta: u8) { self.set_meta_raw(x, y, z, meta); }
}
