//! Conversions between save records and the live game structs, and whole-world helpers over them.
//!
//! The live structs belong to other modules. When they change, only this file has to follow.

use super::{is_known_item, ChunkRecord, ItemRecord, LevelRecord, LoadedChunk, PlayerRecord, WorldStorage};
use crate::game::Player;
use crate::items::{Inventory, ItemStack};
use crate::world::{Chunk, NibbleArray, World};
use crate::{MelonError, Result};
use std::fs;
use std::path::Path;

/// The live chunk has no entities or tile entities. `save_world_meta` keeps the stored ones.
pub fn chunk_to_record(chunk: &Chunk, time: i64, terrain_populated: bool) -> ChunkRecord {
    ChunkRecord {
        last_update: time,
        blocks: chunk.blocks.clone(),
        data: chunk.data.as_raw().to_vec(),
        sky_light: chunk.sky_light.as_raw().to_vec(),
        block_light: chunk.block_light.as_raw().to_vec(),
        height_map: chunk.height_map.to_vec(),
        terrain_populated,
        ..ChunkRecord::empty(chunk.x, chunk.z)
    }
}

pub fn chunk_from_record(record: ChunkRecord) -> Chunk {
    let mut chunk = Chunk::new(record.x, record.z);
    chunk.blocks = record.blocks;
    chunk.data = NibbleArray::from_raw(record.data);
    chunk.sky_light = NibbleArray::from_raw(record.sky_light);
    chunk.block_light = NibbleArray::from_raw(record.block_light);
    chunk.height_map.copy_from_slice(&record.height_map);
    chunk
}

fn open(dir: &Path) -> Result<WorldStorage> {
    let folder = dir.file_name().and_then(|n| n.to_str()).ok_or_else(|| MelonError::Message(format!("bad world folder {}", dir.display())))?;
    WorldStorage::open(dir.parent().unwrap_or(Path::new("")), folder, false)
}

pub fn save_world(world: &World, dir: &Path, seed: i64) -> Result<()> { save_world_meta(world, dir, seed, 0, 0, 64, 0) }

/// Saves every loaded chunk and level.dat. Fields the arguments do not cover keep their old values.
pub fn save_world_meta(world: &World, dir: &Path, seed: i64, time: i64, spawn_x: i32, spawn_y: i32, spawn_z: i32) -> Result<()> {
    let mut storage = open(dir)?;
    let mut level = storage.load_level().unwrap_or_else(|| LevelRecord::new(seed, dir.file_name().map_or("World".into(), |n| n.to_string_lossy())));
    (level.seed, level.time, level.spawn) = (seed, time, [spawn_x, spawn_y, spawn_z]);
    let mut chunks: Vec<&Chunk> = world.chunks.values().collect();
    chunks.sort_by_key(|c| (c.x >> 5, c.z >> 5, c.z, c.x));
    for chunk in chunks {
        let mut record = chunk_to_record(chunk, time, true);
        match storage.load_chunk(0, chunk.x, chunk.z) {
            Ok(Some(stored)) => keep_stored_entities(&mut record, stored.record),
            Ok(None) => {}
            Err(e) => crate::log_warn!("save", "replacing unreadable chunk {},{}: {e}", chunk.x, chunk.z),
        }
        storage.save_chunk(0, &record, &mut level)?;
    }
    write_level(&storage, &mut level)
}

/// The live world does not hold saved mobs, chests, signs and the like yet, so a save must take
/// them over from the file or they would be erased. A tile entity goes only when its block did.
// SWARM-STUB: once live chunks hold a kind of entity, build it from them and drop it here.
fn keep_stored_entities(record: &mut ChunkRecord, stored: ChunkRecord) {
    let (blocks, left, back) = (&record.blocks, record.x * 16, record.z * 16);
    let block_at = |x: i32, y: i32, z: i32| {
        let (x, z) = (x - left, z - back);
        let inside = (0..16).contains(&x) && (0..128).contains(&y) && (0..16).contains(&z);
        inside.then(|| blocks[(x << 11 | z << 7 | y) as usize])
    };
    record.tile_entities = stored.tile_entities;
    record.tile_entities.retain(|t| block_at(t.x, t.y, t.z).is_none_or(|block| t.data.belongs_to(block)));
    record.other_tile_entities = stored.other_tile_entities;
    record.entities = stored.entities;
    record.other_entities = stored.other_entities;
    record.terrain_populated = stored.terrain_populated;
}

/// Writes the level with the player tag it already has.
fn write_level(storage: &WorldStorage, level: &mut LevelRecord) -> Result<()> {
    storage.check_session_lock()?;
    level.version = super::MCREGION_VERSION;
    level.last_played = super::level::now_millis();
    level.write(storage.dir())
}

pub fn load_world(dir: &Path) -> Result<(World, i64)> {
    let (world, seed, ..) = load_world_meta(dir)?;
    Ok((world, seed))
}

