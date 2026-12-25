//! One running single-player world: owns the world and the local player, loads chunks around the
//! player and runs everything in Beta's order. What blocks, items and creatures do lives with them.

use crate::dimension::travel::{destination, respawn_dimension, Teleporter, SEARCH as PORTAL_SEARCH};
use crate::dimension::{nether, Dimension, NetherGenerator};
use crate::entity::{player, unseeded, Entity};
use crate::events::Event;
use crate::input::{self, Input};
use crate::java_random::JavaRandom;
use crate::save::{player_from_record, WorldSave};
use crate::stats::{self, Achievement};
use crate::world::{Chunk, ChunkStore, ChunkWorkers, Climate, Generator, World};
use crate::Result;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Every so many ticks the chunks right around the player are loaded without waiting for workers.
const ANCHOR_PERIOD: u64 = 30;
const ANCHOR_RADIUS: i32 = 2;
/// Random ticks reach 9 chunks, and populating a chunk needs one more around it.
pub const MIN_LOAD_RADIUS: i32 = 10;
/// Chunks added and asked for per tick, so a tick stays short.
const INSERTS_PER_TICK: usize = 4;
const REQUESTS_IN_FLIGHT: usize = 32;
/// Beta does one batch of light per drawn frame. This many per tick keeps up with chunk loading.
const LIGHT_BATCHES_PER_TICK: usize = 20;

/// The light work of one tick. Beta does it while drawing, so light goes on spreading in a paused game.
pub fn catch_up_light(world: &mut World) {
    for _ in 0..LIGHT_BATCHES_PER_TICK {
        if !world.update_lighting() { break; }
    }
}

/// Chunks loaded each way around the player before a world is shown.
const ENTRY_RADIUS: i32 = 8;

/// What keeps the player waiting, as the loading screen tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage { SavingChunks, BuildingTerrain, Simulating }

/// Told about every stage of a long wait: `None` when it starts, then for building terrain the share done
/// before each chunk, in whole percents from 0 to 0.99. The other two show no progress in Beta.
pub type Watch<'a> = &'a mut dyn FnMut(Stage, Option<f32>);

/// Where the chunks of a dimension come from: its terrain, and its part of the save if there is one.
pub type Source = Arc<dyn Fn(i64, Dimension) -> (Arc<dyn Generator>, Option<Box<dyn ChunkStore>>) + Send + Sync>;

/// Terrain of this seed that is not saved anywhere.
pub fn unsaved_terrain() -> Source {
    Arc::new(|seed, dimension| match dimension {
        Dimension::Nether => (Arc::new(Nether::new(seed)), None),
        Dimension::Sky => (Arc::new(crate::dimension::SkyGenerator::new(seed)), None),
        _ => (Arc::new(Overworld::new(seed)), None),
    })
}

pub struct Game {
    pub world: World,
    /// Entity ID of the local player.
    pub player_id: i32,
    /// How far chunks are loaded, in chunks. At 0 nothing is loaded ahead, only what the rules ask for.
    pub load_radius: i32,
    pub ticks: u64,
    /// What the player does. The next tick takes the events; held buttons stay until changed.
    pub input: Input,
    /// The owner calls the player's actions itself, and `input` is not used.
    pub steered: bool,
    /// Totals for the statistics screen, over all worlds. Whoever owns the file loads and saves them.
    pub stats: stats::Stats,
    /// Achievements reached since this list was last emptied.
    pub unlocked: Vec<&'static Achievement>,
    clicks: player::Clicks,
    source: Source,
    /// Dimensions the player left. Only kept when there is no save to load them from again, or when writing to it
    /// failed.
    left_behind: HashMap<Dimension, World>,
    workers: Option<ChunkWorkers>,
    /// Called as the player leaves a dimension, with what happened there and was not picked up yet.
    pub on_leave: Option<Box<dyn FnMut(Vec<Event>) + Send>>,
}

/// The dimension a player has just left, and whether all of it is in the save.
struct Left { world: World, saved: bool }

impl Game {
    /// A new, unsaved overworld for this seed, with the player standing at its spawn point.
    pub fn new(seed: i64) -> Self { Self::with_source(seed, unsaved_terrain()) }

    pub fn with_source(seed: i64, source: Source) -> Self { Self::create(seed, source, &mut |_| {}) }

    fn create(seed: i64, source: Source, progress: &mut dyn FnMut(f32)) -> Self {
        let (generator, store) = source(seed, Dimension::Overworld);
        let mut world = World::with_generator(seed, generator);
        world.seed_from_clock();
        world.store = store;
        let mut game = Self::start_watched(world, source, progress);
        game.world.item_rand = unseeded::new_random();
        game
    }

    /// Start playing in a new, still empty world.
    pub fn start(world: World, source: Source) -> Self { Self::start_watched(world, source, &mut |_| {}) }

    fn start_watched(mut world: World, source: Source, progress: &mut dyn FnMut(f32)) -> Self {
        world.find_spawn();
        world.refresh_sky_darkening();
        Self::enter_new(world, source, spawn_player, stats::CREATE_WORLD, progress)
    }

    /// Open a saved world, or start one there. `seed` counts only for a new one; `name` replaces the
    /// stored name, as in Beta.
    pub fn open(saves_dir: &Path, folder: &str, name: &str, seed: i64) -> Result<Self> {
        Self::open_watched(saves_dir, folder, name, seed, &mut |_| {})
    }

