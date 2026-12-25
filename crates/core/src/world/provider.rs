//! Where chunks come from and go to: terrain generators, saved worlds, worker threads, spawn point.

use super::{tables, Chunk, World};
use crate::entity::{spawner::Habitat, Entity};
use crate::events::Event;
use crate::item::MapData;
use crate::tile_entity::TileEntity;
use crate::{MelonError, Result};
use std::collections::{HashMap, VecDeque};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

/// Chunks written by one routine autosave.
const CHUNKS_PER_AUTOSAVE: usize = 24;
/// So many packed chunks wait in memory at a time.
const PREPARED_AT_ONCE: usize = 64;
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
    /// `save_chunk` is about to be called for these chunks, with the world as it is now. A store may do slow work
    /// for them ahead, and forgets what it has prepared before.
    fn prepare(&mut self, _world: &World, _chunks: &[(i32, i32)]) {}
    /// Time, weather, spawn point and the player.
    fn save_level(&mut self, world: &World) -> Result<()>;
    /// How large the level says the save is.
    fn size_on_disk(&self) -> i64 { 0 }
    fn set_size_on_disk(&mut self, _size: i64) {}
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

    /// Add terrain that was made ahead of time, unless the chunk is here by now or in the save. Fresh terrain
    /// must never take the place of either.
    pub fn offer_generated(&mut self, chunk: Chunk) {
        if !self.has_chunk(chunk.x, chunk.z) && !self.load_saved_chunk(chunk.x, chunk.z) { self.insert_generated(chunk); }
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
        let ChunkBundle { mut chunk, entities, mut tile_entities, needs_sky_light } = bundle;
        let at = (chunk.x, chunk.z);
        if needs_sky_light { self.light_new_chunk(&mut chunk); }
        chunk.last_save = self.time;
        chunk.sections = Default::default();
        self.put_chunk(chunk);
        // Like Beta, drop what has lost its block.
        tile_entities.retain(|((x, y, z), _)| tables::has_tile_entity(self.block_id(*x, *y, *z)));
        self.tile_entities.put_chunk(at.0, at.1, tile_entities);
        self.add_saved_entities(at.0, at.1, entities);
        self.events.push(Event::ChunkLoaded { cx: at.0, cz: at.1 });
        self.populate_around(at.0, at.1);
    }

    fn insert_chunk(&mut self, chunk: Chunk) {
        let (cx, cz) = (chunk.x, chunk.z);
        self.put_chunk(chunk);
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
        let Some(c) = self.chunks.edit(&(cx, cz)) else { return; };
        c.populated = true;
        let Some(generator) = self.generator.clone() else { return; };
        generator.populate(self, cx, cz);
        if let Some(c) = self.chunks.edit(&(cx, cz)) { c.modified = true; }
    }

    /// Take a chunk out of the world together with what lives in it.
    pub fn unload_chunk(&mut self, cx: i32, cz: i32) -> Option<ChunkBundle> {
        let ids: Vec<i32> = self.chunks.get(&(cx, cz))?.sections.iter().flatten().copied().collect();
        let mut entities = Vec::new();
        for id in ids {
            if self.entity(id).is_some_and(|e| !e.is_player()) { entities.extend(self.forget_entity(id)); }
        }
        let tile_entities = self.tile_entities.take_chunk(cx, cz);
        let chunk = self.chunks.remove(&(cx, cz))?;
        self.events.push(Event::ChunkUnloaded { cx, cz });
        Some(ChunkBundle { chunk, entities, tile_entities, needs_sky_light: false })
    }

    /// Save and drop every chunk more than `radius` chunks from all `centers`. At most `limit` at a time.
    pub fn unload_far_chunks(&mut self, centers: &[(i32, i32)], radius: i32, limit: usize) {
        self.unload_chunks(limit, |(x, z)| centers.iter().any(|c| (x - c.0).abs() <= radius && (z - c.1).abs() <= radius));
    }

    /// Save and drop chunks that `keep` does not want, at most `limit` at a time.
    pub fn unload_chunks(&mut self, limit: usize, keep: impl Fn((i32, i32)) -> bool) {
        let mut far: Vec<_> = self.chunks.keys().copied().filter(|&at| !keep(at)).collect();
        far.sort_unstable();
        for (cx, cz) in far.into_iter().take(limit) {
            // A chunk that could not be saved stays, or what happened in it would be lost.
            if self.save_chunk(cx, cz).is_ok() { self.unload_chunk(cx, cz); }
        }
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
        self.tile_entities.in_chunk(cx, cz).into_iter().map(|(p, t)| (p, t.clone())).collect()
    }

    /// Write one chunk. If that fails, the chunk still counts as changed.
    fn save_chunk(&mut self, cx: i32, cz: i32) -> Result<()> {
        let Some(mut store) = self.store.take() else { return Err(MelonError::Message("this world is not saved".into())); };
        let done = store.save_chunk(self, cx, cz);
        self.store = Some(store);
        match &done {
            Ok(()) => {
                if let Some(c) = self.chunks.edit(&(cx, cz)) {
                    (c.modified, c.last_save) = (false, self.time);
                    c.had_entities = c.sections.iter().any(|s| !s.is_empty());
                }
            }
            Err(e) => crate::log_warn!("world", "chunk {cx},{cz} was not saved: {e}"),
        }
        done
    }

    fn prepare_saves(&mut self, chunks: &[(i32, i32)]) {
        if let Some(mut store) = self.store.take() {
            store.prepare(self, chunks);
            self.store = Some(store);
        }
    }

    /// Save the level, then the chunks that need it: a few of them during play, or all when leaving.
    /// Returns false if something could not be written. The rest is still saved then, unless the world now
    /// belongs to another program. Events tell either.
    pub fn save_chunks(&mut self, all: bool) -> bool {
        if self.store.is_none() { return true; }
        let level = self.save_level();
        self.write_chunks(all, level.err()).1
    }

    /// Save all chunks and nothing else, for a dimension the player is not in.
    pub(crate) fn save_land(&mut self) -> bool { self.write_chunks(true, None).1 }

    /// Write the chunks that need it, up to a routine autosave's share if not `all`. `failure` is what went wrong
    /// before. Returns how many were written, and whether all went well.
    fn write_chunks(&mut self, all: bool, mut failure: Option<MelonError>) -> (usize, bool) {
        let mut written = 0;
        let chunks = self.chunks_to_save(all);
        for (n, &(cx, cz)) in chunks.iter().enumerate() {
            if matches!(failure, Some(MelonError::SessionLost(_))) || !all && written == CHUNKS_PER_AUTOSAVE { break; }
            if n % PREPARED_AT_ONCE == 0 {
                let share = if all { PREPARED_AT_ONCE } else { PREPARED_AT_ONCE.min(CHUNKS_PER_AUTOSAVE) };
                self.prepare_saves(&chunks[n..chunks.len().min(n + share)]);
            }
            // Chunks that fail do not count, or they would keep the others from their turn.
            match self.save_chunk(cx, cz) {
                Ok(()) => written += 1,
                Err(lost @ MelonError::SessionLost(_)) => failure = Some(lost),
                Err(e) => { failure.get_or_insert(e); }
            }
        }
        self.prepare_saves(&[]);
        let ok = failure.is_none();
        match failure {
            None => {}
            Some(MelonError::SessionLost(_)) => self.events.push(Event::SaveConflict),
            Some(e) => self.events.push(Event::SaveFailed { error: e.to_string() }),
        }
        (written, ok)
    }

    /// Save a little, for a menu that calls this in every frame: the level and the maps if this is the `first`
    /// call, then the next chunks a routine autosave would write. True once it had fewer than its share to do.
    pub fn save_step(&mut self, first: bool) -> bool {
        if self.store.is_none() { return true; }
        let level = if first { self.save_level() } else { Ok(()) };
        self.write_chunks(false, level.err()).0 < CHUNKS_PER_AUTOSAVE
    }

    /// Write what belongs to the whole world: the level with the player, and the maps.
    fn save_level(&mut self) -> Result<()> {
        let Some(mut store) = self.store.take() else { return Ok(()); };
        let level = store.save_level(self);
        self.store = Some(store);
        if let Err(e) = &level { crate::log_warn!("world", "the level was not saved: {e}"); }
        if matches!(level, Err(MelonError::SessionLost(_))) { return level; }
        level.and(self.save_maps())
    }

    /// Chunks that need saving in a routine autosave, or before leaving if `all`. Those loaded first come first.
    fn chunks_to_save(&self, all: bool) -> Vec<(i32, i32)> {
        let mut wanted: Vec<_> = self.chunks.iter().filter(|(_, c)| {
            // Somebody may have set the clock back, so a full save asks for another time, not for a later one.
            let due = if all { self.time != c.last_save } else { self.time >= c.last_save + ENTITY_SAVE_PERIOD };
            c.modified || c.had_entities && due
        }).map(|(&at, c)| (c.order, at)).collect();
        wanted.sort_unstable();
        wanted.into_iter().map(|(_, at)| at).collect()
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
            // As in Beta, a damaged file leaves an empty map under its number.
            Err(e) => {
                crate::log_warn!("world", "map {id} cannot be read: {e}");
                self.maps.maps.insert(id, MapData::default());
            }
        }
    }

    /// Before a map is drawn: one without data gets a number of its own and starts at the spawn, as in its first tick.
    pub fn number_map(&mut self, stack: &mut crate::item::ItemStack) {
        self.read_map(stack.damage);
        if self.maps.is_known(stack.damage) { return; }
        let (x, _, z) = self.spawn;
        self.maps.of(stack, (x, z), self.dimension);
        self.keep_map_number();
    }

    fn save_maps(&mut self) -> Result<()> {
        let Some(store) = &mut self.store else { return Ok(()) };
        let mut done = Ok(());
        for (&id, map) in self.maps.maps.iter_mut().filter(|(_, m)| m.changed) {
            match store.save_map(id, map) {
                Ok(()) => map.changed = false,
                Err(e) => { crate::log_warn!("world", "map {id} was not saved: {e}"); done = Err(e); }
            }
        }
        done
    }

    // --- climate and spawn ---

    pub fn climate(&self, x: i32, z: i32) -> Climate {
        match (&self.generator, &self.distant_land) {
            (Some(land), _) => land.climate(x, z),
            (None, Some(land)) if self.dimension == 0 => land.climate(x, z),
            // Other dimensions are dry everywhere.
            (None, Some(_)) => Climate::default(),
            (None, None) => Climate { snows: false, rains: self.dimension != -1 },
        }
    }

    /// The seed a server gave. It says where rain falls, but makes no land: that comes from the server.
    pub fn learn_seed(&mut self, seed: i64) {
        self.seed = seed;
        self.distant_land = Some(Arc::new(crate::game::Overworld::new(seed)));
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
    /// The error is where generating panicked.
    done: mpsc::Receiver<std::result::Result<Chunk, (i32, i32)>>,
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
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| generator.generate(cx, cz)));
                if give.send(made.map_err(|_| (cx, cz))).is_err() { break; }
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

    /// The next chunk in request order, if it is finished. With `block`, wait for it. Panics if generating it did.
    pub fn next(&mut self, block: bool) -> Option<Chunk> {
        let first = *self.waiting.front()?;
        while !self.ready.contains_key(&first) {
            let made = if block { self.done.recv().ok()? } else { self.done.try_recv().ok()? };
            // Waiting for a chunk that never comes would hang the game without a word.
            let chunk = made.unwrap_or_else(|(cx, cz)| panic!("the generator failed at chunk {cx},{cz}"));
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
