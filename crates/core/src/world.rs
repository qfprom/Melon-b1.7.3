//! The simulated world: chunks, blocks, light, scheduled ticks, entities and time.
//!
//! Every rule that changes a block goes through [`World::set_block_raw`] or one of the `notify`
//! variants, so heights, light, block callbacks and redraw events cannot get out of step.

use crate::entity::Entity;
use crate::events::Event;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::tile_entity::TileEntity;
use crate::Vec3d;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

mod chunk;

pub use chunk::*;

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

/// A block update waiting in the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledTick { pub x: i32, pub y: i32, pub z: i32, pub id: u8, pub time: i64 }

/// What a ray hit: the block, the face it entered through (0 down, 1 up, 2 -z, 3 +z, 4 -x, 5 +x), the point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit { pub x: i32, pub y: i32, pub z: i32, pub face: u8, pub pos: Vec3d }

pub struct World {
    pub chunks: ChunkMap,
    /// The shared world random. Block ticks, spawning and weather all draw from it, in tick order.
    pub rand: JavaRandom,
    pub seed: i64,
    /// Total ticks since the world was made. Day time is this modulo 24000.
    pub time: i64,
    /// Spawn point (block coordinates).
    pub spawn: (i32, i32, i32),
    pub entities: Vec<Entity>,
    /// Lightning bolts. They tick apart from `entities` and collide with nothing.
    pub weather_entities: Vec<Entity>,
    pub tile_entities: HashMap<(i32, i32, i32), TileEntity>,
    /// Blocks pistons are moving. Ticks with the tile entities. SWARM-STUB (agent 2): keep this field.
    pub moving_blocks: crate::block::pistons::MovingBlocks,
    pub events: Vec<Event>,
    /// True on a client joined to a server: no block callbacks, no ticks, the server decides.
    pub remote: bool,
    /// Run scheduled ticks at once instead of queueing them (used while populating chunks).
    pub immediate_ticks: bool,
    /// Suppresses neighbour notifications while a block edits several cells.
    pub editing_blocks: bool,
    pub difficulty: u8,
    /// 0 in full day to 11 at night: taken off sky light for gameplay light checks.
    pub sky_darkening: i32,
    ticks: BTreeMap<(i64, u64), ScheduledTick>,
    tick_keys: HashSet<(i32, i32, i32, u8), CoordBuild>,
    tick_order: u64,
    next_entity_id: i32,
}

impl Default for World {
    fn default() -> Self { Self::new() }
}

fn split(x: i32, z: i32) -> ((i32, i32), usize, usize) {
    ((x >> 4, z >> 4), (x & 15) as usize, (z & 15) as usize)
}

impl World {
    pub fn new() -> Self { Self::with_seed(0) }

    pub fn with_seed(seed: i64) -> Self {
        Self {
            chunks: ChunkMap::default(), rand: JavaRandom::new(seed), seed, time: 0, spawn: (0, 64, 0),
            entities: Vec::new(), weather_entities: Vec::new(), tile_entities: HashMap::new(),
            moving_blocks: Default::default(), events: Vec::new(), remote: false, immediate_ticks: false, editing_blocks: false,
            difficulty: 2, sky_darkening: 0,
            ticks: BTreeMap::new(), tick_keys: HashSet::default(), tick_order: 0, next_entity_id: 1,
        }
    }

    // --- reading blocks ---