    /// The same, telling how much of the land is ready, 0 to 1.
    pub fn open_watched(saves_dir: &Path, folder: &str, name: &str, seed: i64, progress: &mut dyn FnMut(f32)) -> Result<Self> {
        let (save, is_new) = WorldSave::open(saves_dir, folder, name, seed)?;
        let level = save.level();
        let player = save.player()?;
        let dimension = save.dimension()?;
        let unsaved = unsaved_terrain();
        let source: Source = Arc::new(move |seed, dimension| (unsaved(seed, dimension).0, Some(save.chunks(dimension))));
        if is_new {
            let mut game = Self::create(level.seed, source, progress);
            game.save();
            return Ok(game);
        }
        let (generator, store) = source(level.seed, dimension);
        let mut world = World::with_generator(level.seed, generator);
        world.seed_from_clock();
        (world.store, world.dimension) = (store, dimension.id());
        world.read_level(&level);
        let mut game = Self::enter_new(world, source, |world| {
            let Some(record) = player else { return spawn_player(world) };
            let mut player = player_from_record(&record);
            // Whoever left the game in bed gets up on loading.
            if player.is_sleeping() {
                load_near(world, player.x.floor() as i32, player.z.floor() as i32, 3);
                player::wake_up(&mut player, world, true, false);
            }
            player
        }, stats::LOAD_WORLD, progress);
        game.world.item_rand = unseeded::new_random();
        Ok(game)
    }

    /// Show a world for the first time: load the land around its spawn point, then bring in the player.
    fn enter_new(mut world: World, source: Source, player: impl FnOnce(&mut World) -> Entity, how: stats::StatId, progress: &mut dyn FnMut(f32)) -> Self {
        if let Some(store) = &world.store { world.maps.last_id = store.last_map(); }
        let mut workers = start_workers(&world);
        let centre = (world.spawn.0 >> 4, world.spawn.2 >> 4);
        load_square(&mut world, &mut workers, centre, ENTRY_RADIUS, progress);
        let mut game = Self::from_world(world, source, player);
        for id in [how, stats::START_GAME] { game.stats.add(id, 1); }
        game
    }

    /// Continue in a world that is already set up. `player` makes the player entity for it.
    pub fn from_world(mut world: World, source: Source, player: impl FnOnce(&mut World) -> Entity) -> Self {
        world.played_here = true;
        let mut player = player(&mut world);
        (player.player_mut().local, player.player_mut().dimension) = (true, world.dimension);
        let player_id = world.spawn_entity(player);
        let workers = start_workers(&world);
        Self {
            world, player_id, load_radius: MIN_LOAD_RADIUS, ticks: 0,
            input: Input::default(), steered: false, stats: stats::Stats::new(), unlocked: Vec::new(), clicks: player::Clicks::after_screen(),
            source, left_behind: HashMap::new(), workers, on_leave: None,
        }
    }

    /// Give the player the name he plays under, before the first tick. It is not in the save: tamed wolves know
    /// their owner by it.
    pub fn name_player(&mut self, name: &str) { if let Some(p) = self.player_mut() { p.player_mut().name = name.into(); } }

    /// The player, also as the body that leaves the world a second after death: the game goes on seeing through it.
    pub fn player(&self) -> Option<&Entity> { self.world.entity_or_departed(self.player_id) }
    pub fn player_mut(&mut self) -> Option<&mut Entity> { self.world.entity_mut(self.player_id) }

    pub fn player_chunk(&self) -> (i32, i32) {
        self.world.entity_or_departed(self.player_id).map_or((self.world.spawn.0 >> 4, self.world.spawn.2 >> 4), |p| {
            ((p.x / 16.0).floor() as i32, (p.z / 16.0).floor() as i32)
        })
    }

    /// Load everything within `radius` chunks before play starts, row by row along x, with light
    /// finished after each chunk. `progress` gets the share done before each, in whole percents.
    pub fn load_around_player(&mut self, radius: i32, progress: impl FnMut(f32)) {
        // Beta cuts the position towards zero here, not down.
        let centre = self.player().map_or(self.player_chunk(), |p| (p.x as i32 >> 4, p.z as i32 >> 4));
        load_square(&mut self.world, &mut self.workers, centre, radius, progress);
    }

    /// Turn the head by a mouse movement, at any time between ticks. Beta turns 0.15 degrees per unit.
    pub fn turn(&mut self, dx: f32, dy: f32) { if let Some(p) = self.player_mut() { p.turn(dx, dy); } }

    /// Note something the player did. The next tick deals with it.
    pub fn act(&mut self, action: input::Action) { self.input.actions.push(action); }

    /// One game tick, 1/20 s.
    pub fn tick(&mut self) { self.tick_watched(&mut |_, _| {}); }

