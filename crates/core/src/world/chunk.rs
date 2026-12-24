//! One 16x128x16 column of blocks, metadata, light and heights.
//!
//! Cells are stored column first: index = x << 11 | z << 7 | y, the layout of the save files and of
//! the chunk packet. The height map holds, per column, the y above the highest block that dims light.

use super::World;
use crate::lighting::opacity;
use crate::nbt::{NamedTag, NbtTag};
use crate::{MelonError, Result};
use std::collections::BTreeMap;

pub const CHUNK_SIZE_X: usize = 16;
pub const CHUNK_SIZE_Y: usize = 128;
pub const CHUNK_SIZE_Z: usize = 16;
pub const CHUNK_BLOCK_COUNT: usize = CHUNK_SIZE_X * CHUNK_SIZE_Y * CHUNK_SIZE_Z; // 32768

/// Position of a cell inside a chunk's arrays.
#[inline]
pub const fn cell(x: usize, y: usize, z: usize) -> usize { x << 11 | z << 7 | y }

/// Four bits per cell, two cells per byte, low half first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NibbleArray {
    data: Vec<u8>,
}

impl NibbleArray {
    pub fn new(size: usize) -> Self { Self { data: vec![0; size.div_ceil(2)] } }
    pub fn from_raw(data: Vec<u8>) -> Self { Self { data } }
    pub fn as_raw(&self) -> &[u8] { &self.data }

    #[inline]
    pub fn at(&self, i: usize) -> u8 { self.data[i >> 1] >> ((i & 1) * 4) & 15 }

    #[inline]
    pub fn put(&mut self, i: usize, value: u8) {
        let shift = (i & 1) * 4;
        let byte = &mut self.data[i >> 1];
        *byte = *byte & !(15 << shift) | (value & 15) << shift;
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> u8 { self.at(cell(x, y, z)) }
    pub fn set(&mut self, x: usize, y: usize, z: usize, value: u8) { self.put(cell(x, y, z), value) }
}

#[derive(Debug, Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<u8>,
    pub data: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: [u8; 256],
    /// Lowest value in `height_map` seen so far; the renderer skips cells below it.
    pub lowest_height: u8,
    /// Ores, trees and other features have been placed.
    pub populated: bool,
    /// Changed since it was last saved.
    pub modified: bool,
    /// World time of the last save.
    pub last_save: i64,
    /// IDs of the entities inside, per 16-block layer, in the order they came in.
    pub sections: [Vec<i32>; 8],
}