/// Loads every saved chunk: world, seed, time and spawn point.
pub fn load_world_meta(dir: &Path) -> Result<(World, i64, i64, i32, i32, i32)> {
    let level = LevelRecord::read(dir).unwrap_or(LevelRecord { seed: 1, spawn: [0, 64, 0], ..Default::default() });
    let mut world = World::new();
    if let Ok(entries) = fs::read_dir(dir.join("region")) {
        for entry in entries {
            let path = entry?.path();
            let Some((rx, rz)) = path.file_name().and_then(|n| n.to_str()).and_then(region_position) else { continue };
            let region = crate::region::RegionFile::load(&path)?;
            for (x, z) in (0..32).flat_map(|z| (0..32).map(move |x| (x, z))) {
                let Some(data) = region.read_chunk(x, z)? else { continue };
                match LoadedChunk::from_bytes(data, rx * 32 + x, rz * 32 + z) {
                    Ok(Some(chunk)) => world.put_chunk(chunk_from_record(chunk.record)),
                    Ok(None) => {}
                    Err(e) => crate::log_warn!("save", "chunk {},{}: {e}", rx * 32 + x, rz * 32 + z),
                }
            }
        }
    }
    let [x, y, z] = level.spawn;
    Ok((world, level.seed, level.time, x, y, z))
}

fn region_position(name: &str) -> Option<(i32, i32)> {
    let (x, z) = name.strip_prefix("r.")?.strip_suffix(".mcr")?.split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}

/// Puts the player in level.dat. The live player lacks some saved fields: those keep their old values.
pub fn save_player(dir: &Path, player: &Player, inventory: &Inventory) -> Result<()> {
    let storage = open(dir)?;
    let mut level = storage.load_level().unwrap_or_default();
    let mut record = match &level.player {
        Some(tag) => PlayerRecord::from_nbt(tag, is_known_item)?,
        None => PlayerRecord::default(),
    };
    record.base.pos = [player.x, player.y, player.z];
    record.base.motion = [player.vx, player.vy, player.vz];
    record.base.yaw = player.yaw;
    record.base.pitch = player.pitch;
    record.base.fall_distance = player.fall_distance as f32;
    record.base.air = player.air as i16;
    record.base.on_ground = player.on_ground;
    record.living.health = player.health as i16;
    for (slot, stack) in record.main.iter_mut().zip(&inventory.slots) {
        *slot = stack.map(|s| ItemRecord::new(s.id as i16, s.count as i8, s.damage as i16));
    }
    level.player = Some(record.to_nbt());
    write_level(&storage, &mut level)
}

/// The selected hotbar slot is not part of the save format, so slot 0 is selected after loading.
pub fn load_player(dir: &Path) -> Result<Option<(Player, Inventory)>> {
    let Some(tag) = LevelRecord::read(dir).and_then(|level| level.player) else { return Ok(None) };
    let record = PlayerRecord::from_nbt(&tag, is_known_item)?;
    let [x, y, z] = record.base.pos;
    let [vx, vy, vz] = record.base.motion;
    let player = Player {
        x,
        y,
        z,
        vx,
        vy,
        vz,
        yaw: record.base.yaw,
        pitch: record.base.pitch,
        on_ground: record.base.on_ground,
        health: record.living.health as i32,
        fall_distance: record.base.fall_distance as f64,
        air: record.base.air as i32,
        ..Player::default()
    };
    let mut inventory = Inventory::new();
    for (slot, item) in inventory.slots.iter_mut().zip(record.main) {
        *slot = item.map(|i| ItemStack::new(i.id as _, i.count as _, i.damage as _));
    }
    Ok(Some((player, inventory)))
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::nbt::Compound;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("melon_live_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn loading_and_saving_a_world_keeps_chests_signs_mobs_and_unknown_things() {
        let dir = temp("keep");
        let mut storage = open(&dir).unwrap();
        let mut level = LevelRecord::new(5, "Keep");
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
        storage.save_level(&mut level, Some(&PlayerRecord::default())).unwrap();
        storage.close();

        let (mut world, seed, time, x, y, z) = load_world_meta(&dir).unwrap();
        let (player, inventory) = load_player(&dir).unwrap().unwrap();
        // The spawner is dug out, so only its tile entity may go.
        world.set_block(3 - 16, 70, 1 + 32, 0, 0);
        save_world_meta(&world, &dir, seed, time, x, y, z).unwrap();
        save_player(&dir, &player, &inventory).unwrap();

        let saved = open(&dir).unwrap().load_chunk(0, -1, 2).unwrap().unwrap().record;
        chunk.tile_entities.pop();
        chunk.blocks[3 << 11 | 1 << 7 | 70] = 0;
        assert_eq!(saved, chunk);
        let level = LevelRecord::read(&dir).unwrap();
        assert_eq!((level.name.as_str(), level.seed, level.player), ("Keep", 5, Some(PlayerRecord::default().to_nbt())));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_game_survives_a_save_and_load() {
        let dir = temp("game");
        let mut game = crate::game::Game::new(99);
        game.world_time = 12345;
        (game.spawn_x, game.spawn_y, game.spawn_z) = (10, 70, -5);
        (game.player.health, game.player.air) = (13, 123);
        game.inventory = Inventory::new();
        game.inventory.add(ItemStack::new(3, 12, 0));
        game.save_to(&dir).unwrap();
        let back = crate::game::Game::load_from(&dir).unwrap();
        assert_eq!((back.seed, back.world_time, back.spawn_x, back.spawn_y, back.spawn_z), (99, 12345, 10, 70, -5));
        assert_eq!((back.player.health, back.player.air, back.player.x), (13, 123, game.player.x));
        assert_eq!(back.inventory.slots, game.inventory.slots);
        assert_eq!(back.world.chunks.len(), game.world.chunks.len());
        assert!(back.world.chunks.iter().all(|(at, chunk)| game.world.chunks[at] == *chunk));
        fs::remove_dir_all(dir).unwrap();
    }
}