    /// A tick that tells `watch` how far it is when the player changes the dimension in it.
    pub fn tick_watched(&mut self, watch: Watch) {
        self.ticks += 1;
        if !self.steered { input::run(&mut self.world, self.player_id, &mut self.clicks, &mut self.input); }
        self.stream_chunks();
        if self.world.weather.flash > 0 { self.world.weather.flash -= 1; }
        let difficulty = self.world.difficulty;
        if let Some(turn) = self.world.update_entities() { self.travel_in_turn(turn, watch); }
        let world = &mut self.world;
        if !world.remote {
            (world.spawn_hostile, world.spawn_peaceful) = (difficulty > 0, true);
            world.tick();
        }
        world.difficulty = difficulty;
        if let Some((x, y, z)) = world.entity_or_departed(self.player_id).map(|p| (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)) {
            world.display_ticks(x, y, z);
        }
        catch_up_light(world);
        self.count_stats();
    }

    fn count_stats(&mut self) {
        // An earlier body still earns: its arrows may kill after the player has a new one.
        for e in self.world.entities.iter_mut().chain(&mut self.world.departed).filter(|e| e.is_player()) {
            let p = e.player_mut();
            if !p.local { continue; }
            for (id, n) in p.stats.take() { self.unlocked.extend(self.stats.add(id, n)); }
        }
    }

    // --- between dimensions ---

    /// Go through a portal: into the Nether, or out of it, arriving at the nearest portal there or a
    /// new one.
    pub fn travel(&mut self) { self.travel_watched(&mut |_, _| {}); }

    pub fn travel_watched(&mut self, watch: Watch) {
        if let Some(left) = self.pass_portal(watch) { self.leave_behind(left); }
    }

    /// Travel in the middle of a tick, at the player's turn. The old dimension is saved as it is then. After that
    /// he finishes his tick in the new one, and only then the rest of the old one has its turn.
    fn travel_in_turn(&mut self, turn: usize, watch: Watch) {
        if let Some(p) = self.player_mut() { p.player_mut().wants_travel = false; }
        let Some(mut left) = self.pass_portal(watch) else { return; };
        let id = self.player_id;
        // Beta hands a world the difficulty at the start of a tick, so until the next one it is peaceful here.
        self.world.difficulty = 0;
        self.world.with_entity(id, player::finish_tick);
        left.world.file_departed_player(id, &mut self.world);
        if let Some(player) = self.player().cloned() {
            left.world.follow_entity_ids(&self.world);
            std::mem::swap(&mut self.world.item_rand, &mut left.world.item_rand);
            let player = left.world.finish_round(turn, player);
            std::mem::swap(&mut self.world.item_rand, &mut left.world.item_rand);
            self.world.follow_entity_ids(&left.world);
            if let Some(p) = self.player_mut() { *p = player; }
        }
        self.leave_behind(left);
    }

    fn pass_portal(&mut self, watch: Watch) -> Option<Left> {
        let (to, at) = self.way_out(self.player()?);
        let left = self.enter(to, at, watch)?;
        // The dead are not led to a portal.
        if !self.player().is_some_and(|p| p.is_alive()) { return Some(left); }
        // Beta seeds the random of each arrival from the clock.
        let seed = unseeded::new_seed();
        // The search for a portal makes all the land it looks at. West and north of zero that is a row more
        // than the player arrived with.
        let chunks = |c: f64| (c.floor() as i32 - PORTAL_SEARCH) >> 4..=(c.floor() as i32 + PORTAL_SEARCH) >> 4;
        for cx in chunks(at[0]) {
            for cz in chunks(at[2]) { self.world.load_chunk(cx, cz); }
        }
        let feet = Teleporter::new(seed).arrive(&mut self.world, at);
        if let (Some([x, y, z]), Some(p)) = (feet, self.world.entity_mut(self.player_id)) {
            p.place(x, y, z, p.yaw, 0.0);
            (p.motion_x, p.motion_y, p.motion_z) = (0.0, 0.0, 0.0);
        }
        Some(left)
    }

    /// Where a portal takes this player. The dead are put there once and not twice, so less is added to their height.
    fn way_out(&self, p: &Entity) -> (Dimension, [f64; 3]) {
        let (to, mut at) = destination(self.world.rules(), [p.x, p.y, p.z]);
        if !p.is_alive() { at[1] = p.y + p.y_offset as f64; }
        (to, at)
    }

    /// Keep a dimension the player left if it is not in a save.
    fn leave_behind(&mut self, Left { mut world, saved }: Left) {
        self.world.events.extend(world.events.drain(..).filter(|e| matches!(e, Event::SaveFailed { .. } | Event::SaveConflict)));
        if !saved {
            world.forget_scheduled_ticks();
            self.left_behind.insert(world.rules(), world);
        }
    }

