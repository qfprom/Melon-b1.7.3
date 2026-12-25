//! Between save records and the live game: chunks, entities, the player and the level.
//!
//! The live structs belong to other modules. When they change, only this file has to follow.

use super::{is_known_item, ChunkRecord, EntityRecord, ItemRecord, LevelRecord, LivingRecord, LoadedChunk, MapRecord, MapStorage, PlayerRecord, TileEntityData, TileEntityRecord, WorldStorage};
use crate::dimension::Dimension;
use crate::entity::{mobs, new_player, objects, Entity};
use crate::furnace::{self, Furnace};
use crate::item::{ItemStack, MapData};
use crate::nbt::Compound;
use crate::tile_entity::{Chest, Dispenser, MobSpawner, Piston, Sign, TileEntity};
use crate::world::{Chunk, ChunkBundle, ChunkStore, NibbleArray, World};
use crate::Result;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// What a saved chunk held that has no live form here. Travels with the chunk and is written back with it.
#[derive(Debug, Clone, Default)]
pub struct KeptRecords {
    /// With the place each had in the chunk's list.
    entities: Vec<(usize, EntityRecord)>,
    other_entities: Vec<Compound>,
    other_tile_entities: Vec<Compound>,
}

// --- single things ---

fn entity_from_record(record: &EntityRecord) -> Option<Entity> {
    mobs::saved::from_record(record).or_else(|| objects::saved::from_record(record))
}
fn entity_to_record(entity: &Entity) -> Option<EntityRecord> {
    mobs::saved::to_record(entity).or_else(|| objects::saved::to_record(entity))
}

fn item_record(s: &Option<ItemStack>) -> Option<ItemRecord> { s.map(|s| ItemRecord::new(s.id, s.count, s.damage)) }
fn live_item(r: &Option<ItemRecord>) -> Option<ItemStack> { r.as_ref().map(|r| ItemStack::new(r.id, r.count, r.damage)) }

fn tile_from_record(record: &TileEntityRecord) -> TileEntity {
    fn fill<const N: usize>(items: &[Option<ItemRecord>]) -> [Option<ItemStack>; N] {
        std::array::from_fn(|i| items.get(i).and_then(live_item))
    }
    match &record.data {
        TileEntityData::Furnace { items, burn_time, cook_time } => {
            let slots = fill(items);
            // The save lacks how long the fuel lasts in total, so Beta asks what lies in the fuel slot now.
            let burn_total = slots[furnace::FUEL].map_or(0, |s: ItemStack| furnace::fuel_ticks(s.id));
            TileEntity::Furnace(Furnace { slots, burn: *burn_time as i32, cook: *cook_time as i32, burn_total })
        }
        TileEntityData::Chest { items } => TileEntity::Chest(Chest { slots: fill(items) }),
        TileEntityData::Dispenser { items } => TileEntity::Dispenser(Dispenser { slots: fill(items), ..Default::default() }),
        TileEntityData::Jukebox { record } => TileEntity::Jukebox { record: *record },
        TileEntityData::Sign { lines } => TileEntity::Sign(Sign { lines: lines.clone(), editing: None, editable: false }),
        TileEntityData::MobSpawner { entity_id, delay } =>
            TileEntity::MobSpawner(MobSpawner { mob: entity_id.clone(), delay: *delay as i32, ..Default::default() }),
        TileEntityData::NoteBlock { note } => TileEntity::Note { note: *note as u8, powered: false },
        TileEntityData::Piston { block_id, block_data, facing, progress, extending } => TileEntity::Piston(Piston {
            block: *block_id as u8, meta: *block_data as u8, facing: facing.rem_euclid(6) as u8, extending: *extending, is_base: false,
            progress: *progress, last_progress: *progress,
        }),
    }
}

