//! One running single-player world: owns the world and the local player, loads chunks around the
//! player and runs everything in Beta's order. What blocks, items and creatures do lives with them.

use crate::dimension::travel::{destination, portal_pitch, respawn_dimension, PortalTimer, Teleporter};
use crate::dimension::{Dimension, NetherGenerator};
use crate::entity::{Entity, EntityKind};
use crate::java_random::JavaRandom;
use crate::save::{player_from_record, WorldSave};
use crate::world::{Chunk, ChunkStore, ChunkWorkers, Climate, Generator, World};
use crate::Result;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Every so many ticks the chunks right around the player are loaded without waiting for workers.
const ANCHOR_PERIOD: u64 = 30;
const ANCHOR_RADIUS: i32 = 2;
/// Random ticks reach 9 chunks, and populating a chunk needs one more around it.
const MIN_LOAD_RADIUS: i32 = 10;
/// Chunks stay loaded until they are this much further away than the load radius.
const KEEP_MARGIN: i32 = 4;
/// Chunks added, dropped and asked for per tick, so a tick stays short.
const INSERTS_PER_TICK: usize = 4;
const UNLOADS_PER_TICK: usize = 4;
const REQUESTS_IN_FLIGHT: usize = 32;
/// Beta does one batch of light per drawn frame. This many per tick keeps up with chunk loading.
const LIGHT_BATCHES_PER_TICK: usize = 20;

/// Chunks loaded each way around the player before a world is shown.
const ENTRY_RADIUS: i32 = 8;

/// Where the chunks of a dimension come from: its terrain, and its part of the save if there is one.
pub type Source = Arc<dyn Fn(i64, Dimension) -> (Arc<dyn Generator>, Option<Box<dyn ChunkStore>>) + Send + Sync>;

/// Terrain of this seed that is not saved anywhere.
pub fn unsaved_terrain() -> Source {
    Arc::new(|seed, dimension| match dimension {
        Dimension::Nether => (Arc::new(Nether::new(seed)), None),
        _ => (Arc::new(Overworld::new(seed)), None),
    })
}

pub struct Game {
    pub world: World,
    /// Entity ID of the local player.
    pub player_id: i32,
    /// The local player's contact with portals.
    pub portal: PortalTimer,
    /// How far chunks are loaded, in chunks.
    pub load_radius: i32,
    pub ticks: u64,
    source: Source,
    /// Dimensions the player left. Only kept when there is no save to load them from again.
    left_behind: HashMap<Dimension, World>,
    workers: Option<ChunkWorkers>,
}

impl Game {
    /// A new, unsaved overworld for this seed, with the player standing at its spawn point.
    pub fn new(seed: i64) -> Self { Self::with_source(seed, unsaved_terrain()) }

    pub fn with_source(seed: i64, source: Source) -> Self {
        let (generator, store) = source(seed, Dimension::Overworld);
        let mut world = World::with_generator(seed, generator);
        world.store = store;
        world.find_spawn();
        world.refresh_sky_darkening();
        Self::from_world(world, source, spawn_player)
    }

    /// Open a saved world, or start one there. `seed` counts only for a new one; `name` replaces the
    /// stored name, as in Beta.
    pub fn open(saves_dir: &Path, folder: &str, name: &str, seed: i64) -> Result<Self> {
        let (save, is_new) = WorldSave::open(saves_dir, folder, name, seed)?;
        let level = save.level();
        let player = save.player()?;
        let dimension = save.dimension()?;
        let unsaved = unsaved_terrain();
        let source: Source = Arc::new(move |seed, dimension| (unsaved(seed, dimension).0, Some(save.chunks(dimension))));
        if is_new {
            let mut game = Self::with_source(level.seed, source);
            game.save();
            return Ok(game);
        }
        let (generator, store) = source(level.seed, dimension);
        let mut world = World::with_generator(level.seed, generator);
        (world.store, world.dimension) = (store, dimension.id());
        world.read_level(&level);
        Ok(Self::from_world(world, source, |world| player.map_or_else(|| spawn_player(world), |p| player_from_record(&p))))
    }

    /// Continue in a world that is already set up. `player` makes the player entity for it.
    pub fn from_world(mut world: World, source: Source, player: impl FnOnce(&mut World) -> Entity) -> Self {
        let player = player(&mut world);
        let player_id = world.spawn_entity(player);
        let workers = start_workers(&world);
        Self {
            world, player_id, portal: PortalTimer::default(), load_radius: MIN_LOAD_RADIUS, ticks: 0,
            source, left_behind: HashMap::new(), workers,
        }
    }

    pub fn player(&self) -> Option<&Entity> { self.world.entity(self.player_id) }
    pub fn player_mut(&mut self) -> Option<&mut Entity> { self.world.entity_mut(self.player_id) }