    /// Swap the world for another dimension of it, and take the player along to `at`, dead or alive.
    fn enter(&mut self, to: Dimension, at: [f64; 3], watch: Watch) -> Option<Left> {
        if let Some(hook) = &mut self.on_leave { hook(self.world.drain_events()); }
        self.world.remove_entity(self.player_id);
        let mut player = self.world.entity_or_departed(self.player_id).cloned()?;
        self.world.forget_entity(self.player_id);
        (player.dead, player.player_mut().gone) = (false, false);
        // Chunks still being made belong to the dimension that is left.
        self.workers = None;
        let next = match self.left_behind.remove(&to) {
            Some(mut world) => { world.follow_clock(&self.world); world }
            None => {
                let (generator, store) = (self.source)(self.world.seed, to);
                self.world.sibling(to, generator, store)
            }
        };
        let mut left = std::mem::replace(&mut self.world, next);
        // Items and maps belong to the whole game, not to one dimension.
        (self.world.maps, self.world.item_rand) = (std::mem::take(&mut left.maps), left.item_rand.clone());
        watch(Stage::SavingChunks, None);
        if player.is_alive() { left.note_departure(at[0], at[2]); }
        // Beta gives the new dimension its copy of the level first, so what this save adds to the size is lost.
        let size = left.store.as_ref().map(|s| s.size_on_disk());
        let saved = left.store.is_some() && left.save_chunks(true);
        if let (Some(store), Some(size)) = (&mut left.store, size) { store.set_size_on_disk(size); }
        player.set_position(at[0], at[1], at[2]);
        (player.prev_x, player.prev_y, player.prev_z) = (at[0], at[1], at[2]);
        let p = player.player_mut();
        // Keys held down on the way count again once they are pressed anew.
        (p.dimension, p.controls) = (to.id(), Default::default());
        self.workers = start_workers(&self.world);
        self.build_terrain((player.x, player.z), watch);
        self.world.spawn_entity(player);
        Some(Left { world: left, saved })
    }

    /// Bring a dead player back, beside the bed he last slept in, else at the world spawn. Dying where
    /// nobody can respawn leads to the overworld first.
    pub fn respawn(&mut self) { self.respawn_watched(&mut |_, _| {}); }

    pub fn respawn_watched(&mut self, watch: Watch) {
        self.count_stats();
        let here = self.world.rules();
        let home = respawn_dimension(here);
        if home != here {
            if let Some(p) = self.world.entity_or_departed(self.player_id) {
                let (_, at) = self.way_out(p);
                if let Some(left) = self.enter(home, at, watch) { self.leave_behind(left); }
            }
        }
        // The bed is looked at first, which loads the chunks around it.
        let bed = self.world.entity_or_departed(self.player_id).and_then(|p| p.player().spawn);
        if let Some((x, _, z)) = bed { load_near(&mut self.world, x, z, 3); }
        self.world.repair_spawn();
        self.world.sweep_dead_entities();
        // The body leaves the world by itself a second after death. Before that it stays for one more tick, as
        // an entity of its own: whoever chased the player still looks at it.
        self.world.remove_entity(self.player_id);
        let Some(body) = self.world.entity_or_departed(self.player_id).cloned() else { return; };
        let player = player::respawn(&mut self.world, &body);
        let at = (player.x, player.z);
        self.player_id = self.world.spawn_entity(player);
        self.build_terrain(at, watch);
    }

    /// Make the land around where the player will be before he sees it.
    fn build_terrain(&mut self, (x, z): (f64, f64), watch: Watch) {
        watch(Stage::BuildingTerrain, None);
        let centre = (x as i32 >> 4, z as i32 >> 4);
        load_square(&mut self.world, &mut self.workers, centre, ENTRY_RADIUS, |done| watch(Stage::BuildingTerrain, Some(done)));
        watch(Stage::Simulating, None);
    }

    /// Bring in chunks around the player, nearest first. As in Beta, every chunk stays until the player leaves
    /// the dimension: what lives, grows or is scheduled there goes on where it was when he comes back.
    fn stream_chunks(&mut self) {
        if self.world.remote { return; }
        let (px, pz) = self.player_chunk();
        if self.ticks % ANCHOR_PERIOD == 0 {
            for cx in px - ANCHOR_RADIUS..=px + ANCHOR_RADIUS {
                for cz in pz - ANCHOR_RADIUS..=pz + ANCHOR_RADIUS { self.world.load_chunk(cx, cz); }
            }
        }
        let radius = self.load_radius.max(MIN_LOAD_RADIUS);
        if self.load_radius == 0 { return; }
        let Some(workers) = &mut self.workers else { return; };
        for _ in 0..INSERTS_PER_TICK {
            let Some(chunk) = workers.next(false) else { break; };
            self.world.offer_generated(chunk);
        }
        if workers.pending() < REQUESTS_IN_FLIGHT {
            let side = -radius..=radius;
            let mut missing: Vec<_> = side.clone().flat_map(|dx| side.clone().map(move |dz| (dx * dx + dz * dz, px + dx, pz + dz)))
                .filter(|&(_, cx, cz)| !self.world.has_chunk(cx, cz) && !workers.is_waiting_for(cx, cz)).collect();
            missing.sort_unstable();
            for (_, cx, cz) in missing.into_iter().take(REQUESTS_IN_FLIGHT - workers.pending()) {
                if !self.world.load_saved_chunk(cx, cz) { workers.request(cx, cz); }
            }
        }
    }

    /// Write the level, the player and every changed chunk to the save. Returns false on failure.
    pub fn save(&mut self) -> bool {
        // What could not be saved on leaving a dimension gets another chance.
        self.left_behind.retain(|_, left| {
            let kept = left.store.is_some() && !left.save_land();
            self.world.events.extend(left.events.drain(..).filter(|e| matches!(e, Event::SaveFailed { .. } | Event::SaveConflict)));
            kept || left.store.is_none()
        });
        let left_unsaved = self.left_behind.values().any(|w| w.store.is_some());
        self.world.save_chunks(true) && !left_unsaved
    }

    /// Save everything on quitting, behind a loading screen.
    pub fn save_watched(&mut self, watch: Watch) -> bool {
        watch(Stage::SavingChunks, None);
        self.save()
    }