fn tile_to_record((x, y, z): (i32, i32, i32), tile: &TileEntity) -> TileEntityRecord {
    let list = |slots: &[Option<ItemStack>]| slots.iter().map(item_record).collect();
    let data = match tile {
        TileEntity::Furnace(f) => TileEntityData::Furnace { items: list(&f.slots), burn_time: f.burn as i16, cook_time: f.cook as i16 },
        TileEntity::Chest(c) => TileEntityData::Chest { items: list(&c.slots) },
        TileEntity::Dispenser(d) => TileEntityData::Dispenser { items: list(&d.slots) },
        TileEntity::Jukebox { record } => TileEntityData::Jukebox { record: *record },
        TileEntity::Sign(s) => TileEntityData::Sign { lines: s.lines.clone() },
        TileEntity::MobSpawner(s) => TileEntityData::MobSpawner { entity_id: s.mob.clone(), delay: s.delay as i16 },
        TileEntity::Note { note, .. } => TileEntityData::NoteBlock { note: *note as i8 },
        TileEntity::Piston(p) => TileEntityData::Piston {
            block_id: p.block as i32, block_data: p.meta as i32, facing: p.facing as i32, progress: p.last_progress, extending: p.extending,
        },
    };
    TileEntityRecord { x, y, z, data }
}

/// Player as saved. `old` is the tag of the last save: what the live player lacks is taken from it.
fn player_to_record(player: &Entity, dimension: i32, old: Option<&Compound>) -> Result<PlayerRecord> {
    let mut record = old.map_or(Ok(PlayerRecord::default()), |tag| PlayerRecord::from_nbt(tag, is_known_item))?;
    let (p, l) = (player.player(), &player.living);
    record.base.pos = [player.x, player.y + player.y_slide as f64, player.z];
    record.base.motion = [player.motion_x, player.motion_y, player.motion_z];
    (record.base.yaw, record.base.pitch, record.base.fall_distance) = (player.yaw, player.pitch, player.fall_distance);
    (record.base.fire, record.base.air, record.base.on_ground) = (player.fire as i16, player.air as i16, player.on_ground);
    record.living = LivingRecord { health: l.health as i16, hurt_time: l.hurt_time as i16, death_time: l.death_time as i16, attack_time: l.attack_time as i16 };
    record.main = p.inventory.slots.iter().map(item_record).collect();
    record.armor = p.inventory.armor.iter().map(item_record).collect();
    record.dimension = dimension;
    (record.sleeping, record.sleep_timer) = (p.sleeping, p.sleep_timer as i16);
    record.spawn = p.spawn.map(|(x, y, z)| [x, y, z]);
    record.score = p.score;
    Ok(record)
}

/// The player of a record. One who was asleep still is; `player::wake_up` gets him out of bed.
pub fn player_from_record(record: &PlayerRecord) -> Entity {
    let mut player = new_player("Player");
    let (base, living) = (&record.base, &record.living);
    [player.motion_x, player.motion_y, player.motion_z] = base.motion;
    let [x, y, z] = base.pos;
    player.place_exactly(x, y, z, base.yaw, base.pitch);
    (player.fall_distance, player.fire, player.air, player.on_ground) = (base.fall_distance, base.fire as i32, base.air as i32, base.on_ground);
    let l = &mut player.living;
    (l.health, l.hurt_time) = (living.health as i32, living.hurt_time as i32);
    (l.death_time, l.attack_time) = (living.death_time as i32, living.attack_time as i32);
    let p = player.player_mut();
    for (slot, r) in p.inventory.slots.iter_mut().zip(&record.main) { *slot = live_item(r); }
    for (slot, r) in p.inventory.armor.iter_mut().zip(&record.armor) { *slot = live_item(r); }
    (p.dimension, p.sleeping, p.sleep_timer) = (record.dimension, record.sleeping, record.sleep_timer as i32);
    if p.sleeping { p.bed = Some((x.floor() as i32, y.floor() as i32, z.floor() as i32)); }
    p.spawn = record.spawn.map(|[x, y, z]| (x, y, z));
    p.score = record.score;
    player
}

// --- chunks ---