/// Equality of saved content. Bookkeeping such as `modified` does not count.
impl PartialEq for Chunk {
    fn eq(&self, o: &Self) -> bool {
        self.x == o.x && self.z == o.z && self.blocks == o.blocks && self.data == o.data
            && self.sky_light == o.sky_light && self.block_light == o.block_light && self.height_map == o.height_map
    }
}
impl Eq for Chunk {}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Self { Self::from_blocks(x, z, vec![0; CHUNK_BLOCK_COUNT]) }

    /// A chunk straight from a terrain generator. Heights and light are still empty:
    /// `World::insert_generated` fills them in.
    pub fn from_blocks(x: i32, z: i32, blocks: Vec<u8>) -> Self {
        assert_eq!(blocks.len(), CHUNK_BLOCK_COUNT);
        let nibbles = NibbleArray::new(CHUNK_BLOCK_COUNT);
        Self {
            x, z, blocks, data: nibbles.clone(), sky_light: nibbles.clone(), block_light: nibbles,
            height_map: [0; 256], lowest_height: 0, populated: false, modified: false, last_save: 0,
            sections: Default::default(),
        }
    }

    /// The y above the highest light-dimming block at or below `from`, scanning down.
    pub(crate) fn scan_height(&self, x: usize, z: usize, from: usize) -> usize {
        let column = &self.blocks[cell(x, 0, z)..];
        (0..from).rev().find(|&y| opacity(column[y]) != 0).map_or(0, |y| y + 1)
    }

    /// Recompute the whole height map. The top layer (y 127) is never looked at, as in Beta.
    pub fn rebuild_heights(&mut self) {
        for x in 0..16 {
            for z in 0..16 { self.height_map[z << 4 | x] = self.scan_height(x, z, 127) as u8; }
        }
        self.lowest_height = self.height_map.iter().copied().min().unwrap_or(0).min(127);
    }

    /// First light for fresh terrain: heights, and sky light falling straight down each column.
    /// Sideways spread is not part of it; the world queues that only where chunks meet.
    pub fn init_sky_light(&mut self) {
        self.rebuild_heights();
        for x in 0..16 {
            for z in 0..16 {
                let base = cell(x, 0, z);
                let mut light = 15;
                for y in (1..128).rev() {
                    light -= opacity(self.blocks[base + y]) as i32;
                    if light <= 0 { break; }
                    self.sky_light.put(base + y, light as u8);
                }
            }
        }
        self.modified = true;
    }

    // --- checked access for code that works on a single chunk ---

    fn checked(x: usize, y: usize, z: usize) -> Result<usize> {
        if x >= CHUNK_SIZE_X || y >= CHUNK_SIZE_Y || z >= CHUNK_SIZE_Z {
            return Err(MelonError::Parse(format!("block out of chunk bounds: {x},{y},{z}")));
        }
        Ok(cell(x, y, z))
    }

    pub fn get_block_id(&self, x: usize, y: usize, z: usize) -> Result<u8> { Ok(self.blocks[Self::checked(x, y, z)?]) }

    /// Store an ID and keep the height map right. No light, no callbacks: a loaded world uses
    /// `World::set_block_raw`.
    pub fn set_block_id(&mut self, x: usize, y: usize, z: usize, id: u8) -> Result<()> {
        let i = Self::checked(x, y, z)?;
        self.blocks[i] = id;
        let h = self.height_map[z << 4 | x] as usize;
        if opacity(id) != 0 {
            if y >= h { self.height_map[z << 4 | x] = y as u8 + 1; }
        } else if y + 1 == h {
            self.height_map[z << 4 | x] = self.scan_height(x, z, y) as u8;
        }
        Ok(())
    }
    pub fn get_block_meta(&self, x: usize, y: usize, z: usize) -> Result<u8> { Ok(self.data.at(Self::checked(x, y, z)?)) }
    pub fn set_block_meta(&mut self, x: usize, y: usize, z: usize, meta: u8) -> Result<()> {
        self.data.put(Self::checked(x, y, z)?, meta);
        Ok(())
    }
    pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> Result<u8> { Ok(self.sky_light.at(Self::checked(x, y, z)?)) }
    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, v: u8) -> Result<()> {
        self.sky_light.put(Self::checked(x, y, z)?, v);
        Ok(())
    }
    pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> Result<u8> { Ok(self.block_light.at(Self::checked(x, y, z)?)) }
    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, v: u8) -> Result<()> {
        self.block_light.put(Self::checked(x, y, z)?, v);
        Ok(())
    }
    pub fn get_height(&self, x: usize, z: usize) -> Result<u8> { Ok(self.height_map[Self::checked(x, 0, z).map(|_| z << 4 | x)?]) }
    pub fn set_height(&mut self, x: usize, z: usize, h: u8) -> Result<()> {
        Self::checked(x, 0, z)?;
        self.height_map[z << 4 | x] = h;
        Ok(())
    }
    pub fn recalc_heightmap(&mut self) -> Result<()> { self.rebuild_heights(); Ok(()) }
    pub fn recalc_basic_lighting(&mut self) -> Result<()> { self.init_sky_light(); Ok(()) }

    /// Raw arrays in packet order: blocks, metadata, block light, sky light.
    pub fn build_raw_payload(&self) -> Vec<u8> {
        [&self.blocks[..], self.data.as_raw(), self.block_light.as_raw(), self.sky_light.as_raw()].concat()
    }

    /// Inverse of [`build_raw_payload`](Self::build_raw_payload).
    pub fn apply_raw_payload(&mut self, raw: &[u8]) -> Result<()> {
        self.apply_region(raw, (0, 0, 0), (16, 128, 16)).map(|_| ())
    }

    /// Read one chunk's part of a map packet: the box from `lo` (inclusive) to `hi` (exclusive),
    /// all blocks first, then the three nibble arrays. Returns the number of bytes used.
    pub fn apply_region(&mut self, raw: &[u8], lo: (usize, usize, usize), hi: (usize, usize, usize)) -> Result<usize> {
        let height = hi.1 - lo.1;
        let columns = (hi.0 - lo.0) * (hi.2 - lo.2);
        let used = columns * (height + 3 * (height / 2));
        if raw.len() < used {
            return Err(MelonError::Parse(format!("bad chunk payload size: {} (expected {used})", raw.len())));
        }
        let mut at = 0;
        let mut copy = |to: &mut [u8], div: usize| {
            for x in lo.0..hi.0 {
                for z in lo.2..hi.2 {
                    let start = cell(x, lo.1, z) / div;
                    let len = height / div;
                    to[start..start + len].copy_from_slice(&raw[at..at + len]);
                    at += len;
                }
            }
        };
        copy(&mut self.blocks, 1);
        copy(&mut self.data.data, 2);
        copy(&mut self.block_light.data, 2);
        copy(&mut self.sky_light.data, 2);
        self.rebuild_heights();
        Ok(used)
    }
}