    pub fn player_chunk(&self) -> (i32, i32) {
        self.player().map_or((self.world.spawn.0 >> 4, self.world.spawn.2 >> 4), |p| {
            ((p.x / 16.0).floor() as i32, (p.z / 16.0).floor() as i32)
        })
    }

    /// Load everything within `radius` chunks before play starts, row by row along x, with light
    /// finished after each chunk. `progress` gets the share done, 0 to 1.
    pub fn load_around_player(&mut self, radius: i32, mut progress: impl FnMut(f32)) {
        // Beta cuts the position towards zero here, not down.
        let (px, pz) = self.player().map_or(self.player_chunk(), |p| (p.x as i32 >> 4, p.z as i32 >> 4));
        let side = radius * 2 + 1;
        let wanted: Vec<_> = (0..side * side).map(|i| (px - radius + i / side, pz - radius + i % side)).collect();
        if let Some(workers) = &mut self.workers {
            for &(cx, cz) in &wanted {
                if !self.world.has_chunk(cx, cz) { workers.request(cx, cz); }
            }
        }
        for (i, &(cx, cz)) in wanted.iter().enumerate() {
            let made = match &mut self.workers {
                Some(w) if w.is_waiting_for(cx, cz) => w.next(true),
                _ => None,
            };
            match made {
                Some(chunk) if !self.world.has_chunk(cx, cz) && !self.world.load_saved_chunk(cx, cz) => self.world.insert_generated(chunk),
                _ => { self.world.load_chunk(cx, cz); }
            }
            self.world.finish_lighting();
            progress((i + 1) as f32 / wanted.len() as f32);
        }
    }

    /// One game tick, 1/20 s.
    pub fn tick(&mut self) {
        self.ticks += 1;
        self.stream_chunks();
        if self.world.weather.flash > 0 { self.world.weather.flash -= 1; }
        let travels = !self.world.remote && self.tick_portal();
        self.world.update_entities();
        if self.touches_portal() { self.portal.touch(); }
        if travels { self.travel(); }
        let world = &mut self.world;
        if !world.remote {
            (world.spawn_hostile, world.spawn_peaceful) = (world.difficulty > 0, true);
            world.tick();
        }
        if let Some((x, y, z)) = world.entity(self.player_id).map(|p| (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)) {
            world.display_ticks(x, y, z);
        }
        for _ in 0..LIGHT_BATCHES_PER_TICK {
            if !world.update_lighting() { break; }
        }
    }

    // --- between dimensions ---

    /// Run the portal timer. Returns true if the player leaves this tick.
    fn tick_portal(&mut self) -> bool {
        let step = self.portal.tick();
        let id = self.player_id;
        if step.interrupts {
            // Get off whatever is ridden.
            if let Some(vehicle) = self.world.entity_mut(id).and_then(|p| p.vehicle.take()) {
                if let Some(v) = self.world.entity_mut(vehicle) { v.rider = None; }
            }
        }
        for (heard, name) in [(step.trigger_sound, "portal.trigger"), (step.travel, "portal.travel")] {
            if !heard { continue; }
            if let Some(p) = self.world.entity_mut(id) {
                let (x, y, z, pitch) = (p.x, p.y, p.z, portal_pitch(&mut p.rand));
                self.world.play_sound(x, y, z, name, 1.0, pitch);
            }
        }
        step.travel
    }

    fn touches_portal(&self) -> bool {
        const PORTAL: u8 = 90;
        let Some(p) = self.player().filter(|p| !p.dead && p.rider.is_none() && p.vehicle.is_none()) else { return false; };
        let b = p.bounding_box();
        let cells = |lo: f64, hi: f64| (lo + 0.001).floor() as i32..=(hi - 0.001).floor() as i32;
        cells(b.min_x, b.max_x).any(|x| cells(b.min_y, b.max_y).any(|y| {
            cells(b.min_z, b.max_z).any(|z| self.world.block_id(x, y, z) == PORTAL)
        }))
    }

    /// Go through a portal: into the Nether, or out of it, arriving at the nearest portal there or a
    /// new one.
    pub fn travel(&mut self) {
        let Some(p) = self.player() else { return; };
        let (to, at) = destination(self.world.rules(), [p.x, p.y, p.z]);
        self.enter(to, at);
        // Beta seeds the random of each arrival from the clock.
        let seed = self.world.rand.clone().next_long();
        let feet = Teleporter::new(seed).arrive(&mut self.world.reactor(), at);
        if let (Some([x, y, z]), Some(p)) = (feet, self.world.entity_mut(self.player_id)) {
            let y = y + p.y_offset as f64;
            p.set_position(x, y, z);
            (p.motion_x, p.motion_y, p.motion_z, p.pitch) = (0.0, 0.0, 0.0, 0.0);
        }
    }