/// A loaded chunk with its living things and tile entities, ready to save.
pub fn chunk_to_record(world: &World, chunk: &Chunk) -> ChunkRecord {
    let at = (chunk.x, chunk.z);
    let mut record = ChunkRecord {
        last_update: world.time,
        blocks: chunk.blocks.clone(),
        data: chunk.data.as_raw().to_vec(),
        sky_light: chunk.sky_light.as_raw().to_vec(),
        block_light: chunk.block_light.as_raw().to_vec(),
        height_map: chunk.height_map.to_vec(),
        terrain_populated: chunk.populated,
        other_entities: chunk.kept.other_entities.clone(),
        other_tile_entities: chunk.kept.other_tile_entities.clone(),
        ..ChunkRecord::empty(at.0, at.1)
    };
    record.entities = world.chunk_entities(at.0, at.1).filter_map(entity_to_record).collect();
    for (place, kept) in &chunk.kept.entities { record.entities.insert(record.entities.len().min(*place), kept.clone()); }
    record.tile_entities = world.chunk_tile_entities(at.0, at.1).iter().map(|(at, tile)| tile_to_record(*at, tile)).collect();
    record
}

pub fn chunk_from_record(loaded: LoadedChunk) -> ChunkBundle {
    let record = loaded.record;
    let mut chunk = Chunk::new(record.x, record.z);
    chunk.blocks = record.blocks;
    chunk.data = NibbleArray::from_raw(record.data);
    chunk.sky_light = NibbleArray::from_raw(record.sky_light);
    chunk.block_light = NibbleArray::from_raw(record.block_light);
    chunk.height_map.copy_from_slice(&record.height_map);
    chunk.populated = record.terrain_populated;
    chunk.last_save = record.last_update;
    chunk.had_entities = !(record.entities.is_empty() && record.other_entities.is_empty());
    (chunk.kept.other_entities, chunk.kept.other_tile_entities) = (record.other_entities, record.other_tile_entities);
    let (mut entities, mut tile_entities) = (Vec::new(), Vec::new());
    for (place, e) in record.entities.into_iter().enumerate() {
        match entity_from_record(&e) { Some(live) => entities.push(live), None => chunk.kept.entities.push((place, e)) }
    }
    for t in record.tile_entities {
        // Beta drops a tile entity without its block as soon as the chunk loads.
        let inside = (t.x >> 4, t.z >> 4) == (chunk.x, chunk.z) && (0..128).contains(&t.y);
        if inside && t.data.belongs_to(chunk.blocks[((t.x & 15) << 11 | (t.z & 15) << 7 | t.y) as usize]) {
            tile_entities.push(((t.x, t.y, t.z), tile_from_record(&t)));
        }
    }
    ChunkBundle { chunk, entities, tile_entities, needs_sky_light: loaded.needs_sky_light }
}

// --- the level ---

impl World {
    /// Put time, weather and spawn point into a level.
    fn write_level(&self, level: &mut LevelRecord) {
        (level.seed, level.time, level.spawn) = (self.seed, self.time, [self.spawn.0, self.spawn.1, self.spawn.2]);
        let w = &self.weather;
        (level.raining, level.rain_time, level.thundering, level.thunder_time) = (w.raining, w.rain_time, w.thundering, w.thunder_time);
    }

    /// Take time, weather and spawn point from a level.
    pub fn read_level(&mut self, level: &LevelRecord) {
        self.time = level.time;
        self.spawn = (level.spawn[0], level.spawn[1], level.spawn[2]);
        let w = &mut self.weather;
        (w.raining, w.rain_time, w.thundering, w.thunder_time) = (level.raining, level.rain_time, level.thundering, level.thunder_time);
        // The rain counts from the first tick on only, as in Beta.
        self.refresh_sky_darkening();
        self.weather.resume();
    }
}

struct Open {
    storage: WorldStorage,
    level: LevelRecord,
    /// The world of a server: players have files of their own, and the overworld alone writes level.dat.
    serves: bool,
}

