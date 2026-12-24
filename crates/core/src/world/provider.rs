//! Where chunks come from and go to: terrain generators, saved worlds, worker threads, spawn point.

use crate::block::pistons::{start_moving, MovingBlock};
use super::{tables, Chunk, World};
use crate::entity::{spawner::Habitat, Entity};
use crate::events::Event;
use crate::item::MapData;
use crate::tile_entity::TileEntity;
use crate::Result;
use std::collections::{HashMap, VecDeque};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

/// Chunks written by one routine autosave.
const CHUNKS_PER_AUTOSAVE: usize = 24;
/// Ticks between saves of an unchanged chunk that holds entities.
const ENTITY_SAVE_PERIOD: i64 = 600;

/// What falls from the sky in a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Climate {
    /// Cold: snow falls and water freezes.
    pub snows: bool,
    pub rains: bool,
}

/// Terrain for one dimension and seed. `generate` runs on worker threads, so it must not depend on
/// anything but its arguments.
pub trait Generator: Send + Sync {
    /// Bare terrain (`Chunk::from_blocks`): no features, no heights, no light.
    fn generate(&self, cx: i32, cz: i32) -> Chunk;

    /// Add ores, trees and so on around the corner shared by (cx, cz) and its three neighbours
    /// towards +x and +z, all of which are loaded.
    fn populate(&self, world: &mut World, cx: i32, cz: i32);

    fn climate(&self, x: i32, z: i32) -> Climate;

    /// What lives in a chunk, by the biome of its corner.
    fn habitat(&self, _cx: i32, _cz: i32) -> Habitat { Habitat::Common }

    /// Does fresh terrain come with heights and sky light? The Nether's does not: Beta leaves both at
    /// zero there until blocks change.
    fn lights_new_chunks(&self) -> bool { true }

    /// Terrain from `generate` for this chunk enters the world now. Generators whose populating
    /// depends on the order of chunks learn that order here, because `generate` itself runs ahead of
    /// time and on other threads.
    fn entered(&self, _cx: i32, _cz: i32) {}
}

/// A chunk with everything that lives in it, as it comes out of a save or leaves the world.
pub struct ChunkBundle {
    pub chunk: Chunk,
    pub entities: Vec<Entity>,
    pub tile_entities: Vec<((i32, i32, i32), TileEntity)>,
    /// The save had no usable heights or sky light, so make them again.
    pub needs_sky_light: bool,
}

/// One dimension of a saved world. `save` has implementations over [`crate::save::WorldStorage`].
///
/// Saving reads the live world: [`World::chunks`], [`World::chunk_entities`],
/// [`World::chunk_tile_entities`], weather, time and dimension.
pub trait ChunkStore: Send {
    fn load(&mut self, cx: i32, cz: i32) -> Result<Option<ChunkBundle>>;
    fn save_chunk(&mut self, world: &World, cx: i32, cz: i32) -> Result<()>;
    /// Time, weather, spawn point and the player.
    fn save_level(&mut self, world: &World) -> Result<()>;
    /// Number of the newest map, -1 before the first.
    fn last_map(&self) -> i16 { -1 }
    fn keep_last_map(&mut self, _id: i16) -> Result<()> { Ok(()) }
    fn load_map(&mut self, _id: i16) -> Result<Option<MapData>> { Ok(None) }
    fn save_map(&mut self, _id: i16, _map: &MapData) -> Result<()> { Ok(()) }
}

impl World {
    /// Make sure a chunk is there: from the save, else from the generator. Returns false if neither has it.
    pub fn load_chunk(&mut self, cx: i32, cz: i32) -> bool {
        if self.has_chunk(cx, cz) { return true; }
        if self.load_saved_chunk(cx, cz) { return true; }
        let Some(generator) = self.generator.clone() else { return false; };
        self.insert_generated(generator.generate(cx, cz));
        true
    }

    /// Load a chunk only if it is in the save.
    pub fn load_saved_chunk(&mut self, cx: i32, cz: i32) -> bool {
        let Some(store) = &mut self.store else { return false; };
        match store.load(cx, cz) {
            Ok(Some(bundle)) => { self.insert_loaded(bundle); true }
            Ok(None) => false,
            // As in Beta, a chunk that cannot be read is made anew.
            Err(e) => { crate::log_warn!("world", "chunk {cx},{cz} cannot be read: {e}"); false }
        }
    }

    /// Add fresh terrain: give it first light, then populate whatever now has its neighbours.
    pub fn insert_generated(&mut self, mut chunk: Chunk) {
        let Some(generator) = self.generator.clone() else { return self.insert_chunk(chunk); };
        generator.entered(chunk.x, chunk.z);
        if generator.lights_new_chunks() { self.light_new_chunk(&mut chunk); }
        self.insert_chunk(chunk);
    }

