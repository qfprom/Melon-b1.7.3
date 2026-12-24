//! Where chunks come from and go to: terrain generators, saved worlds, worker threads, spawn point.

use crate::block::pistons::{start_moving, MovingBlock};
use super::{tables, Chunk, World};
use crate::entity::{spawner::Habitat, Entity};
use crate::dimension::nether::due_after_load;
use crate::events::Event;
use crate::tile_entity::TileEntity;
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

/// A chunk with everything that lives in it, as it is saved and loaded.
pub struct ChunkBundle {
    pub chunk: Chunk,
    pub entities: Vec<Entity>,
    pub tile_entities: Vec<((i32, i32, i32), TileEntity)>,
}

/// A saved world on disk.
pub trait ChunkStore: Send {
    fn load(&mut self, cx: i32, cz: i32) -> Option<ChunkBundle>;
    fn save(&mut self, chunk: &Chunk, entities: &[&Entity], tile_entities: &[((i32, i32, i32), &TileEntity)], time: i64);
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
        let Some(bundle) = self.store.as_mut().and_then(|s| s.load(cx, cz)) else { return false; };
        self.insert_loaded(bundle);
        true
    }

    /// Add fresh terrain: give it first light, then populate whatever now has its neighbours.
    pub fn insert_generated(&mut self, mut chunk: Chunk) {
        let Some(generator) = self.generator.clone() else { return self.insert_chunk(chunk); };
        generator.entered(chunk.x, chunk.z);
        if generator.lights_new_chunks() {
            if self.has_sky() { chunk.init_sky_light(); } else { chunk.rebuild_heights(); }
            for x in 0..16 {
                for z in 0..16 {
                    let h = chunk.height_map[(z << 4 | x) as usize] as i32;
                    self.queue_steps_around(chunk.x * 16 + x, chunk.z * 16 + z, h);
                }
            }
        }
        self.insert_chunk(chunk);
    }

    /// Add a chunk from a save. Its light and heights are taken as they are.
    pub fn insert_loaded(&mut self, bundle: ChunkBundle) {
        let ChunkBundle { mut chunk, entities, tile_entities } = bundle;
        let at = (chunk.x, chunk.z);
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
        for (x, z) in due_after_load(cx, cz, |x, z| self.has_chunk(x, z)) {
            if !self.chunks[&(x, z)].populated { self.populate_chunk(x, z); }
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
        Some(ChunkBundle { chunk, entities, tile_entities })
    }

    /// Save and drop every chunk more than `radius` chunks from all `centers`. At most `limit` at a time.
    pub fn unload_far_chunks(&mut self, centers: &[(i32, i32)], radius: i32, limit: usize) {
        let near = |(x, z): (i32, i32)| centers.iter().any(|c| (x - c.0).abs() <= radius && (z - c.1).abs() <= radius);
        let mut far: Vec<_> = self.chunks.keys().copied().filter(|&at| !near(at)).collect();
        far.sort_unstable();
        for (cx, cz) in far.into_iter().take(limit) {
            self.save_chunk(cx, cz);
            self.unload_chunk(cx, cz);
        }
    }

    fn tiles_in(&self, cx: i32, cz: i32) -> Vec<(i32, i32, i32)> {
        let mut at: Vec<_> = self.tile_entities.keys().copied().filter(|t| t.0 >> 4 == cx && t.2 >> 4 == cz).collect();
        at.sort_unstable();
        at
    }

    fn save_chunk(&mut self, cx: i32, cz: i32) {
        let Some(mut store) = self.store.take() else { return; };
        if let Some(c) = self.chunks.get(&(cx, cz)) {
            let entities: Vec<&Entity> = c.sections.iter().flatten()
                .filter_map(|&id| self.entity(id)).filter(|e| !e.is_player()).collect();
            // SWARM-STUB (agent 2): keep. Blocks pistons move are tile entities in a save.
            let moving: Vec<_> = self.moving_blocks.iter().filter(|m| (m.pos.0 >> 4, m.pos.2 >> 4) == (cx, cz))
                .map(|m| (m.pos, TileEntity::Piston(m.to_tile()))).collect();
            let mut tiles: Vec<_> = self.tiles_in(cx, cz).into_iter().map(|at| (at, &self.tile_entities[&at])).collect();
            tiles.extend(moving.iter().map(|(at, t)| (*at, t)));
            store.save(c, &entities, &tiles, self.time);
        }
        if let Some(c) = self.chunks.get_mut(&(cx, cz)) { (c.modified, c.last_save) = (false, self.time); }
        self.store = Some(store);
    }

    /// Save chunks that need it: a few of them during play, or all when leaving.
    pub fn save_chunks(&mut self, all: bool) {
        if self.store.is_none() { return; }
        let mut wanted: Vec<_> = self.chunks.iter().filter(|(_, c)| {
            let alive = c.sections.iter().any(|s| !s.is_empty());
            let wait = if all { 1 } else { ENTITY_SAVE_PERIOD };
            c.modified || alive && self.time >= c.last_save + wait
        }).map(|(&at, _)| at).collect();
        wanted.sort_unstable();
        if !all { wanted.truncate(CHUNKS_PER_AUTOSAVE); }
        for (cx, cz) in wanted { self.save_chunk(cx, cz); }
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