    /// Save a little in every frame of the pause menu. `first` as the menu opens. Returns true when nothing is
    /// left to write for now.
    pub fn save_step(&mut self, first: bool) -> bool { self.world.save_step(first) }
}

pub fn start_workers(world: &World) -> Option<ChunkWorkers> {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
    world.generator.clone().map(|g| ChunkWorkers::new(g, threads))
}

/// Load the chunks at the four corners of a square, `far` blocks each way.
pub fn load_near(world: &mut World, x: i32, z: i32, far: i32) {
    for (dx, dz) in [(-far, -far), (far, -far), (-far, far), (far, far)] { world.load_chunk((x + dx) >> 4, (z + dz) >> 4); }
}

/// Load a square of chunks and settle its light. `progress` gets the share done.
pub fn load_square(world: &mut World, workers: &mut Option<ChunkWorkers>, (px, pz): (i32, i32), radius: i32, mut progress: impl FnMut(f32)) {
    let side = radius * 2 + 1;
    let wanted: Vec<_> = (0..side * side).map(|i| (px - radius + i / side, pz - radius + i % side)).collect();
    if let Some(workers) = workers {
        for &(cx, cz) in &wanted {
            if !world.has_chunk(cx, cz) { workers.request(cx, cz); }
        }
    }
    // Chunks that were asked for before come first, in an order of their own.
    let mut made = HashMap::new();
    for (i, &(cx, cz)) in wanted.iter().enumerate() {
        progress((i * 100 / wanted.len()) as f32 / 100.0);
        if let Some(workers) = workers {
            while workers.is_waiting_for(cx, cz) {
                let Some(chunk) = workers.next(true) else { break };
                made.insert((chunk.x, chunk.z), chunk);
            }
        }
        match made.remove(&(cx, cz)) {
            Some(chunk) => world.offer_generated(chunk),
            None => { world.load_chunk(cx, cz); }
        }
        world.finish_lighting();
    }
}

/// A fresh player on the spawn point, moved up until nothing is in the way.
pub fn spawn_player(world: &mut World) -> Entity {
    let (x, y, z) = world.spawn;
    world.load_chunk(x >> 4, z >> 4);
    let mut player = crate::entity::new_player("Player");
    player.place(x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5, 0.0, 0.0);
    player.rise_clear(world);
    player.yaw = -180.0;
    player
}

/// Nether terrain. The real generator is one object used in turns: making a chunk reseeds its random,
/// populating carries on from wherever that stands. Here chunks are made on any thread by spare
/// generators, and the random each one ends with is put in place when the chunk enters the world.
pub struct Nether {
    seed: i64,
    /// The random that populating carries on with.
    live: Mutex<JavaRandom>,
    spare: Mutex<Vec<NetherGenerator>>,
    /// Random left behind by chunks made but not entered yet.
    after: Mutex<HashMap<(i32, i32), JavaRandom>>,
}

/// The data stays usable if a thread panicked while holding the lock.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Nether {
    pub fn new(seed: i64) -> Self {
        Self { seed, live: Mutex::new(NetherGenerator::new(seed).rand().clone()), spare: Mutex::default(), after: Mutex::default() }
    }
}

impl Generator for Nether {
    fn generate(&self, cx: i32, cz: i32) -> Chunk {
        let spare = lock(&self.spare).pop();
        let mut generator = spare.unwrap_or_else(|| NetherGenerator::new(self.seed));
        let blocks = generator.generate(cx, cz);
        lock(&self.after).insert((cx, cz), generator.rand().clone());
        lock(&self.spare).push(generator);
        Chunk::from_blocks(cx, cz, blocks)
    }

    fn entered(&self, cx: i32, cz: i32) {
        if let Some(rand) = lock(&self.after).remove(&(cx, cz)) { *lock(&self.live) = rand; }
    }

    /// Locked for one draw at a time: a feature may load chunks, which enter and populate in turn.
    fn populate(&self, world: &mut World, cx: i32, cz: i32) {
        nether::populate(world, &mut |bound| lock(&self.live).next_i32_bound(bound), cx, cz);
    }

    fn lights_new_chunks(&self) -> bool { false }

    fn climate(&self, _x: i32, _z: i32) -> Climate { Climate::default() }
}

/// Overworld terrain.
pub struct Overworld(crate::worldgen::OverworldGenerator);

impl Overworld {
    pub fn new(seed: i64) -> Self { Self(crate::worldgen::OverworldGenerator::new(seed)) }
}

impl Generator for Overworld {
    fn generate(&self, cx: i32, cz: i32) -> Chunk { Chunk::from_blocks(cx, cz, self.0.generate_chunk(cx, cz)) }
    /// The adapter lives with the blocks because saplings use it too.
    fn populate(&self, world: &mut World, cx: i32, cz: i32) {
        crate::populate::populate(&self.0, &mut crate::block::glue::LiveWorld(world), cx, cz);
    }
    fn climate(&self, x: i32, z: i32) -> Climate {
        let biome = self.0.biomes.biome_at(x, z);
        Climate { snows: biome.has_snow(), rains: biome.has_rain() }
    }
    fn habitat(&self, cx: i32, cz: i32) -> crate::entity::spawner::Habitat {
        use crate::{entity::spawner::Habitat, worldgen::BetaBiome};
        match self.0.biomes.biome_at(cx * 16, cz * 16) {
            BetaBiome::Forest | BetaBiome::Taiga => Habitat::Woods,
            _ => Habitat::Common,
        }
    }
}