    /// Heights and first sky light for a chunk that is about to enter the world.
    fn light_new_chunk(&mut self, chunk: &mut Chunk) {
        if self.has_sky() { chunk.init_sky_light(); } else { chunk.rebuild_heights(); }
        for x in 0..16 {
            for z in 0..16 {
                let h = chunk.height_map[(z << 4 | x) as usize] as i32;
                self.queue_steps_around(chunk.x * 16 + x, chunk.z * 16 + z, h);
            }
        }
    }

    /// Add a chunk from a save. Its light and heights are taken as they are.
    pub fn insert_loaded(&mut self, bundle: ChunkBundle) {
        let ChunkBundle { mut chunk, entities, tile_entities, needs_sky_light } = bundle;
        let at = (chunk.x, chunk.z);
        if needs_sky_light { self.light_new_chunk(&mut chunk); }
        chunk.last_save = self.time;
        chunk.sections = Default::default();
        self.chunks.insert(at, chunk);
        for (at, tile) in tile_entities {
            match tile {
                TileEntity::Piston(p) => start_moving(self, MovingBlock::from_tile(at, &p)), // SWARM-STUB (agent 2): keep
                tile => self.set_tile_entity(at.0, at.1, at.2, tile),
            }
        }
        for e in entities { self.spawn_entity(e); }
        self.events.push(Event::ChunkLoaded { cx: at.0, cz: at.1 });
        self.populate_around(at.0, at.1);
    }

    fn insert_chunk(&mut self, chunk: Chunk) {
        let (cx, cz) = (chunk.x, chunk.z);
        self.chunks.insert((cx, cz), chunk);
        self.events.push(Event::ChunkLoaded { cx, cz });
        self.populate_around(cx, cz);
    }

    /// Populate the chunks whose neighbours are complete now that this one is here.
    fn populate_around(&mut self, cx: i32, cz: i32) {
        for (x, z) in [(cx, cz), (cx - 1, cz), (cx, cz - 1), (cx - 1, cz - 1)] {
            // Asked anew each time, because populating may load more chunks.
            let fresh = self.chunks.get(&(x, z)).is_some_and(|c| !c.populated);
            if fresh && [(1, 0), (0, 1), (1, 1)].iter().all(|&(dx, dz)| self.has_chunk(x + dx, z + dz)) { self.populate_chunk(x, z); }
        }
    }

    fn populate_chunk(&mut self, cx: i32, cz: i32) {
        // Marked first, so features reaching further out cannot start it again.
        let Some(c) = self.chunks.get_mut(&(cx, cz)) else { return; };
        c.populated = true;
        let Some(generator) = self.generator.clone() else { return; };
        generator.populate(self, cx, cz);
        if let Some(c) = self.chunks.get_mut(&(cx, cz)) { c.modified = true; }
    }

    /// Take a chunk out of the world together with what lives in it.
    pub fn unload_chunk(&mut self, cx: i32, cz: i32) -> Option<ChunkBundle> {
        let ids: Vec<i32> = self.chunks.get(&(cx, cz))?.sections.iter().flatten().copied().collect();
        let mut entities = Vec::new();
        for id in ids {
            if self.entity(id).is_some_and(|e| !e.is_player()) { entities.extend(self.forget_entity(id)); }
        }
        let tiles = self.tiles_in(cx, cz);
        let mut tile_entities: Vec<_> = tiles.into_iter()
            .filter_map(|at| self.remove_tile_entity(at.0, at.1, at.2).map(|t| (at, t))).collect();
        // SWARM-STUB (agent 2): keep. Blocks pistons move are tile entities in a save.
        tile_entities.extend(self.moving_blocks.take_chunk(cx, cz).iter().map(|m| (m.pos, TileEntity::Piston(m.to_tile()))));
        let chunk = self.chunks.remove(&(cx, cz))?;
        self.events.push(Event::ChunkUnloaded { cx, cz });
        Some(ChunkBundle { chunk, entities, tile_entities, needs_sky_light: false })
    }

    /// Save and drop every chunk more than `radius` chunks from all `centers`. At most `limit` at a time.
    pub fn unload_far_chunks(&mut self, centers: &[(i32, i32)], radius: i32, limit: usize) {
        let near = |(x, z): (i32, i32)| centers.iter().any(|c| (x - c.0).abs() <= radius && (z - c.1).abs() <= radius);
        let mut far: Vec<_> = self.chunks.keys().copied().filter(|&at| !near(at)).collect();
        far.sort_unstable();
        for (cx, cz) in far.into_iter().take(limit) {
            // A chunk that could not be saved stays, or what happened in it would be lost.
            if self.save_chunk(cx, cz) { self.unload_chunk(cx, cz); }
        }
    }