pub fn deflate_zlib(data: &[u8]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data).map_err(|e| MelonError::Message(format!("deflate failed: {e}")))?;
    enc.finish().map_err(|e| MelonError::Message(format!("deflate finish failed: {e}")))
}

pub fn inflate_zlib(data: &[u8], expected_size: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut dec = flate2::read::ZlibDecoder::new(data);
    let mut out = vec![0u8; expected_size];
    dec.read_exact(&mut out).map_err(|e| MelonError::Message(format!("inflate failed: {e}")))?;
    Ok(out)
}

impl Chunk {
    /// Minimal flat generator for offline tests (not Beta terrain parity).
    /// Layers: y=0 bedrock, y=1-2 stone, y=3 dirt, y=4 grass, above air.
    pub fn generate_flat(&mut self) -> Result<()> {
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                for y in 0..CHUNK_SIZE_Y {
                    let id = match y {
                        0 => 7, // bedrock
                        1..=2 => 1, // stone
                        3 => 3, // dirt
                        4 => 2, // grass
                        _ => 0,
                    };
                    self.set_block_id(x,y,z,id)?;
                    self.set_block_meta(x,y,z,0)?;
                    self.set_block_light(x,y,z,0)?;
                    // Simple daytime sky light: full above surface, zero below for now.
                    let sky = if y > 4 { 15 } else { 0 };
                    self.set_sky_light(x,y,z,sky)?;
                }
                self.set_height(x,z,5)?; // top solid block + 1 (grass at 4)
            }
        }
        Ok(())
    }

    /// Deterministic seeded simple terrain (NOT Beta parity). Uses reference-verified
    /// JavaRandom + OctaveNoise primitives to produce height-varied terrain for tests.
    pub fn generate_simple_terrain(&mut self, seed: i64) -> Result<()> {
        use crate::java_random::JavaRandom;
        use crate::noise::OctaveNoise;
        let mut rand = JavaRandom::new(seed);
        // Use a small octave stack (deterministic, not yf's full stack).
        let height_noise = OctaveNoise::new(&mut rand, 4);
        let detail_noise = OctaveNoise::new(&mut rand, 4);
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                let wx = (self.x * 16 + x as i32) as f64;
                let wz = (self.z * 16 + z as i32) as f64;
                let h = (height_noise.noise2(wx * 0.1, wz * 0.1) * 4.0
                    + detail_noise.noise2(wx * 0.5, wz * 0.5) * 1.5
                    + 64.0) as i32;
                let h = h.clamp(1, 120) as usize;
                for y in 0..CHUNK_SIZE_Y {
                    let id = if y == 0 { 7 }
                        else if y < h.saturating_sub(3) { 1 }
                        else if y < h { 3 }
                        else if y == h { 2 }
                        else { 0 };
                    self.set_block_id(x,y,z,id)?;
                    self.set_block_meta(x,y,z,0)?;
                    self.set_block_light(x,y,z,0)?;
                    let sky = if y > h { 15 } else { 0 };
                    self.set_sky_light(x,y,z,sky)?;
                }
                self.set_height(x,z,(h as u8).saturating_add(1))?;
            }
        }
        Ok(())
    }

    // SWARM-STUB: belongs to agent 1 (worldgen); goes away once `worldgen` has its own chunk entry point.
    /// Deterministic Beta-shaped terrain slice (density+shape+surface pass, NOT full Beta parity).
    /// Missing: real biome noise (xv/kd temp/humidity map), caves, ores, trees/features, lighting propagation.
    pub fn generate_beta_shape(&mut self, seed: i64) -> Result<()> {
        use crate::worldgen::{BetaTerrainGenerator, BiomeSource};
        let biome_source = BiomeSource::new(seed);
        let (temps, hums, top, fill) = biome_source.sample_chunk(self.x, self.z);
        let mut gen = BetaTerrainGenerator::new(seed);
        let mut blocks = gen.generate_shape(self.x, self.z, &temps, &hums);
        // Beta order: shape -> caves (sq/fv) -> surface (yf). Caves carve stone before surface paints.
        let mut caves = crate::caves::MapGenCaves::new();
        caves.generate(seed, self.x, self.z, &mut blocks);
        gen.generate_surface(self.x, self.z, &mut blocks, &top, &fill);
        // Ore/population pass (partial): counts/ranges mapped from yf, minable shape simplified.
        let mut metas = vec![0u8; CHUNK_BLOCK_COUNT];
        let mut rand = crate::java_random::JavaRandom::new(seed);
        let r1 = (rand.next_long() / 2) * 2 + 1;
        let r2 = (rand.next_long() / 2) * 2 + 1;
        rand.set_seed(((self.x as i64).wrapping_mul(r1)).wrapping_add((self.z as i64).wrapping_mul(r2)) ^ seed);
        // yf populate biome: p.a().a(baseX+16, baseZ+16)
        let bt = biome_source.get_temperatures(self.x * 16 + 16, self.z * 16 + 16, 1, 1);
        let bh = biome_source.get_humidities(self.x * 16 + 16, self.z * 16 + 16, 1, 1);
        let biome = crate::worldgen::biome_from_climate(bt[0] as f32, bh[0] as f32);
        // yf populate: c.a(base_x*0.5, base_z*0.5) where base_x = chunkX*16
        let tree_noise = gen.tree_density_noise((self.x * 16) as f64 * 0.5, (self.z * 16) as f64 * 0.5);
        // yf snow/ice pass samples temps at (baseX+8, baseZ+8, 16,16)
        let snow_t = biome_source.get_temperatures(self.x * 16 + 8, self.z * 16 + 8, 16, 16);
        let mut snow_temps = [0.5f64; 256];
        snow_temps.copy_from_slice(&snow_t);
        // World-aware populate (cross-chunk capable). Neighbors may be absent.
        let mut world = World::new();
        let mut c = Chunk::new(self.x, self.z);
        c.blocks = blocks;
        c.data = NibbleArray::new(CHUNK_BLOCK_COUNT);
        world.chunks.insert((self.x, self.z), c);
        crate::populate::populate_chunk_world(&mut world, self.x, self.z, &mut rand, biome, tree_noise, &snow_temps);
        let c = world.chunks.remove(&(self.x, self.z)).unwrap();
        let mut metas = vec![0u8; CHUNK_BLOCK_COUNT];
        for x in 0..CHUNK_SIZE_X { for z in 0..CHUNK_SIZE_Z { for y in 0..CHUNK_SIZE_Y {
            let idx = (z * CHUNK_SIZE_X + x) * CHUNK_SIZE_Y + y;
            metas[idx] = c.get_block_meta(x,y,z)?;
        }}}
        let mut blocks = c.blocks;

        // Snow/ice post-pass (yf tail): per-column temperature check.
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                let i2 = z + x * 16;
                let mut topy = 127i32;
                while topy > 0 { let id = blocks[(x * CHUNK_SIZE_Z + z) * CHUNK_SIZE_Y + topy as usize]; if id != 0 { break; } topy -= 1; }
                let temp = temps[i2] - ((topy - 64) as f64 / 64.0) * 0.3;
                if temp < 0.5 {
                    let mut y = 127i32;
                    while y > 0 { let id = blocks[(x * CHUNK_SIZE_Z + z) * CHUNK_SIZE_Y + y as usize]; if id != 0 { break; } y -= 1; }
                    if y <= 0 || y >= 127 { continue; }
                    let idx = (x * CHUNK_SIZE_Z + z) * CHUNK_SIZE_Y + y as usize;
                    let above = (x * CHUNK_SIZE_Z + z) * CHUNK_SIZE_Y + (y as usize + 1);
                    let id = blocks[idx];
                    if id == 8 || id == 9 { blocks[idx]=79; metas[idx]=0; } // water -> ice
                    else if blocks[above] == 0 && id != 0 && id != 79 && blocks[above] != 78 {
                        // place snow if block below is solid (approx ln.c() && != ice)
                        blocks[above] = 78; metas[above]=0;
                    }
                }
            }
        }
        self.blocks = blocks;
        for (i, meta) in metas.into_iter().enumerate() { self.data.put(i, meta); }
        self.init_sky_light();
        Ok(())
    }

    pub fn to_map_chunk_packet(&self) -> Result<crate::packets::Packet> {
        let raw = self.build_raw_payload();
        let compressed = deflate_zlib(&raw)?;
        Ok(crate::packets::Packet::MapChunk {
            x: self.x * 16,
            y: 0,
            z: self.z * 16,
            x_size_minus1: 15,
            y_size_minus1: 127,
            z_size_minus1: 15,
            compressed_data: compressed,
        })
    }

    /// Serialize to Beta-style chunk NBT (root -> Level).
    /// This is a minimal schema for offline persistence tests; full Beta parity requires reference verification.
    pub fn to_nbt(&self, last_update: i64, terrain_populated: bool) -> NamedTag {
        let mut level = BTreeMap::new();
        level.insert("xPos".into(), NbtTag::Int(self.x));
        level.insert("zPos".into(), NbtTag::Int(self.z));
        level.insert("LastUpdate".into(), NbtTag::Long(last_update));
        level.insert("Blocks".into(), NbtTag::ByteArray(self.blocks.clone()));
        level.insert("Data".into(), NbtTag::ByteArray(self.data.as_raw().to_vec()));
        level.insert("SkyLight".into(), NbtTag::ByteArray(self.sky_light.as_raw().to_vec()));
        level.insert("BlockLight".into(), NbtTag::ByteArray(self.block_light.as_raw().to_vec()));
        level.insert("HeightMap".into(), NbtTag::ByteArray(self.height_map.to_vec()));
        level.insert("Entities".into(), NbtTag::List { element_type: 10, items: Vec::new() });
        level.insert("TileEntities".into(), NbtTag::List { element_type: 10, items: Vec::new() });
        level.insert("TerrainPopulated".into(), NbtTag::Byte(if terrain_populated { 1 } else { 0 }));

        let mut root = BTreeMap::new();
        root.insert("Level".into(), NbtTag::Compound(level));
        NamedTag::new("", NbtTag::Compound(root))
    }

    pub fn from_nbt(tag: &NamedTag) -> Result<Self> {
        let root = tag.tag.as_compound().ok_or_else(|| MelonError::Parse("chunk NBT root must be compound".into()))?;
        let level = root.get("Level").and_then(|t| t.as_compound()).ok_or_else(|| MelonError::Parse("chunk NBT missing Level compound".into()))?;
        let x = get_i32(level, "xPos")?;
        let z = get_i32(level, "zPos")?;
        let mut chunk = Chunk::new(x, z);
        chunk.blocks = get_bytes(level, "Blocks")?;
        if chunk.blocks.len() != CHUNK_BLOCK_COUNT { return Err(MelonError::Parse("chunk Blocks length mismatch".into())); }
        let data = get_bytes(level, "Data")?;
        let sky = get_bytes(level, "SkyLight")?;
        let block = get_bytes(level, "BlockLight")?;
        let hm = get_bytes(level, "HeightMap")?;
        if data.len() != CHUNK_BLOCK_COUNT/2 || sky.len() != CHUNK_BLOCK_COUNT/2 || block.len() != CHUNK_BLOCK_COUNT/2 {
            return Err(MelonError::Parse("chunk nibble array length mismatch".into()));
        }
        if hm.len() != 256 { return Err(MelonError::Parse("chunk HeightMap length mismatch".into())); }
        chunk.data = NibbleArray::from_raw(data);
        chunk.sky_light = NibbleArray::from_raw(sky);
        chunk.block_light = NibbleArray::from_raw(block);
        chunk.height_map.copy_from_slice(&hm);
        chunk.lowest_height = chunk.height_map.iter().copied().min().unwrap_or(0).min(127);
        chunk.populated = matches!(level.get("TerrainPopulated"), Some(NbtTag::Byte(b)) if *b != 0);
        chunk.last_save = match level.get("LastUpdate") { Some(NbtTag::Long(t)) => *t, _ => 0 };
        Ok(chunk)
    }
}