    /// Swap the world for another dimension of it, and take the player along to `at`.
    fn enter(&mut self, to: Dimension, at: [f64; 3]) {
        let from = self.world.rules();
        let Some(mut player) = self.world.forget_entity(self.player_id) else { return; };
        (player.vehicle, player.rider) = (None, None);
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
        if left.store.is_some() {
            left.save_chunks(true);
        } else {
            left.forget_scheduled_ticks();
            self.left_behind.insert(from, left);
        }
        player.set_position(at[0], at[1], at[2]);
        self.world.spawn_entity(player);
        self.workers = start_workers(&self.world);
        self.load_around_player(ENTRY_RADIUS, |_| {});
    }

    /// Bring a dead player back, at the bed spot if one is given, else at the world spawn. Dying where
    /// nobody can respawn leads to the overworld first.
    pub fn respawn(&mut self, bed: Option<[f64; 3]>) {
        let here = self.world.rules();
        let home = respawn_dimension(here);
        if home != here {
            if let Some(p) = self.player() {
                let (_, at) = destination(here, [p.x, p.y, p.z]);
                self.enter(home, at);
            }
        }
        self.world.repair_spawn();
        self.world.sweep_dead_entities();
        self.world.forget_entity(self.player_id);
        let mut player = spawn_player(&mut self.world);
        if let Some([x, y, z]) = bed { player.set_position(x, y + player.y_offset as f64, z); }
        player.id = self.player_id;
        self.world.spawn_entity(player);
        self.portal = PortalTimer::default();
        self.load_around_player(ENTRY_RADIUS, |_| {});
    }

    /// Bring in chunks around the player, nearest first, and drop those far behind.
    fn stream_chunks(&mut self) {
        if self.world.remote { return; }
        let (px, pz) = self.player_chunk();
        if self.ticks % ANCHOR_PERIOD == 0 {
            for cx in px - ANCHOR_RADIUS..=px + ANCHOR_RADIUS {
                for cz in pz - ANCHOR_RADIUS..=pz + ANCHOR_RADIUS { self.world.load_chunk(cx, cz); }
            }
        }
        let radius = self.load_radius.max(MIN_LOAD_RADIUS);
        let Some(workers) = &mut self.workers else { return; };
        for _ in 0..INSERTS_PER_TICK {
            let Some(chunk) = workers.next(false) else { break; };
            if !self.world.has_chunk(chunk.x, chunk.z) { self.world.insert_generated(chunk); }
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
        // Without a save, dropping a chunk would lose what the player built there.
        if self.world.store.is_some() {
            self.world.unload_far_chunks(&[(px, pz)], radius + KEEP_MARGIN, UNLOADS_PER_TICK);
        }
    }

    /// Write the level, the player and every changed chunk to the save. Returns false on failure.
    pub fn save(&mut self) -> bool { self.world.save_chunks(true) }
}

fn start_workers(world: &World) -> Option<ChunkWorkers> {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
    world.generator.clone().map(|g| ChunkWorkers::new(g, threads))
}

/// A fresh player on the spawn point, moved up until nothing is in the way.
// SWARM-STUB: agent 5 (player) builds the real player entity.
pub fn spawn_player(world: &mut World) -> Entity {
    let (x, y, z) = world.spawn;
    for cx in (x >> 4) - 1..=(x >> 4) + 1 {
        for cz in (z >> 4) - 1..=(z >> 4) + 1 { world.load_chunk(cx, cz); }
    }
    let mut player = Entity { kind: EntityKind::Player, width: 0.6, height: 1.8, y_offset: 1.62, ..Entity::default() };
    let mut at = y as f64 + 1.0;
    loop {
        player.set_position(x as f64 + 0.5, at, z as f64 + 0.5);
        if at <= 0.0 || world.collision_boxes(&player.bounding_box()).is_empty() { break; }
        at += 1.0;
    }
    player
}

/// Nether terrain. The real generator is one object used in turns: making a chunk reseeds its random,
/// populating carries on from wherever that stands. Here chunks are made on any thread by spare
/// generators, and the random each one ends with is put in place when the chunk enters the world.
pub struct Nether {
    seed: i64,
    /// The one that populates.
    live: Mutex<NetherGenerator>,
    spare: Mutex<Vec<NetherGenerator>>,
    /// Random left behind by chunks made but not entered yet.
    after: Mutex<HashMap<(i32, i32), JavaRandom>>,
}

/// The data stays usable if a thread panicked while holding the lock.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Nether {
    pub fn new(seed: i64) -> Self {
        Self { seed, live: Mutex::new(NetherGenerator::new(seed)), spare: Mutex::default(), after: Mutex::default() }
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
        if let Some(rand) = lock(&self.after).remove(&(cx, cz)) { *lock(&self.live).rand() = rand; }
    }