    fn tiles_in(&self, cx: i32, cz: i32) -> Vec<(i32, i32, i32)> {
        let mut at: Vec<_> = self.tile_entities.keys().copied().filter(|t| t.0 >> 4 == cx && t.2 >> 4 == cz).collect();
        at.sort_unstable();
        at
    }

    /// Living, saveable entities of a chunk, from its lowest section to its highest. Players are
    /// saved apart from chunks.
    pub fn chunk_entities(&self, cx: i32, cz: i32) -> impl Iterator<Item = &Entity> {
        self.chunks.get(&(cx, cz)).into_iter().flat_map(|c| c.sections.iter().flatten())
            .filter_map(|&id| self.entity(id)).filter(|e| !e.is_player() && !e.dead)
    }

    /// Tile entities of a chunk, blocks on the move included. In the order of Beta's hash map, because that is
    /// the order they are saved in, and so the order they tick in after loading.
    pub fn chunk_tile_entities(&self, cx: i32, cz: i32) -> Vec<((i32, i32, i32), TileEntity)> {
        let here = |at: &(i32, i32, i32)| (at.0 >> 4, at.2 >> 4) == (cx, cz);
        let mut unlisted: Vec<_> = self.tiles_in(cx, cz);
        unlisted.retain(|at| !self.tile_order.contains(at));
        let resting = self.tile_order.iter().copied().filter(here).chain(unlisted)
            .filter_map(|at| Some((at, self.tile_entities.get(&at)?.clone())));
        let moving = self.moving_blocks.iter().filter(|m| here(&m.pos)).map(|m| (m.pos, TileEntity::Piston(m.to_tile())));
        let mut all: Vec<_> = resting.chain(moving).collect();
        let buckets = (all.len() * 4).div_ceil(3).next_power_of_two().max(16) as u32;
        all.sort_by_key(|&((x, y, z), _)| {
            let hash = ((x & 15) * 8_976_890).wrapping_add(y.wrapping_mul(981_131)).wrapping_add(z & 15) as u32;
            (hash ^ hash >> 16) & (buckets - 1)
        });
        all
    }

    /// Write one chunk. Returns false if that failed; the chunk then still counts as changed.
    fn save_chunk(&mut self, cx: i32, cz: i32) -> bool {
        let Some(mut store) = self.store.take() else { return false; };
        let done = store.save_chunk(self, cx, cz);
        self.store = Some(store);
        match done {
            Ok(()) => {
                if let Some(c) = self.chunks.get_mut(&(cx, cz)) { (c.modified, c.last_save) = (false, self.time); }
                true
            }
            Err(e) => { crate::log_warn!("world", "chunk {cx},{cz} was not saved: {e}"); false }
        }
    }

    /// Save the level, then the chunks that need it: a few of them during play, or all when leaving.
    /// Returns false if something could not be written.
    pub fn save_chunks(&mut self, all: bool) -> bool {
        let Some(mut store) = self.store.take() else { return true; };
        let level = store.save_level(self);
        self.store = Some(store);
        if let Err(e) = level {
            crate::log_warn!("world", "the level was not saved: {e}");
            return false;
        }
        self.save_maps();
        let mut wanted: Vec<_> = self.chunks.iter().filter(|(_, c)| {
            let alive = c.sections.iter().any(|s| !s.is_empty());
            let wait = if all { 1 } else { ENTITY_SAVE_PERIOD };
            c.modified || alive && self.time >= c.last_save + wait
        }).map(|(&at, _)| at).collect();
        wanted.sort_unstable();
        if !all { wanted.truncate(CHUNKS_PER_AUTOSAVE); }
        wanted.into_iter().fold(true, |ok, (cx, cz)| self.save_chunk(cx, cz) && ok)
    }

    // --- maps ---

    /// A new map around this place. Its number is taken in the save at once, as in Beta.
    pub fn craft_map(&mut self, x: f64, z: f64) -> i16 {
        let id = self.maps.craft(x, z, self.dimension);
        self.keep_map_number();
        id
    }

    pub(crate) fn keep_map_number(&mut self) {
        let Some(store) = &mut self.store else { return };
        if let Err(e) = store.keep_last_map(self.maps.last_id) { crate::log_warn!("world", "the number of a map was not saved: {e}"); }
    }

    /// Get a map from the save when it is not here yet.
    pub(crate) fn read_map(&mut self, id: i16) {
        if self.maps.is_known(id) { return; }
        let Some(store) = &mut self.store else { return };
        match store.load_map(id) {
            Ok(Some(map)) => { self.maps.maps.insert(id, map); }
            Ok(None) => {}
            Err(e) => crate::log_warn!("world", "map {id} cannot be read: {e}"),
        }
    }