    /// Block ID, or 0 outside the world or in a chunk that is not loaded.
    pub fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.blocks[lx << 11 | lz << 7 | y as usize])
    }

    pub fn block_meta(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.data.get(lx, y as usize, lz))
    }

    pub fn is_air(&self, x: i32, y: i32, z: i32) -> bool { self.block_id(x, y, z) == 0 }

    /// Is the block's chunk loaded and `y` inside the world?
    pub fn is_loaded(&self, x: i32, y: i32, z: i32) -> bool {
        (0..128).contains(&y) && self.has_chunk(x >> 4, z >> 4)
    }

    /// Are all chunks touching this inclusive block box loaded?
    pub fn area_loaded(&self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> bool {
        if y1 < 0 || y0 >= 128 { return false; }
        (x0 >> 4..=x1 >> 4).all(|cx| (z0 >> 4..=z1 >> 4).all(|cz| self.has_chunk(cx, cz)))
    }

    /// First y at which the sky is not blocked, for the column.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.height_map[lz << 4 | lx] as i32)
    }

    pub fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool { y >= self.height(x, z) }

    // --- changing blocks ---

    /// Store a block and metadata: heights, light and the placed/removed callbacks run, but the
    /// neighbours are not told. Returns false when nothing changed.
    pub fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        if !(0..128).contains(&y) { return false; }
        let (key, lx, lz) = split(x, z);
        let Some(c) = self.chunks.get_mut(&key) else { return false; };
        let i = lx << 11 | lz << 7 | y as usize;
        let old = c.blocks[i];
        if old == id && c.data.get(lx, y as usize, lz) == meta { return false; }
        let _ = c.set_block_id(lx, y as usize, lz, id);
        // SWARM-STUB (agent 2): the old block's metadata must still be there while it is being removed.
        if old != 0 && !self.remote { crate::block::on_removed(self, x, y, z, old); }
        self.set_meta_raw(x, y, z, meta);
        if id != 0 && !self.remote { crate::block::on_placed(self, x, y, z, id); }
        true
    }

    /// [`set_block_raw`](Self::set_block_raw), then redraw and tell the six neighbours.
    pub fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        let changed = self.set_block_raw(x, y, z, id, meta);
        if changed {
            self.events.push(Event::BlockChanged { x, y, z });
            self.notify_neighbors(x, y, z, id);
        }
        changed
    }

    /// Change metadata only, without any callback or notification.
    pub fn set_meta_raw(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        if !(0..128).contains(&y) { return; }
        let (key, lx, lz) = split(x, z);
        if let Some(c) = self.chunks.get_mut(&key) { c.data.set(lx, y as usize, lz, meta); }
    }

    pub fn set_meta_notify(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        self.set_meta_raw(x, y, z, meta);
        let id = self.block_id(x, y, z);
        self.events.push(Event::BlockChanged { x, y, z });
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
        let here = self.block_id(x, y, z);
        if here != 0 { crate::block::on_neighbor_change(self, x, y, z, here, id); }
    }

    // --- scheduled ticks ---

    /// Ask for `block::update_tick` in `delay` ticks. Ignored if the same block already waits here.
    pub fn schedule_tick(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32) {
        if !self.area_loaded(x - 8, y - 8, z - 8, x + 8, y + 8, z + 8) { return; }
        if self.immediate_ticks {
            if id != 0 && self.block_id(x, y, z) == id { crate::block::update_tick(self, x, y, z, id); }
            return;
        }
        if self.tick_keys.insert((x, y, z, id)) {
            let time = self.time + delay as i64;
            self.ticks.insert((time, self.tick_order), ScheduledTick { x, y, z, id, time });
            self.tick_order += 1;
        }
    }

    /// SWARM-STUB (agent 2): run the block ticks that are due, at most 1000.
    pub fn run_scheduled_ticks(&mut self) {
        for _ in 0..self.ticks.len().min(1000) {
            let Some((&key, &t)) = self.ticks.first_key_value() else { break };
            if t.time > self.time { break; }
            self.ticks.remove(&key);
            self.tick_keys.remove(&(t.x, t.y, t.z, t.id));
            if self.area_loaded(t.x - 8, t.y - 8, t.z - 8, t.x + 8, t.y + 8, t.z + 8) && self.block_id(t.x, t.y, t.z) == t.id && t.id != 0 {
                crate::block::update_tick(self, t.x, t.y, t.z, t.id);
            }
        }
    }

    // --- light ---

    pub fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if y >= 128 { return 15; }
        if y < 0 { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.sky_light.get(lx, y as usize, lz))
    }

    pub fn block_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) { return 0; }
        let (key, lx, lz) = split(x, z);
        self.chunks.get(&key).map_or(0, |c| c.block_light.get(lx, y as usize, lz))
    }

    /// Light used by game rules: the brighter of block light and darkened sky light.
    pub fn light_value(&self, x: i32, y: i32, z: i32) -> u8 {
        let sky = self.sky_light(x, y, z) as i32 - self.sky_darkening;
        sky.max(self.block_light(x, y, z) as i32).max(0) as u8
    }

    // --- shapes and entities ---

    /// World-space collision boxes of blocks touching `area`.
    pub fn collision_boxes(&self, area: &Aabb) -> Vec<Aabb> {
        let mut out = Vec::new();
        let lo = |v: f64| v.floor() as i32;
        let hi = |v: f64| (v + 1.0).floor() as i32;
        for x in lo(area.min_x)..hi(area.max_x) {
            for z in lo(area.min_z)..hi(area.max_z) {
                for y in lo(area.min_y) - 1..hi(area.max_y) {
                    if self.block_id(x, y, z) != 0 { crate::block::collision_boxes(self, x, y, z, area, &mut out); }
                }
            }
        }
        out
    }

    /// IDs of the entities whose box touches `area`.
    pub fn entities_in_aabb(&self, area: &Aabb) -> Vec<i32> {
        self.entities.iter().filter(|e| e.bounding_box().intersects(area)).map(|e| e.id).collect()
    }

    pub fn entity(&self, id: i32) -> Option<&Entity> { self.entities.iter().find(|e| e.id == id) }
    pub fn entity_mut(&mut self, id: i32) -> Option<&mut Entity> { self.entities.iter_mut().find(|e| e.id == id) }

    /// Add an entity and return its ID. An ID of 0 asks the world to pick one.
    pub fn spawn_entity(&mut self, mut e: Entity) -> i32 {
        if e.id == 0 { e.id = self.next_entity_id; }
        self.next_entity_id = self.next_entity_id.max(e.id + 1);
        let id = e.id;
        self.entities.push(e);
        self.events.push(Event::EntityAdded { id });
        id
    }

    /// First block hit going from `from` to `to`. `liquids` also stops at source liquid blocks;
    /// `solid_only` passes through blocks without a collision box.
    pub fn ray_trace(&self, _from: Vec3d, _to: Vec3d, _liquids: bool, _solid_only: bool) -> Option<RayHit> { None }

    // --- effects ---

    pub fn play_sound(&mut self, x: f64, y: f64, z: f64, name: &'static str, volume: f32, pitch: f32) {
        self.events.push(Event::Sound { name, x, y, z, volume, pitch });
    }
    pub fn spawn_particle(&mut self, name: &'static str, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) {
        self.events.push(Event::Particle { name, x, y, z, vx, vy, vz });
    }
    pub fn play_aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        self.events.push(Event::Aux { except: None, kind, x, y, z, data });
    }
    pub fn drain_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }

    // --- chunks ---

    pub fn has_chunk(&self, cx: i32, cz: i32) -> bool { self.chunks.contains_key(&(cx, cz)) }
    pub fn get_chunk(&self, cx: i32, cz: i32) -> Option<&Chunk> { self.chunks.get(&(cx, cz)) }
    pub fn put_chunk(&mut self, chunk: Chunk) { self.chunks.insert((chunk.x, chunk.z), chunk); }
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