/// An open world folder. All dimensions share it, and with it the session lock and level.dat.
#[derive(Clone)]
pub struct WorldSave(Arc<Mutex<Open>>);

impl WorldSave {
    /// Opens or creates a world folder. `seed` counts only for a new one. `name` replaces the stored
    /// name, as in Beta. The last value tells whether the world is new.
    pub fn open(saves_dir: &Path, folder: &str, name: &str, seed: i64) -> Result<(Self, bool)> {
        let (storage, level, is_new) = super::open_world(saves_dir, folder, name, seed)?;
        Ok((Self(Arc::new(Mutex::new(Open { storage, level, serves: false }))), is_new))
    }

    /// The same for a dedicated server.
    pub fn open_served(saves_dir: &Path, folder: &str, name: &str, seed: i64) -> Result<(Self, bool)> {
        let (save, is_new) = Self::open(saves_dir, folder, name, seed)?;
        let mut open = save.lock();
        open.serves = true;
        fs::create_dir_all(open.storage.dir().join("players"))?;
        drop(open);
        Ok((save, is_new))
    }

    /// The player that a server saved under this name. His position is at his feet.
    pub fn load_player(&self, name: &str) -> Result<Option<Entity>> {
        let Some(tag) = self.lock().storage.load_player(name)? else { return Ok(None) };
        let mut player = player_from_record(&PlayerRecord::from_nbt(&tag, is_known_item)?);
        player.player_mut().name = name.into();
        // Read as the position of the eyes, which a server does not use.
        let (x, y, z) = (player.x, player.y, player.z);
        player.y_offset = 0.0;
        player.set_position(x, y, z);
        Ok(Some(player))
    }

    /// Move a file that [`WorldSave::load_player`] could not read out of the way.
    pub fn set_aside_player(&self, name: &str) -> Result<PathBuf> { self.lock().storage.set_aside_player(name) }

    pub fn save_player(&self, name: &str, player: &Entity) -> Result<()> {
        let open = self.lock();
        let old = open.storage.load_player(name).unwrap_or(None);
        open.storage.save_player(name, &player_to_record(player, player.player().dimension, old.as_ref())?)
    }

    fn lock(&self) -> MutexGuard<'_, Open> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }

    /// The level as last read or written.
    pub fn level(&self) -> LevelRecord { self.lock().level.clone() }

    /// Dimension the player was in. The world opens there.
    pub fn dimension(&self) -> Result<Dimension> {
        Ok(if self.lock().level.dimension()? == -1 { Dimension::Nether } else { Dimension::Overworld })
    }

    pub fn player(&self) -> Result<Option<PlayerRecord>> {
        self.lock().level.player.as_ref().map(|tag| PlayerRecord::from_nbt(tag, is_known_item)).transpose()
    }

    /// The chunks of one dimension, for [`World::store`].
    pub fn chunks(&self, dimension: Dimension) -> Box<dyn ChunkStore> {
        let maps = MapStorage::open(self.lock().storage.dir());
        Box::new(DimensionChunks { save: self.clone(), dimension: dimension.id(), maps, packed: Packed::new() })
    }
}

struct DimensionChunks {
    save: WorldSave,
    dimension: i32,
    maps: MapStorage,
    /// Chunks about to be saved.
    packed: Packed,
}

type Packed = HashMap<(i32, i32), Result<Vec<u8>>>;

const PACKERS: usize = 8;

/// Pack every record, on several threads when there are several.
fn pack_all(records: &[((i32, i32), ChunkRecord)]) -> Packed {
    let packers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(PACKERS).min(records.len());
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((at, record)) = records.get(next.fetch_add(1, Ordering::Relaxed)) { done.push((*at, record.pack())); }
        done
    };
    std::thread::scope(|s| {
        // A thread that cannot be started leaves its share to the others.
        let helpers: Vec<_> = (1..packers).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, work).ok()).collect();
        let mut packed: Packed = work().into_iter().collect();
        for h in helpers { packed.extend(h.join().expect("packing a chunk does not panic")); }
        packed
    })
}