    fn save_maps(&mut self) {
        let Some(store) = &mut self.store else { return };
        for (&id, map) in self.maps.maps.iter_mut().filter(|(_, m)| m.changed) {
            match store.save_map(id, map) {
                Ok(()) => map.changed = false,
                Err(e) => crate::log_warn!("world", "map {id} was not saved: {e}"),
            }
        }
    }

    // --- climate and spawn ---

    pub fn climate(&self, x: i32, z: i32) -> Climate {
        self.generator.as_ref().map_or(Climate { snows: false, rains: true }, |g| g.climate(x, z))
    }

    /// The first block from y 63 upwards with air on top, loading the chunk if need be.
    pub fn surface_block(&mut self, x: i32, z: i32) -> u8 {
        self.load_chunk(x >> 4, z >> 4);
        let y = (63..127).find(|&y| self.block_id(x, y + 1, z) == 0).unwrap_or(127);
        self.block_id(x, y, z)
    }

    /// Pick the spawn point of a new world: wander from the origin until the ground suits the dimension.
    pub fn find_spawn(&mut self) {
        if self.generator.is_none() { return; }
        let (mut x, mut z) = (0, 0);
        loop {
            let top = self.surface_block(x, z);
            if self.rules().can_spawn_on(top) { break; }
            x += self.rand.next_i32_bound(64) - self.rand.next_i32_bound(64);
            z += self.rand.next_i32_bound(64) - self.rand.next_i32_bound(64);
        }
        self.spawn = (x, 64, z);
    }

    /// Before a respawn: move the spawn point off columns without ground.
    pub fn repair_spawn(&mut self) {
        let (mut x, mut y, mut z) = self.spawn;
        if y <= 0 { y = 64; }
        if self.generator.is_some() {
            while self.surface_block(x, z) == 0 {
                x += self.rand.next_i32_bound(8) - self.rand.next_i32_bound(8);
                z += self.rand.next_i32_bound(8) - self.rand.next_i32_bound(8);
            }
        }
        self.spawn = (x, y, z);
    }

    /// Would a player fit here without touching blocks? Used to lift the player out of the ground.
    pub fn is_open(&self, x: i32, y: i32, z: i32) -> bool {
        !tables::blocks_movement(self.block_id(x, y, z)) && !tables::blocks_movement(self.block_id(x, y + 1, z))
    }
}

/// Threads that generate bare terrain. Chunks come back in the order they were asked for, whatever
/// thread finishes first, because that order decides which chunk is populated when.
pub struct ChunkWorkers {
    jobs: Option<mpsc::Sender<(i32, i32)>>,
    done: mpsc::Receiver<Chunk>,
    waiting: VecDeque<(i32, i32)>,
    ready: HashMap<(i32, i32), Chunk>,
    threads: Vec<JoinHandle<()>>,
}

impl ChunkWorkers {
    pub fn new(generator: Arc<dyn Generator>, threads: usize) -> Self {
        let (jobs, take) = mpsc::channel::<(i32, i32)>();
        let take = Arc::new(Mutex::new(take));
        let (give, done) = mpsc::channel();
        let threads = (0..threads.max(1)).map(|_| {
            let (generator, take, give) = (generator.clone(), take.clone(), give.clone());
            std::thread::spawn(move || loop {
                let job = take.lock().map(|jobs| jobs.recv());
                let Ok(Ok((cx, cz))) = job else { break; };
                if give.send(generator.generate(cx, cz)).is_err() { break; }
            })
        }).collect();
        Self { jobs: Some(jobs), done, waiting: VecDeque::new(), ready: HashMap::new(), threads }
    }

    pub fn is_waiting_for(&self, cx: i32, cz: i32) -> bool { self.waiting.contains(&(cx, cz)) }
    pub fn pending(&self) -> usize { self.waiting.len() }

    pub fn request(&mut self, cx: i32, cz: i32) {
        if self.is_waiting_for(cx, cz) { return; }
        if self.jobs.as_ref().is_some_and(|j| j.send((cx, cz)).is_ok()) { self.waiting.push_back((cx, cz)); }
    }

    /// The next chunk in request order, if it is finished. With `block`, wait for it.
    pub fn next(&mut self, block: bool) -> Option<Chunk> {
        let first = *self.waiting.front()?;
        while !self.ready.contains_key(&first) {
            let chunk = if block { self.done.recv().ok()? } else { self.done.try_recv().ok()? };
            self.ready.insert((chunk.x, chunk.z), chunk);
        }
        self.waiting.pop_front();
        self.ready.remove(&first)
    }
}

impl Drop for ChunkWorkers {
    fn drop(&mut self) {
        // Closing the channel ends the threads once they finish the queue.
        self.jobs = None;
        for t in self.threads.drain(..) { let _ = t.join(); }
    }
}