/// One populated chunk with its light, made in a small throwaway world.
/// For the worldgen harness and the old server.
pub fn finished_chunk(seed: i64, cx: i32, cz: i32) -> Chunk {
    let mut world = World::with_generator(seed, Arc::new(Overworld::new(seed)));
    // Lava springs draw from the world's random, which Beta seeds from the clock. A fixed one lets
    // tools/test_worldgen_parity.py compare the result.
    world.rand = JavaRandom::new(42);
    for x in cx - 1..=cx + 1 {
        for z in cz - 1..=cz + 1 {
            world.load_chunk(x, z);
            // Features look at light, so it has to be settled before the next chunk populates.
            world.finish_lighting();
        }
    }
    world.remove_chunk(cx, cz).unwrap_or_else(|| Chunk::new(cx, cz))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat stone with a sand top, so tests are quick.
    struct Flat;
    impl Generator for Flat {
        fn generate(&self, cx: i32, cz: i32) -> Chunk {
            let blocks = (0..crate::world::CHUNK_BLOCK_COUNT).map(|i| match i & 127 { 0..=62 => 1, 63 => 12, _ => 0 }).collect();
            Chunk::from_blocks(cx, cz, blocks)
        }
        fn populate(&self, _: &mut World, _: i32, _: i32) {}
        fn climate(&self, _: i32, _: i32) -> Climate { Climate { snows: false, rains: true } }
    }

    fn flat() -> Source {
        Arc::new(|seed, dimension| match dimension {
            Dimension::Nether => (Arc::new(Nether::new(seed)), None),
            _ => (Arc::new(Flat), None),
        })
    }

    #[test]
    fn player_starts_on_the_ground_with_nothing_given() {
        let game = Game::with_source(5, flat());
        assert_eq!(game.world.spawn, (0, 64, 0));
        let p = game.player().unwrap();
        assert!(p.is_player());
        assert_eq!(p.bounding_box().min_y, 65.0, "{}", p.bounding_box().min_y);
    }

    #[test]
    fn chunks_stream_in_and_light_settles() {
        let mut game = Game::with_source(5, flat());
        game.load_around_player(3, |_| {});
        assert_eq!(game.world.pending_light(), 0);
        for _ in 0..200 { game.tick(); std::thread::sleep(std::time::Duration::from_millis(1)); }
        assert!(game.world.chunks.len() >= 441, "{}", game.world.chunks.len());
        assert_eq!(game.world.time, 200);
        assert_eq!(game.world.sky_light(3, 64, 3), 15);
        assert_eq!(game.world.sky_light(3, 62, 3), 0);
        assert!(game.world.chunks[&(0, 0)].populated);
    }

    use crate::input::{Action, Button, WindowAction};
    use crate::item::ItemStack;

    /// A game with the player on flat ground, looking straight down, and the mouse free.
    fn looking_down() -> Game {
        let mut game = Game::with_source(5, flat());
        (game.load_radius, game.world.spawn_peaceful) = (0, false);
        for _ in 0..30 { game.tick(); }
        game.player_mut().unwrap().pitch = 90.0;
        game
    }

    #[test]
    fn a_line_left_in_another_dimension_is_wound_in_before_the_next_cast() {
        let mut game = looking_down();
        let rod = ItemStack::new(346, 1, 0);
        game.player_mut().unwrap().player_mut().inventory.set_selected(Some(rod));
        let click = |game: &mut Game| {
            game.act(Action::Press(Button::Right));
            game.tick();
            let p = game.player().unwrap().player();
            (p.fishing_hook.is_some(), p.held().unwrap().damage)
        };
        assert_eq!(click(&mut game), (true, 0));
        for _ in 0..20 { game.tick(); }
        game.travel();
        assert_eq!(click(&mut game), (false, 2)); // It lay on the ground, which costs two.
        assert_eq!(click(&mut game), (true, 2));
    }

    #[test]
    fn holding_the_button_digs_and_the_drop_is_picked_up() {
        let mut game = looking_down();
        game.act(Action::Press(Button::Left));
        game.input.left_held = true;
        // Sand by hand takes 15 ticks, and one more to pick the spot.
        for n in 1..=16 {
            assert_eq!(game.world.block_id(0, 63, 0), 12, "tick {n}");
            game.tick();
        }
        assert_eq!(game.world.block_id(0, 63, 0), 0);
        game.input.left_held = false;
        for _ in 0..40 { game.tick(); }
        let held: Vec<_> = game.player().unwrap().player().inventory.slots.iter().flatten().map(|s| (s.id, s.count)).collect();
        assert_eq!(held, [(12, 1)]);
        assert_eq!(game.stats.get(crate::stats::mined(12).unwrap()), 1);
    }

    #[test]
    fn a_window_takes_the_mouse_until_it_closes() {
        let mut game = looking_down();
        game.player_mut().unwrap().player_mut().inventory.slots[0] = Some(ItemStack::new(1, 4, 0));
        game.act(Action::OpenInventory);
        game.tick();
        assert!(game.player().unwrap().player().window.is_some());
        // The first hotbar slot of the player's own window is 36. Then a click on the world, which must not count.
        game.act(Action::Window(WindowAction::Click { slot: 36, button: 0, shift: false }));
        game.act(Action::Press(Button::Left));
        game.tick();
        assert_eq!(game.player().unwrap().player().inventory.slots[0], None);
        assert!(!game.player().unwrap().player().swinging);
        game.act(Action::Window(WindowAction::Close));
        game.tick();
        let thrown: i32 = game.world.entities.iter().filter_map(|e| match &e.kind { crate::entity::EntityKind::Item(i) => Some(i.stack.count as i32), _ => None }).sum();
        assert_eq!((game.player().unwrap().player().window.is_none(), thrown), (true, 4));
    }

    #[test]
    fn a_portal_leads_to_the_nether_and_back() {
        let mut game = Game::with_source(5, flat());
        game.load_around_player(2, |_| {});
        game.world.time = 700;
        game.world.set_block_id(3, 70, 3, 4);
        // Wait out the first cooldown, then stand in portal blocks for as long as it takes.
        for _ in 0..25 { game.tick(); }
        let stand = |game: &mut Game| {
            let mut ticks = 0;
            let from = game.world.rules();
            while game.world.rules() == from && ticks < 200 {
                let p = game.player().unwrap();
                let (x, y, z) = (p.x.floor() as i32, p.bounding_box().min_y.floor() as i32, p.z.floor() as i32);
                game.world.editing_blocks = true;
                game.world.set_block_id(x, y, z, 90);
                game.world.editing_blocks = false;
                game.tick();
                ticks += 1;
            }
            ticks
        };
        assert_eq!(stand(&mut game), 82);
        assert_eq!((game.world.rules(), game.world.dimension), (Dimension::Nether, -1));
        assert!((807..=809).contains(&game.world.time), "{}", game.world.time);
        assert!(!game.world.has_sky());

        // Step out so the portal can act again, then go back. What was built at home is still there.
        game.tick();
        assert_eq!(game.player().unwrap().player().portal.cooldown, 10, "arrives inside a portal");
        game.player_mut().unwrap().player_mut().portal.cooldown = 0;
        stand(&mut game);
        assert_eq!(game.world.rules(), Dimension::Overworld);
        assert_eq!(game.world.block_id(3, 70, 3), 4);
        assert_eq!(game.world.entities.iter().filter(|e| e.is_player()).count(), 1);
    }

    #[test]
    fn rain_darkens_the_sky_only_after_the_first_tick_in_a_dimension() {
        let mut game = Game::with_source(5, flat());
        game.world.time = 6000;
        let w = &mut game.world.weather;
        (w.raining, w.rain_time, w.thundering, w.thunder_time) = (true, 9000, true, 9000);
        game.travel();
        game.travel();
        assert!(game.world.weather.is_thundering());
        assert_eq!(game.world.sky_darkening, 0);
        game.tick();
        assert!(game.world.sky_darkening > 3);
    }

    #[test]
    fn every_load_and_every_dimension_gets_new_randoms() {
        let randoms = |g: &Game| (g.world.rand.seed_state(), g.world.tick_seed, g.world.item_rand.seed_state());
        let (mut a, b) = (Game::with_source(5, flat()), Game::with_source(5, flat()));
        let (first, second) = (randoms(&a), randoms(&b));
        assert!(first.0 != second.0 && first.1 != second.1 && first.2 != second.2);
        a.travel();
        let nether = World::with_seed(5);
        assert_ne!(a.world.tick_seed, nether.tick_seed);
        assert_eq!(a.world.item_rand.seed_state(), first.2, "items share one random in all dimensions");
    }

    /// Some of the land a player asked for is still being made when he respawns or a square is loaded.
    #[test]
    fn terrain_made_ahead_never_replaces_a_saved_chunk() {
        struct OneChunk;
        impl ChunkStore for OneChunk {
            fn load(&mut self, cx: i32, cz: i32) -> Result<Option<crate::world::ChunkBundle>> {
                let mut chunk = Chunk::new(cx, cz);
                (chunk.populated, chunk.blocks[0]) = (true, 41);
                Ok([(3, 0), (1, 1)].contains(&(cx, cz)).then_some(crate::world::ChunkBundle { chunk, entities: vec![], tile_entities: vec![], needs_sky_light: false }))
            }
            fn save_chunk(&mut self, _: &World, _: i32, _: i32) -> Result<()> { Ok(()) }
            fn save_level(&mut self, _: &World) -> Result<()> { Ok(()) }
        }
        let mut world = World::with_generator(5, flat()(5, Dimension::Overworld).0);
        world.store = Some(Box::new(OneChunk));
        let mut workers = start_workers(&world);
        for at in [(3, 0), (1, 1), (9, 9)] { workers.as_mut().unwrap().request(at.0, at.1); }
        load_square(&mut world, &mut workers, (0, 0), 1, |_| {});
        assert_eq!(world.block_id(16, 0, 16), 41);
        assert_eq!(world.chunks.len(), 9, "only the square is loaded");
        world.load_chunk(3, 0);
        assert_eq!(world.block_id(48, 0, 0), 41);
    }

    #[test]
    fn land_that_could_not_be_saved_on_leaving_is_saved_later() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        #[derive(Clone, Default)]
        struct Disk { broken: Arc<AtomicBool>, saved: Arc<Mutex<Vec<(i32, i32, i32)>>> }
        impl ChunkStore for Disk {
            fn load(&mut self, _: i32, _: i32) -> Result<Option<crate::world::ChunkBundle>> { Ok(None) }
            fn save_chunk(&mut self, world: &World, cx: i32, cz: i32) -> Result<()> {
                if self.broken.load(Relaxed) { return Err(crate::MelonError::Message("disk full".into())); }
                self.saved.lock().unwrap().push((world.dimension, cx, cz));
                Ok(())
            }
            fn save_level(&mut self, _: &World) -> Result<()> { Ok(()) }
        }
        let disk = Disk::default();
        let (given, land) = (disk.clone(), flat());
        let mut game = Game::with_source(5, Arc::new(move |seed, d| (land(seed, d).0, Some(Box::new(given.clone())))));
        game.world.set_block_raw(1, 100, 1, 41, 0);
        disk.broken.store(true, Relaxed);
        game.travel();
        assert!(game.world.drain_events().contains(&Event::SaveFailed { error: "disk full".into() }));
        assert!(!game.save());
        assert!(disk.saved.lock().unwrap().is_empty());
        disk.broken.store(false, Relaxed);
        assert!(game.save());
        assert!(disk.saved.lock().unwrap().contains(&(0, 0, 0)));
        assert!(game.left_behind.is_empty(), "and it is loaded from there again");
    }

    #[test]
    #[should_panic(expected = "the generator failed at chunk 2,3")]
    fn a_worker_that_dies_is_not_waited_for() {
        struct Broken;
        impl Generator for Broken {
            fn generate(&self, _: i32, _: i32) -> Chunk { panic!("no terrain today") }
            fn populate(&self, _: &mut World, _: i32, _: i32) {}
            fn climate(&self, _: i32, _: i32) -> Climate { Climate::default() }
        }
        let mut workers = ChunkWorkers::new(Arc::new(Broken), 2);
        workers.request(2, 3);
        workers.next(true);
    }

    /// Nether land with lava on the last column of every chunk, and places for fire beside it.
    struct LavaEdge(Nether);
    impl Generator for LavaEdge {
        fn generate(&self, cx: i32, cz: i32) -> Chunk {
            self.0.generate(cx, cz);
            let blocks = (0..crate::world::CHUNK_BLOCK_COUNT).map(|i| match (i >> 11, i & 1) { (15, _) => 11, (_, 0) => 87, _ => 0 }).collect();
            Chunk::from_blocks(cx, cz, blocks)
        }
        fn entered(&self, cx: i32, cz: i32) { self.0.entered(cx, cz); }
        fn populate(&self, world: &mut World, cx: i32, cz: i32) { self.0.populate(world, cx, cz); }
        fn climate(&self, x: i32, z: i32) -> Climate { self.0.climate(x, z) }
    }

    #[test]
    fn a_nether_feature_can_load_the_next_chunk() {
        let mut world = World::with_generator(5, Arc::new(LavaEdge(Nether::new(5))));
        world.dimension = Dimension::Nether.id();
        for cz in 0..40 {
            for cx in 0..2 { world.load_chunk(cx, cz); }
        }
        // Fire was set beside the lava, which then looked for water across the border.
        assert!((0..40).any(|cz| world.has_chunk(2, cz)));
    }

    #[test]
    fn dying_in_the_nether_leads_home() {
        let mut game = Game::with_source(5, flat());
        let (mut stages, mut shares) = (Vec::new(), Vec::new());
        let left = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = left.clone();
        game.on_leave = Some(Box::new(move |events| seen.lock().unwrap().extend(events)));
        game.world.events.push(Event::BlockChanged { x: 1, y: 2, z: 3 });
        game.travel_watched(&mut |stage, done| match done { None => stages.push(stage), Some(done) => shares.push(done) });
        assert_eq!(left.lock().unwrap().last(), Some(&Event::BlockChanged { x: 1, y: 2, z: 3 }));
        assert_eq!(stages, [Stage::SavingChunks, Stage::BuildingTerrain, Stage::Simulating]);
        assert_eq!((shares.len(), shares[0], shares[3], shares[288]), (289, 0.0, 0.01, 0.99));
        assert_eq!(game.world.rules(), Dimension::Nether);
        // At once, with the body still there, and after it is gone.
        for wait in [0, 1, 19, 20, 21, 40] {
            if game.world.rules() == Dimension::Overworld { game.travel(); }
            let id = game.player_id;
            game.world.with_entity(id, |p, w| p.hurt(w, None, 100));
            for _ in 0..wait { game.tick(); }
            game.respawn();
            assert_eq!(game.world.rules(), Dimension::Overworld);
            let p = game.player().unwrap();
            assert_eq!((p.dead, p.living.health, p.player().dimension), (false, 20, 0), "{wait} ticks after death");
            game.tick();
            assert_eq!(game.world.players().count(), 1);
            assert_eq!(game.world.entities.iter().filter(|e| e.is_player()).count(), 1);
            assert!(game.world.departed.len() <= 1, "bodies pile up");
        }
    }
}