    fn populate(&self, world: &mut World, cx: i32, cz: i32) { lock(&self.live).populate(&mut world.reactor(), cx, cz); }

    fn lights_new_chunks(&self) -> bool { false }

    fn climate(&self, _x: i32, _z: i32) -> Climate { Climate::default() }
}

/// Overworld terrain.
// SWARM-STUB: bridges to the old generator functions. Agent 1 (worldgen) brings the real one.
pub struct Overworld { seed: i64, biomes: crate::worldgen::BiomeSource }

impl Overworld {
    pub fn new(seed: i64) -> Self { Self { seed, biomes: crate::worldgen::BiomeSource::new(seed) } }

    fn biome(&self, x: i32, z: i32) -> crate::worldgen::BetaBiome {
        let t = self.biomes.get_temperatures(x, z, 1, 1)[0];
        let h = self.biomes.get_humidities(x, z, 1, 1)[0];
        crate::worldgen::biome_from_climate(t as f32, h as f32)
    }
}

impl Generator for Overworld {
    fn generate(&self, cx: i32, cz: i32) -> Chunk {
        let (temps, hums, top, fill) = self.biomes.sample_chunk(cx, cz);
        let mut terrain = crate::worldgen::BetaTerrainGenerator::new(self.seed);
        let mut blocks = terrain.generate_shape(cx, cz, &temps, &hums);
        crate::caves::MapGenCaves::new().generate(self.seed, cx, cz, &mut blocks);
        terrain.generate_surface(cx, cz, &mut blocks, &top, &fill);
        Chunk::from_blocks(cx, cz, blocks)
    }

    fn populate(&self, world: &mut World, cx: i32, cz: i32) {
        let mut rand = crate::java_random::JavaRandom::new(self.seed);
        let r1 = rand.next_long() / 2 * 2 + 1;
        let r2 = rand.next_long() / 2 * 2 + 1;
        rand.set_seed((cx as i64).wrapping_mul(r1).wrapping_add((cz as i64).wrapping_mul(r2)) ^ self.seed);
        let terrain = crate::worldgen::BetaTerrainGenerator::new(self.seed);
        let density = terrain.tree_density_noise((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5);
        let mut cold = [0.5f64; 256];
        cold.copy_from_slice(&self.biomes.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16));
        let biome = self.biome(cx * 16 + 16, cz * 16 + 16);
        crate::populate::populate_chunk_world(world, cx, cz, &mut rand, biome, density, &cold);
    }

    fn climate(&self, x: i32, z: i32) -> Climate {
        use crate::worldgen::BetaBiome::*;
        let biome = self.biome(x, z);
        Climate {
            snows: matches!(biome, Taiga | IceDesert | Tundra),
            rains: !matches!(biome, Desert | IceDesert | Hell | Sky),
        }
    }
}

/// One populated chunk with its light, made in a small throwaway world.
// SWARM-STUB: for the old server and client, which send chunks without owning a real world.
pub fn finished_chunk(seed: i64, cx: i32, cz: i32) -> Chunk {
    let mut world = World::with_generator(seed, Arc::new(Overworld::new(seed)));
    for x in cx - 1..=cx + 1 {
        for z in cz - 1..=cz + 1 { world.load_chunk(x, z); }
    }
    world.finish_lighting();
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
        assert!((p.bounding_box().min_y - 64.0).abs() < 1.0, "{}", p.bounding_box().min_y);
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
        assert!(game.touches_portal(), "arrives inside a portal");
        assert!(!game.world.has_sky());

        // Step out so the portal can act again, then go back. What was built at home is still there.
        game.portal = PortalTimer::default();
        game.portal.cooldown = 0;
        stand(&mut game);
        assert_eq!(game.world.rules(), Dimension::Overworld);
        assert_eq!(game.world.block_id(3, 70, 3), 4);
        assert_eq!(game.world.entities.iter().filter(|e| e.is_player()).count(), 1);
    }

    #[test]
    fn dying_in_the_nether_leads_home() {
        let mut game = Game::with_source(5, flat());
        game.travel();
        assert_eq!(game.world.rules(), Dimension::Nether);
        let id = game.player_id;
        game.player_mut().unwrap().dead = true;
        game.respawn(None);
        assert_eq!(game.world.rules(), Dimension::Overworld);
        assert_eq!(game.player_id, id);
        assert!(!game.player().unwrap().dead);
    }
}