impl ChunkStore for DimensionChunks {
    fn load(&mut self, cx: i32, cz: i32) -> Result<Option<ChunkBundle>> {
        Ok(self.save.lock().storage.load_chunk(self.dimension, cx, cz)?.map(chunk_from_record))
    }

    fn save_chunk(&mut self, world: &World, cx: i32, cz: i32) -> Result<()> {
        let Some(chunk) = world.chunks.get(&(cx, cz)) else { return Ok(()) };
        let packed = self.packed.remove(&(cx, cz));
        let Open { storage, level, .. } = &mut *self.save.lock();
        match packed {
            Some(zlib) => storage.save_packed(self.dimension, (cx, cz), &zlib?, level),
            None => storage.save_chunk(self.dimension, &chunk_to_record(world, chunk), level),
        }
    }

    /// Packing takes most of the time and concerns one chunk only, so threads share it. Writing stays in order.
    fn prepare(&mut self, world: &World, chunks: &[(i32, i32)]) {
        let loaded = chunks.iter().filter_map(|at| Some((*at, world.chunks.get(at)?)));
        let records: Vec<_> = loaded.map(|(at, c)| (at, chunk_to_record(world, c))).collect();
        self.packed = pack_all(&records);
    }

    fn save_level(&mut self, world: &World) -> Result<()> {
        let Open { storage, level, serves } = &mut *self.save.lock();
        if *serves {
            if self.dimension != 0 { return Ok(()); }
            world.write_level(level);
            return storage.save_level(level, None);
        }
        world.write_level(level);
        // Between two dimensions the player is in neither world. The last saved one stays then.
        let player = match (world.players().next(), &level.player) {
            (Some(p), old) => Some(player_to_record(p, self.dimension, old.as_ref())?),
            (None, Some(old)) => Some(PlayerRecord::from_nbt(old, is_known_item)?),
            (None, None) => None,
        };
        storage.save_level(level, player.as_ref())
    }

    fn size_on_disk(&self) -> i64 { self.save.lock().level.size_on_disk }

    fn set_size_on_disk(&mut self, size: i64) { self.save.lock().level.size_on_disk = size; }

    fn last_map(&self) -> i16 { self.maps.last_id("map") }

    fn keep_last_map(&mut self, id: i16) -> Result<()> {
        while self.maps.last_id("map") < id { self.maps.next_id("map")?; }
        Ok(())
    }

    fn load_map(&mut self, id: i16) -> Result<Option<MapData>> {
        Ok(self.maps.load_map(id)?.map(|m| {
            let mut map = MapData::new(m.x_center, m.z_center, 0);
            (map.dimension, map.scale, map.pixels, map.changed) = (m.dimension, m.scale as u8, m.colors, false);
            map
        }))
    }

