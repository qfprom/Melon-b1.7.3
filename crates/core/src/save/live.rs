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
    for chunk in chunks { storage.save_chunk(0, &chunk_to_record(chunk, time, true), &mut level)?; }
    write_level(&storage, &mut level)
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
