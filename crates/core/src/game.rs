//! One running single-player world: owns the world and the local player, loads chunks around the
//! player and runs everything in Beta's order. What blocks, items and creatures do lives with them.

use crate::entity::{Entity, EntityKind};
use crate::world::{Chunk, ChunkStore, ChunkWorkers, Climate, Generator, World};
use std::sync::Arc;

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

pub struct Game {
    pub world: World,
    /// Entity ID of the local player.
    pub player_id: i32,
    /// How far chunks are loaded, in chunks.
    pub load_radius: i32,
    pub ticks: u64,
    workers: Option<ChunkWorkers>,
}

impl Game {
    /// A new overworld for this seed, with the player standing at its spawn point.
    pub fn new(seed: i64) -> Self { Self::with_generator(seed, Arc::new(Overworld::new(seed)), None) }

    pub fn with_generator(seed: i64, generator: Arc<dyn Generator>, store: Option<Box<dyn ChunkStore>>) -> Self {
        let mut world = World::with_generator(seed, generator);
        world.store = store;
        world.find_spawn();
        world.refresh_sky_darkening();
        Self::from_world(world, spawn_player)
    }

    /// Continue in a world that is already set up. `player` makes the player entity for it.
    pub fn from_world(mut world: World, player: impl FnOnce(&mut World) -> Entity) -> Self {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
        let workers = world.generator.clone().map(|g| ChunkWorkers::new(g, threads));
        let player = player(&mut world);
        let player_id = world.spawn_entity(player);
        Self { world, player_id, load_radius: MIN_LOAD_RADIUS, ticks: 0, workers }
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
        let (px, pz) = self.player_chunk();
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
        let world = &mut self.world;
        if world.weather.flash > 0 { world.weather.flash -= 1; }
        world.update_entities();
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

    /// Write every changed chunk to the save.
    pub fn save(&mut self) { self.world.save_chunks(true); }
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

    #[test]
    fn player_starts_on_the_ground_with_nothing_given() {
        let game = Game::with_generator(5, Arc::new(Flat), None);
        assert_eq!(game.world.spawn, (0, 64, 0));
        let p = game.player().unwrap();
        assert!(p.is_player());
        assert!((p.bounding_box().min_y - 64.0).abs() < 1.0, "{}", p.bounding_box().min_y);
    }

    #[test]
    fn chunks_stream_in_and_light_settles() {
        let mut game = Game::with_generator(5, Arc::new(Flat), None);
        game.load_around_player(3, |_| {});
        assert_eq!(game.world.pending_light(), 0);
        for _ in 0..200 { game.tick(); std::thread::sleep(std::time::Duration::from_millis(1)); }
        assert!(game.world.chunks.len() >= 441, "{}", game.world.chunks.len());
        assert_eq!(game.world.time, 200);
        assert_eq!(game.world.sky_light(3, 64, 3), 15);
        assert_eq!(game.world.sky_light(3, 62, 3), 0);
        assert!(game.world.chunks[&(0, 0)].populated);
    }
}
