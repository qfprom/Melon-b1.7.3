//! Chunk NBT, the payload of region files and of old `c.X.Z.dat` files.

use super::entity::EntityRecord;
use super::item::expect_compound;
use super::tile::TileEntityRecord;
use crate::nbt::{self, Compound, NbtTag};
use crate::{MelonError, Result};

pub const BLOCKS: usize = 16 * 128 * 16;

/// Block arrays are indexed `x << 11 | z << 7 | y`; nibble arrays use the same index, low nibble
/// first; the height map is `z << 4 | x`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkRecord {
    pub x: i32,
    pub z: i32,
    /// World time at the save.
    pub last_update: i64,
    pub blocks: Vec<u8>,
    pub data: Vec<u8>,
    pub sky_light: Vec<u8>,
    pub block_light: Vec<u8>,
    pub height_map: Vec<u8>,
    pub terrain_populated: bool,
    /// In the order of the save. A chunk writes its 8 height sections from the lowest to the highest.
    pub entities: Vec<EntityRecord>,
    pub tile_entities: Vec<TileEntityRecord>,
    /// Entries this codec has no record for (unknown ids, damaged fields), exactly as read. The
    /// game drops the unknown ones when it loads a chunk. Melon writes them back instead, so a
    /// load and save never loses data.
    pub other_entities: Vec<Compound>,
    pub other_tile_entities: Vec<Compound>,
}

/// A loaded chunk, and what its file lacked. The world must rebuild those parts.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedChunk {
    pub record: ChunkRecord,
    /// The sky light or height map was missing: recompute both.
    pub needs_sky_light: bool,
    pub needs_block_light: bool,
}

impl ChunkRecord {
    pub fn empty(x: i32, z: i32) -> Self {
        Self {
            x,
            z,
            last_update: 0,
            blocks: vec![0; BLOCKS],
            data: vec![0; BLOCKS / 2],
            sky_light: vec![0; BLOCKS / 2],
            block_light: vec![0; BLOCKS / 2],
            height_map: vec![0; 256],
            terrain_populated: false,
            entities: Vec::new(),
            tile_entities: Vec::new(),
            other_entities: Vec::new(),
            other_tile_entities: Vec::new(),
        }
    }

    pub fn to_nbt(&self) -> Compound {
        let mut level = Compound::new();
        level.put("xPos", self.x);
        level.put("zPos", self.z);
        level.put("LastUpdate", self.last_update);
        level.put("Blocks", self.blocks.clone());
        level.put("Data", self.data.clone());
        level.put("SkyLight", self.sky_light.clone());
        level.put("BlockLight", self.block_light.clone());
        level.put("HeightMap", self.height_map.clone());
        level.put("TerrainPopulated", self.terrain_populated);
        let list = |known: Vec<Compound>, others: &[Compound]| -> Vec<NbtTag> {
            known.into_iter().chain(others.iter().cloned()).map(NbtTag::Compound).collect()
        };
        level.put("Entities", list(self.entities.iter().map(EntityRecord::to_nbt).collect(), &self.other_entities));
        level.put("TileEntities", list(self.tile_entities.iter().map(TileEntityRecord::to_nbt).collect(), &self.other_tile_entities));
        let mut root = Compound::new();
        root.put("Level", level);
        root
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> { nbt::to_bytes(&self.to_nbt()) }

    /// The chunk as a region file holds it: compressed NBT.
    pub fn pack(&self) -> Result<Vec<u8>> { nbt::deflate(&self.to_bytes()?) }
}

impl LoadedChunk {
    /// Reads the chunk stored for (`x`, `z`). `None` when the file holds no level or block data:
    /// the game then generates the chunk again. A chunk that claims another position is moved here
    /// with its tile entities. Its entities stay where they stood, as in the game.
    pub fn from_nbt(root: &Compound, x: i32, z: i32) -> Result<Option<Self>> {
        let Some(level) = root.compound("Level")? else { return Ok(None) };
        if !level.contains_key("Blocks") { return Ok(None); }
        let mut blocks = level.bytes("Blocks")?.to_vec();
        if blocks.len() != BLOCKS {
            return Err(MelonError::Parse(format!("chunk {x},{z} has {} blocks", blocks.len())));
        }
        for id in &mut blocks {
            if !is_known_block(*id) { *id = 0; }
        }

        let part = |name: &str, len: usize| -> Result<Option<Vec<u8>>> {
            let bytes = level.bytes(name)?;
            Ok((bytes.len() == len).then(|| bytes.to_vec()))
        };
        let (sky_light, height_map) = (part("SkyLight", BLOCKS / 2)?, part("HeightMap", 256)?);
        let block_light = part("BlockLight", BLOCKS / 2)?;
        let (needs_sky_light, needs_block_light) = (sky_light.is_none() || height_map.is_none(), block_light.is_none());

        let (entities, other_entities) = split_known(level.list("Entities")?, EntityRecord::from_nbt)?;
        let (mut tile_entities, other_tile_entities) = split_known(level.list("TileEntities")?, TileEntityRecord::from_nbt)?;
        let claimed = (level.int("xPos")?, level.int("zPos")?);
        for t in tile_entities.iter_mut().filter(|t| (t.x >> 4, t.z >> 4) == claimed) {
            (t.x, t.z) = (x << 4 | t.x & 15, z << 4 | t.z & 15);
        }

        let record = ChunkRecord {
            x,
            z,
            last_update: level.long("LastUpdate")?,
            blocks,
            data: part("Data", BLOCKS / 2)?.unwrap_or_else(|| vec![0; BLOCKS / 2]),
            sky_light: sky_light.unwrap_or_else(|| vec![0; BLOCKS / 2]),
            block_light: block_light.unwrap_or_else(|| vec![0; BLOCKS / 2]),
            height_map: height_map.unwrap_or_else(|| vec![0; 256]),
            terrain_populated: level.bool("TerrainPopulated")?,
            entities,
            tile_entities,
            other_entities,
            other_tile_entities,
        };
        Ok(Some(Self { record, needs_sky_light, needs_block_light }))
    }

    pub fn from_bytes(data: Vec<u8>, x: i32, z: i32) -> Result<Option<Self>> { Self::from_nbt(&nbt::from_bytes(data)?, x, z) }
}

fn split_known<T>(list: &[NbtTag], read: impl Fn(&Compound) -> Result<Option<T>>) -> Result<(Vec<T>, Vec<Compound>)> {
    let (mut known, mut others) = (Vec::new(), Vec::new());
    for tag in list {
        let c = expect_compound(tag)?;
        match read(c) {
            Ok(Some(record)) => known.push(record),
            Ok(None) => others.push(c.clone()),
            Err(e) => {
                crate::log_warn!("save", "kept as it was: {e}");
                others.push(c.clone());
            }
        }
    }
    Ok((known, others))
}

/// Beta 1.7.3 defines blocks 1..=96. Others turn to air when a chunk loads.
pub fn is_known_block(id: u8) -> bool { id <= 96 }