fn get_i32(map: &BTreeMap<String, NbtTag>, name: &str) -> Result<i32> {
    match map.get(name) {
        Some(NbtTag::Int(v)) => Ok(*v),
        _ => Err(MelonError::Parse(format!("missing/invalid NBT int: {name}"))),
    }
}

fn get_bytes(map: &BTreeMap<String, NbtTag>, name: &str) -> Result<Vec<u8>> {
    match map.get(name) {
        Some(NbtTag::ByteArray(v)) => Ok(v.clone()),
        _ => Err(MelonError::Parse(format!("missing/invalid NBT byte array: {name}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nibble_array_roundtrip() {
        let mut n = NibbleArray::new(CHUNK_BLOCK_COUNT);
        n.set(0, 0, 0, 0xF);
        n.set(1, 0, 0, 0xA);
        n.set(15, 127, 15, 0x5);
        n.set(3, 64, 7, 0xC);
        assert_eq!(n.get(0,0,0), 0xF);
        assert_eq!(n.get(1,0,0), 0xA);
        assert_eq!(n.get(15,127,15), 0x5);
        assert_eq!(n.get(3,64,7), 0xC);
        // neighbors unchanged
        assert_eq!(n.get(2,0,0), 0);
        assert_eq!(n.get(0,1,0), 0);
    }

    #[test]
    fn chunk_set_get_block_and_meta() {
        let mut c = Chunk::new(-1, 2);
        c.set_block_id(0,0,0,1).unwrap();
        c.set_block_id(15,127,15,17).unwrap();
        c.set_block_meta(15,127,15,3).unwrap();
        c.set_sky_light(1,64,2,15).unwrap();
        c.set_block_light(1,64,2,7).unwrap();
        assert_eq!(c.get_block_id(0,0,0).unwrap(), 1);
        assert_eq!(c.get_block_id(15,127,15).unwrap(), 17);
        assert_eq!(c.get_block_meta(15,127,15).unwrap(), 3);
        assert_eq!(c.get_sky_light(1,64,2).unwrap(), 15);
        assert_eq!(c.get_block_light(1,64,2).unwrap(), 7);
        assert_eq!(c.x, -1);
        assert_eq!(c.z, 2);
    }

    #[test]
    fn chunk_heightmap_recalc_simple() {
        let mut c = Chunk::new(0,0);
        c.set_block_id(5, 40, 6, 3).unwrap(); // dirt
        c.recalc_heightmap().unwrap();
        assert_eq!(c.get_height(5,6).unwrap(), 41);
    }

    #[test]
    fn chunk_payload_roundtrip() {
        let mut c = Chunk::new(1, -2);
        c.set_block_id(0,0,0,2).unwrap();
        c.set_block_id(15,127,15,17).unwrap();
        c.set_block_meta(15,127,15,3).unwrap();
        c.set_sky_light(1,64,2,15).unwrap();
        c.set_block_light(1,64,2,7).unwrap();
        let raw = c.build_raw_payload();
        assert_eq!(raw.len(), CHUNK_BLOCK_COUNT * 5 / 2);
        let mut c2 = Chunk::new(1,-2);
        c.recalc_heightmap().unwrap();
        c2.apply_raw_payload(&raw).unwrap();
        assert_eq!(c2, c);
    }

    #[test]
    fn chunk_payload_deflate_roundtrip() {
        let mut c = Chunk::new(0,0);
        c.set_block_id(5,40,6,3).unwrap();
        c.set_block_meta(5,40,6,1).unwrap();
        let raw = c.build_raw_payload();
        let compressed = deflate_zlib(&raw).unwrap();
        assert!(!compressed.is_empty());
        let inflated = inflate_zlib(&compressed, raw.len()).unwrap();
        assert_eq!(inflated, raw);
    }

    #[test]
    fn flat_chunk_generates_and_encodes_mapchunk() {
        let mut c = Chunk::new(0, 0);
        c.generate_flat().unwrap();
        assert_eq!(c.get_block_id(0,0,0).unwrap(), 7); // bedrock
        assert_eq!(c.get_block_id(0,4,0).unwrap(), 2); // grass
        assert_eq!(c.get_block_id(0,5,0).unwrap(), 0); // air
        assert_eq!(c.get_height(0,0).unwrap(), 5);
        let pkt = c.to_map_chunk_packet().unwrap();
        match pkt {
            crate::packets::Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
                assert_eq!((x,y,z), (0,0,0));
                assert_eq!((x_size_minus1,y_size_minus1,z_size_minus1), (15,127,15));
                let raw = inflate_zlib(&compressed_data, CHUNK_BLOCK_COUNT * 5 / 2).unwrap();
                let mut c2 = Chunk::new(0,0);
                c2.apply_raw_payload(&raw).unwrap();
                assert_eq!(c2.get_block_id(0,4,0).unwrap(), 2);
            }
            _ => panic!("wrong packet"),
        }
    }

    #[test]
    fn chunk_nbt_roundtrip() {
        let mut c = Chunk::new(-3, 7);
        c.generate_flat().unwrap();
        c.set_block_id(1, 10, 1, 20).unwrap();
        let named = c.to_nbt(12345, true);
        let decoded = Chunk::from_nbt(&named).unwrap();
        assert_eq!(decoded, c);
    }

    #[test]
    fn chunk_nbt_gzip_file_roundtrip() {
        let mut c = Chunk::new(2, -1);
        c.generate_flat().unwrap();
        let named = c.to_nbt(99, false);
        let gz = crate::nbt::write_gzip(&named).unwrap();
        let back = crate::nbt::read_gzip(&gz).unwrap();
        let decoded = Chunk::from_nbt(&back).unwrap();
        assert_eq!(decoded, c);
    }

    #[test]
    fn simple_terrain_is_deterministic() {
        let mut a = Chunk::new(3, -2);
        let mut b = Chunk::new(3, -2);
        a.generate_simple_terrain(12345).unwrap();
        b.generate_simple_terrain(12345).unwrap();
        assert_eq!(a, b);
        // different seed should differ (very likely)
        let mut c = Chunk::new(3, -2);
        c.generate_simple_terrain(54321).unwrap();
        assert_ne!(a.blocks, c.blocks);
    }
}