    fn save_map(&mut self, id: i16, m: &MapData) -> Result<()> {
        self.maps.save_map(id, &MapRecord { dimension: m.dimension, x_center: m.center_x, z_center: m.center_z, scale: m.scale as i8, colors: m.pixels.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use std::fs;
    use crate::events::Event;
    use crate::region::RegionCache;
    use crate::game::Game;

    /// Such a piston cannot come from the game, whose tables have six sides as well.
    #[test]
    fn a_saved_piston_with_a_strange_side_moves_somewhere() {
        for facing in [-1, 6, 7, 255, 256] {
            let mut world = World::with_seed(0);
            world.put_chunk(Chunk::new(0, 0));
            world.set_block_raw(5, 64, 5, 36, 0);
            let data = TileEntityData::Piston { block_id: 1, block_data: 0, facing, progress: 0.0, extending: true };
            world.set_tile_entity(5, 64, 5, tile_from_record(&TileEntityRecord { x: 5, y: 64, z: 5, data }));
            (0..4).for_each(|_| world.tick_tile_entities());
            assert_eq!(world.block_id(5, 64, 5), 1);
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("melon_live_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn playing_on_a_saved_world_keeps_chests_signs_mobs_and_unknown_things() {
        let saves = temp("keep");
        let mut storage = WorldStorage::open(&saves, "w", false).unwrap();
        let mut level = LevelRecord { time: 100, rain_time: 77, raining: true, thunder_time: 9000, spawn: [-8, 70, 40], ..LevelRecord::new(5, "Keep") };
        let mut chunk = ChunkRecord::empty(-1, 2);
        let mut place = |x: i32, y: i32, z: i32, block: u8, data: TileEntityData| {
            chunk.blocks[(x << 11 | z << 7 | y) as usize] = block;
            chunk.tile_entities.push(TileEntityRecord { x: x - 16, y, z: z + 32, data });
        };
        let mut items = vec![None; CHEST_SLOTS];
        items[26] = Some(ItemRecord::new(264, 64, 0));
        place(1, 70, 1, 54, TileEntityData::Chest { items });
        place(2, 70, 1, 63, TileEntityData::Sign { lines: ["a".into(), "".into(), "c".into(), "d".into()] });
        place(3, 70, 1, 52, TileEntityData::MobSpawner { entity_id: "Pig".into(), delay: 20 });
        let base = EntityBase { pos: [-8.0, 71.0, 40.0], air: 300, ..Default::default() };
        let living = LivingRecord { health: 10, ..Default::default() };
        chunk.entities.push(EntityRecord { base, data: EntityData::Wolf { living, angry: false, sitting: true, owner: "me".into() } });
        let mut odd = Compound::new();
        odd.put("id", "FromAnotherVersion");
        odd.put("Extra", 7i64);
        chunk.other_entities.push(odd.clone());
        chunk.other_tile_entities.push(odd);
        chunk.terrain_populated = true;
        storage.save_chunk(0, &chunk, &mut level).unwrap();
        storage.save_level(&mut level, None).unwrap();
        storage.close();

        let (save, is_new) = WorldSave::open(&saves, "w", "Keep", 0).unwrap();
        assert!(!is_new);
        let mut world = World::with_seed(save.level().seed);
        world.store = Some(save.chunks(Dimension::Overworld));
        world.read_level(&save.level());
        assert_eq!((world.time, world.weather.raining, world.weather.rain_time, world.weather.rain_strength), (100, true, 77, 1.0));
        assert!(world.load_chunk(-1, 2));
        // The spawner is dug out, so only its tile entity may go.
        world.set_block_raw(3 - 16, 70, 1 + 32, 0, 0);
        (world.time, world.weather.rain_time) = (140, 37);
        assert!(world.save_chunks(true));

        let mut storage = WorldStorage::open(&saves, "w", false).unwrap();
        let saved = storage.load_chunk(0, -1, 2).unwrap().unwrap().record;
        chunk.tile_entities.pop();
        chunk.blocks[3 << 11 | 1 << 7 | 70] = 0;
        assert_eq!((&saved.entities, &saved.tile_entities), (&chunk.entities, &chunk.tile_entities));
        assert_eq!((&saved.other_entities, &saved.other_tile_entities), (&chunk.other_entities, &chunk.other_tile_entities));
        assert_eq!((saved.blocks == chunk.blocks, saved.terrain_populated, saved.last_update), (true, true, 140));
        let level = storage.load_level().unwrap();
        assert_eq!((level.name.as_str(), level.seed, level.time, level.raining, level.rain_time), ("Keep", 5, 140, true, 37));

        // Someone else opened the world: nothing is written, and the chunk still counts as changed.
        world.set_block_raw(-10, 70, 40, 1, 0);
        assert!(!world.save_chunks(true));
        assert!(world.chunks[&(-1, 2)].modified);
        world.unload_far_chunks(&[(500, 500)], 1, 100);
        assert!(world.has_chunk(-1, 2), "unsaved work must not be dropped");
        fs::remove_dir_all(saves).unwrap();
    }

    /// Beta works out the darkness of the sky before the weather starts again. The first tick still runs with a clear sky.
    #[test]
    fn saved_rain_darkens_the_sky_after_the_first_tick() {
        let saves = temp("rain");
        let mut game = Game::open(&saves, "w", "w", 7).unwrap();
        game.world.time = 6000;
        let w = &mut game.world.weather;
        (w.raining, w.rain_time, w.thundering, w.thunder_time) = (true, 9000, true, 9000);
        assert!(game.save());
        drop(game);
        let mut game = Game::open(&saves, "w", "w", 7).unwrap();
        assert!(game.world.weather.is_thundering());
        assert_eq!(game.world.sky_darkening, 0);
        game.tick();
        assert!(game.world.sky_darkening > 3);
        fs::remove_dir_all(saves).unwrap();
    }

    #[test]
    fn a_chunk_moved_by_hand_keeps_its_chest() {
        let mut record = ChunkRecord::empty(3, -2);
        record.blocks[(5 << 11 | 6 << 7 | 70) as usize] = 54;
        let data = TileEntityData::Chest { items: vec![None; CHEST_SLOTS] };
        record.tile_entities.push(TileEntityRecord { x: 3 * 16 + 5, y: 70, z: -2 * 16 + 6, data });
        let loaded = LoadedChunk::from_nbt(&record.to_nbt(), -40, 9).unwrap().unwrap();
        let bundle = chunk_from_record(loaded);
        assert_eq!((bundle.chunk.x, bundle.chunk.z), (-40, 9));
        assert_eq!(bundle.tile_entities.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [(-40 * 16 + 5, 70, 9 * 16 + 6)]);
    }

    /// Something moved it over the border after its last turn, so the save has it in the chunk it came from.
    #[test]
    fn who_stands_across_the_border_of_his_chunk_is_not_lost() {
        let saves = temp("border");
        let (save, _) = WorldSave::open(&saves, "w", "w", 1).unwrap();
        let mut world = World::with_seed(1);
        world.store = Some(save.chunks(Dimension::Overworld));
        let pig = |x: f64, y: f64| {
            let base = EntityBase { pos: [x, y, 8.0], air: 300, ..Default::default() };
            let living = LivingRecord { health: 10, ..Default::default() };
            EntityRecord { base, data: EntityData::Pig { living, saddle: false } }
        };
        let mut record = ChunkRecord::empty(0, 0);
        record.terrain_populated = true;
        // The first one has also left the height where it was listed.
        record.entities = vec![pig(16.5, 90.0), pig(8.0, 70.0)];
        world.number_entities_from(50);
        world.insert_loaded(chunk_from_record(LoadedChunk { record, needs_sky_light: false, needs_block_light: false }));
        assert!(!world.has_chunk(1, 0));
        assert_eq!(world.entities.iter().map(|e| (e.id, e.x)).collect::<Vec<_>>(), [(51, 8.0), (50, 16.5)]);

        // Chunks with entities are saved once the clock has moved.
        world.time += 1000;
        assert!(world.save_chunks(true));
        let saved = WorldStorage::open(&saves, "w", false).unwrap().load_chunk(0, 0, 0).unwrap().unwrap().record;
        assert_eq!(saved.entities.iter().map(|e| e.base.pos[0]).collect::<Vec<_>>(), [8.0, 16.5]);
        assert_eq!(world.unload_chunk(0, 0).unwrap().entities.len(), 2);
        fs::remove_dir_all(saves).unwrap();
    }

    /// Beta prints the error and saves the chunks all the same.
    #[test]
    fn a_level_that_cannot_be_written_does_not_keep_the_chunks_from_being_saved() {
        let saves = temp("locked");
        let mut game = Game::open(&saves, "w", "w", 7).unwrap();
        let (x, _, z) = game.world.spawn;
        let new = saves.join("w/level.dat_new");
        let saved = |saves: &Path, y: i32| {
            let mut regions = RegionCache::new();
            let data = regions.read(&saves.join("w"), x >> 4, z >> 4).unwrap().unwrap();
            LoadedChunk::from_bytes(data, x >> 4, z >> 4).unwrap().unwrap().record.blocks[((x & 15) << 11 | (z & 15) << 7 | y) as usize]
        };
        let failures = |game: &mut Game| game.world.drain_events().iter().filter(|e| matches!(e, Event::SaveFailed { .. })).count();
        game.world.drain_events();

        // A read-only file.
        fs::write(&new, b"").unwrap();
        let mut rights = fs::metadata(&new).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&new, rights.clone()).unwrap();
        game.world.set_block_raw(x, 100, z, 41, 0);
        assert!(!game.save());
        assert_eq!((saved(&saves, 100), failures(&mut game)), (41, 1));
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        fs::set_permissions(&new, rights).unwrap();

        // A file that another program holds open.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let held = fs::OpenOptions::new().read(true).share_mode(0).open(saves.join("w/level.dat")).unwrap();
            game.world.set_block_raw(x, 101, z, 41, 0);
            assert!(!game.save());
            assert_eq!((saved(&saves, 101), failures(&mut game)), (41, 1));
            drop(held);
            assert!(game.save());
            assert_eq!(failures(&mut game), 0);
        }
        fs::remove_dir_all(saves).unwrap();
    }

    #[test]
    fn two_games_on_one_world() {
        let saves = temp("two");
        let mut first = Game::open(&saves, "w", "w", 7).unwrap();
        for _ in 0..80 { first.tick(); }
        assert!(!first.world.drain_events().contains(&Event::SaveConflict));
        let mut second = Game::open(&saves, "w", "w", 7).unwrap();
        // The first one finds out when it saves next, two seconds later at the most, and writes no more.
        let level = fs::read(saves.join("w/level.dat")).unwrap();
        let told = (0..40).filter(|_| { first.tick(); first.world.drain_events().contains(&Event::SaveConflict) }).count();
        assert_eq!(told, 1);
        assert!(!first.save());
        assert_eq!(first.world.drain_events().iter().filter(|e| **e == Event::SaveConflict).count(), 1);
        assert_eq!(fs::read(saves.join("w/level.dat")).unwrap(), level);
        assert!(second.save());
        assert!(!second.world.drain_events().contains(&Event::SaveConflict));
        drop((first, second));
        fs::remove_dir_all(saves).unwrap();
    }

    #[test]
    fn a_game_survives_a_save_and_load_in_both_dimensions() {
        let saves = temp("game");
        let mut game = Game::open(&saves, "w", "My World", 99).unwrap();
        let spawn = game.world.spawn;
        game.world.set_block_raw(spawn.0, 100, spawn.2, 4, 0);
        game.world.time = 12345;
        game.travel();
        assert_eq!(game.world.rules(), Dimension::Nether);
        let at = game.player().map(|p| (p.x, p.y, p.z));
        game.world.set_block_raw(1, 60, 1, 89, 0);
        game.world.finish_lighting();
        let near = game.player_chunk();
        let chunk = game.world.chunks[&near].clone();
        assert!(!game.save_step(true));
        while !game.save_step(false) {}
        assert!(game.save_step(false), "nothing is left");
        assert!(game.save());
        drop(game);
        assert!(saves.join("w/DIM-1/region").is_dir());

        let mut game = Game::open(&saves, "w", "", 0).unwrap();
        assert_eq!((game.world.seed, game.world.time, game.world.spawn), (99, 12345, spawn));
        assert_eq!(game.world.rules(), Dimension::Nether);
        assert_eq!(game.player().map(|p| (p.x, p.y, p.z)), at);
        game.world.load_chunk(near.0, near.1);
        assert!(game.world.chunks[&near] == chunk);
        game.travel();
        assert_eq!(game.world.rules(), Dimension::Overworld);
        game.world.load_chunk(spawn.0 >> 4, spawn.2 >> 4);
        assert_eq!(game.world.block_id(spawn.0, 100, spawn.2), 4);
        drop(game);
        fs::remove_dir_all(saves).unwrap();
    }
}
