// SWARM-STUB: saves replaced the BTreeMap compounds with nbt::Compound here. Saving itself goes through
// save::ChunkRecord; Chunk::to_nbt writes no entities, so it must not be used for world files.
use crate::nbt::{Compound, NamedTag, NbtTag};
use crate::{MelonError, Result};

pub const CHUNK_SIZE_X: usize = 16;
pub const CHUNK_SIZE_Y: usize = 128;
pub const CHUNK_SIZE_Z: usize = 16;
pub const CHUNK_BLOCK_COUNT: usize = CHUNK_SIZE_X * CHUNK_SIZE_Y * CHUNK_SIZE_Z; // 32768

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NibbleArray {
    data: Vec<u8>,
}

impl NibbleArray {
    pub fn new(size: usize) -> Self {
        Self { data: vec![0; (size + 1) / 2] }
    }

    pub fn from_raw(data: Vec<u8>) -> Self { Self { data } }
    pub fn as_raw(&self) -> &[u8] { &self.data }

    fn index(x: usize, y: usize, z: usize) -> usize {
        (y + (z << 7) + (x << 11)) as usize
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0x0F } else { (byte >> 4) & 0x0F }
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, value: u8) {
        let i = Self::index(x, y, z);
        let byte_index = i >> 1;
        let v = value & 0x0F;
        let cur = self.data[byte_index];
        self.data[byte_index] = if i & 1 == 0 {
            (cur & 0xF0) | v
        } else {
            (cur & 0x0F) | (v << 4)
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<u8>,      // 32768
    pub data: NibbleArray,    // metadata
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: [u8; 256],
}

use std::collections::HashMap;

pub struct World {
    pub chunks: HashMap<(i32,i32), Chunk>,
}

impl World {
    pub fn new() -> Self { Self { chunks: HashMap::new() } }
    pub fn has_chunk(&self, cx:i32, cz:i32) -> bool { self.chunks.contains_key(&(cx,cz)) }
    pub fn get_chunk(&self, cx:i32, cz:i32) -> Option<&Chunk> { self.chunks.get(&(cx,cz)) }
    pub fn put_chunk(&mut self, chunk: Chunk) { self.chunks.insert((chunk.x, chunk.z), chunk); }
    pub fn remove_chunk(&mut self, cx:i32, cz:i32) -> Option<Chunk> { self.chunks.remove(&(cx,cz)) }
    pub fn can_see_sky(&self, x:i32, y:i32, z:i32) -> bool {
        // Java lm.c: y >= heightmap[z<<4|x]
        if y < 0 || y >= 128 { return false; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        if let Some(c) = self.chunks.get(&(cx,cz)) {
            let hm = c.get_height(lx, lz).unwrap_or(0) as i32;
            if hm > 0 {
                return y >= hm;
            }
        }
        // fallback scan when heightmap unavailable
        let mut yy = y;
        while yy < 128 {
            if let Some(id) = self.get_block(x, yy, z) {
                if id != 0 && id != 18 && id != 6 && id != 37 && id != 38 && id != 39 && id != 40 && id != 78 && id != 20 {
                    return false;
                }
            }
            yy += 1;
        }
        true
    }

    pub fn get_light(&self, x:i32, y:i32, z:i32) -> u8 {
        if y < 0 || y >= 128 { return 0; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        if let Some(c) = self.chunks.get(&(cx,cz)) {
            let s = c.sky_light.get(lx,y as usize,lz);
            let b = c.block_light.get(lx,y as usize,lz);
            if s>b {s} else {b}
        } else { 15 }
    }
    pub fn get_or_create_chunk(&mut self, cx:i32, cz:i32) -> &mut Chunk {
        self.chunks.entry((cx,cz)).or_insert_with(|| Chunk::new(cx,cz))
    }
    pub fn get_block(&self, x:i32, y:i32, z:i32) -> Option<u8> {
        if y < 0 || y >= 128 { return None; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        self.chunks.get(&(cx,cz)).and_then(|c| c.get_block_id(lx, y as usize, lz).ok())
    }
    pub fn get_block_meta(&self, x:i32, y:i32, z:i32) -> Option<u8> {
        if y < 0 || y >= 128 { return None; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        self.chunks.get(&(cx,cz)).and_then(|c| c.get_block_meta(lx, y as usize, lz).ok())
    }
    pub fn set_block(&mut self, x:i32, y:i32, z:i32, id:u8, meta:u8) {
        if y < 0 || y >= 128 { return; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        let c = self.chunks.entry((cx,cz)).or_insert_with(|| Chunk::new(cx,cz));
        let _ = c.set_block_id(lx, y as usize, lz, id);
        let _ = c.set_block_meta(lx, y as usize, lz, meta);
    }
    pub fn set_block_meta(&mut self, x:i32, y:i32, z:i32, meta:u8) {
        if y < 0 || y >= 128 { return; }
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        if let Some(c) = self.chunks.get_mut(&(cx,cz)) { let _ = c.set_block_meta(lx, y as usize, lz, meta); }
    }

    pub fn generate_terrain_chunk(&mut self, seed:i64, cx:i32, cz:i32) -> Result<()> {
        let mut c = Chunk::new(cx,cz);
        c.generate_beta_shape(seed)?; // includes populate (single-chunk) for now
        self.chunks.insert((cx,cz), c);
        Ok(())
    }
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Self {
        Self {
            x,
            z,
            blocks: vec![0; CHUNK_BLOCK_COUNT],
            data: NibbleArray::new(CHUNK_BLOCK_COUNT),
            sky_light: NibbleArray::new(CHUNK_BLOCK_COUNT),
            block_light: NibbleArray::new(CHUNK_BLOCK_COUNT),
            height_map: [0; 256],
        }
    }

    fn block_index(x: usize, y: usize, z: usize) -> Result<usize> {
        if x >= CHUNK_SIZE_X || y >= CHUNK_SIZE_Y || z >= CHUNK_SIZE_Z {
            return Err(MelonError::Parse(format!("block out of chunk bounds: {x},{y},{z}")));
        }
        Ok(y + (z << 7) + (x << 11))
    }

    fn hm_index(x: usize, z: usize) -> Result<usize> {
        if x >= CHUNK_SIZE_X || z >= CHUNK_SIZE_Z {
            return Err(MelonError::Parse(format!("heightmap out of bounds: {x},{z}")));
        }
        Ok(z << 4 | x)
    }

    pub fn get_block_id(&self, x: usize, y: usize, z: usize) -> Result<u8> {
        Ok(self.blocks[Self::block_index(x, y, z)?])
    }

    fn heightmap_blocks_light(id: u8) -> bool {
        // Approx Beta opacity for heightmap: air/leaves/saplings/flowers/torches etc do not raise heightmap like solids.
        // Leaves (18) are special in Beta (they block skylight propagation differently) but heightmap usually treats them as blocking.
        // For now treat non-air, non-transparent-decor as blocking.
        !matches!(id, 0|6|8|9|10|11|20|37|38|39|40|50|51|59|63|64|65|66|71|72|76|77|78|83|90)
    }

    pub fn set_block_id(&mut self, x: usize, y: usize, z: usize, id: u8) -> Result<()> {
        let i = Self::block_index(x, y, z)?;
        let old = self.blocks[i];
        self.blocks[i] = id;
        let hm_i = Self::hm_index(x, z)?;
        let hm = self.height_map[hm_i] as usize;
        if Self::heightmap_blocks_light(id) {
            if y >= hm {
                self.height_map[hm_i] = (y + 1) as u8;
            }
        } else if old != id && y == hm.saturating_sub(1) {
            // recompute downward
            let mut top = y as i32;
            while top > 0 {
                let bid = self.blocks[Self::block_index(x, top as usize, z)?];
                if Self::heightmap_blocks_light(bid) { break; }
                top -= 1;
            }
            // if top is 0 and block at 0 doesn't block, heightmap is 0
            let new_hm = if top == 0 && !Self::heightmap_blocks_light(self.blocks[Self::block_index(x,0,z)?]) { 0 } else { (top + 1) as u8 as usize };
            self.height_map[hm_i] = new_hm as u8;
        }
        Ok(())
    }

    pub fn get_block_meta(&self, x: usize, y: usize, z: usize) -> Result<u8> {
        Self::block_index(x, y, z)?; // bounds check
        Ok(self.data.get(x, y, z))
    }

    pub fn set_block_meta(&mut self, x: usize, y: usize, z: usize, meta: u8) -> Result<()> {
        Self::block_index(x, y, z)?;
        self.data.set(x, y, z, meta);
        Ok(())
    }

    pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> Result<u8> {
        Self::block_index(x, y, z)?; Ok(self.sky_light.get(x, y, z))
    }
    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, v: u8) -> Result<()> {
        Self::block_index(x, y, z)?; self.sky_light.set(x, y, z, v); Ok(())
    }
    pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> Result<u8> {
        Self::block_index(x, y, z)?; Ok(self.block_light.get(x, y, z))
    }
    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, v: u8) -> Result<()> {
        Self::block_index(x, y, z)?; self.block_light.set(x, y, z, v); Ok(())
    }

    pub fn get_height(&self, x: usize, z: usize) -> Result<u8> {
        Ok(self.height_map[Self::hm_index(x, z)?])
    }
    pub fn set_height(&mut self, x: usize, z: usize, h: u8) -> Result<()> {
        let i = Self::hm_index(x, z)?; self.height_map[i] = h; Ok(())
    }

    /// Minimal heightmap recompute (Beta-like top solid scan from top down).
    /// This is a placeholder; real opacity table comes later.
    pub fn recalc_heightmap(&mut self) -> Result<()> {
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                self.recalc_heightmap_column(x,z)?;
            }
        }
        Ok(())
    }

    pub fn recalc_heightmap_column(&mut self, x: usize, z: usize) -> Result<()> {
        let mut y: i32 = CHUNK_SIZE_Y as i32 - 1;
        while y >= 0 {
            let id = self.get_block_id(x, y as usize, z)?;
            if Self::heightmap_blocks_light(id) {
                return self.set_height(x, z, (y + 1) as u8);
            }
            y -= 1;
        }
        self.set_height(x, z, 0)
    }

    /// Build raw Beta chunk payload: block IDs + metadata + block light + sky light.
    /// This matches the inflated layout used by MapChunk packet (ef) for a full chunk.
    pub fn build_raw_payload(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(CHUNK_BLOCK_COUNT * 5 / 2);
        out.extend_from_slice(&self.blocks);
        out.extend_from_slice(self.data.as_raw());
        out.extend_from_slice(self.block_light.as_raw());
        out.extend_from_slice(self.sky_light.as_raw());
        out
    }

    pub fn apply_raw_payload(&mut self, data: &[u8]) -> Result<()> {
        let expected = CHUNK_BLOCK_COUNT * 5 / 2;
        if data.len() != expected {
            return Err(MelonError::Parse(format!("bad chunk payload size: {} (expected {})", data.len(), expected)));
        }
        let n = CHUNK_BLOCK_COUNT;
        let n2 = n / 2;
        self.blocks.copy_from_slice(&data[0..n]);
        self.data = NibbleArray::from_raw(data[n..n+n2].to_vec());
        self.block_light = NibbleArray::from_raw(data[n+n2..n+n2*2].to_vec());
        self.sky_light = NibbleArray::from_raw(data[n+n2*2..n+n2*3].to_vec());
        self.recalc_heightmap()?;
        Ok(())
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
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                for y in 0..CHUNK_SIZE_Y {
                    let idx = ((z * CHUNK_SIZE_X + x) * CHUNK_SIZE_Y + y);
                    self.set_block_meta(x,y,z,metas[idx])?;
                    self.set_block_light(x,y,z,0)?;
                    let id = self.get_block_id(x,y,z)?;
                    let sky = if id == 0 { 15 } else { 0 };
                    self.set_sky_light(x,y,z,sky)?;
                }
                self.recalc_heightmap_column(x,z)?;
            }
        }
        Ok(())
    }

    /// Simple lighting pass (NOT full Beta parity).
    /// Top-down sky light and basic block-light flood fill.
    pub fn recalc_basic_lighting(&mut self) -> Result<()> {
        // sky light top-down
        for x in 0..CHUNK_SIZE_X {
            for z in 0..CHUNK_SIZE_Z {
                let mut sky: u8 = 15;
                for y in (0..CHUNK_SIZE_Y).rev() {
                    let id = self.get_block_id(x,y,z)?;
                    let opacity = match id { 0 => 0, 18 => 1, 8|9|79 => 2, _ => 15 }; // rough
                    if opacity >= 15 { sky = 0; }
                    else if opacity > 0 { sky = sky.saturating_sub(opacity); }
                    self.set_sky_light(x,y,z,sky)?;
                    let emit = match id { 10|11|50|51|89 => 14, 62 => 13, 76 => 7, 74 => 9, _ => 0u8 };
                    self.set_block_light(x,y,z,emit)?;
                }
            }
        }
        // simple block light flood (few iterations)
        for _ in 0..8 {
            for x in 0..CHUNK_SIZE_X { for z in 0..CHUNK_SIZE_Z { for y in 0..CHUNK_SIZE_Y {
                let mut best = self.get_block_light(x,y,z)?;
                for (dx,dy,dz) in [(-1i32,0i32,0i32),(1,0,0),(0,-1,0),(0,1,0),(0,0,-1),(0,0,1)] {
                    let nx=x as i32+dx; let ny=y as i32+dy; let nz=z as i32+dz;
                    if nx<0||nx>=16||ny<0||ny>=128||nz<0||nz>=16 { continue; }
                    let n = self.get_block_light(nx as usize,ny as usize,nz as usize)?;
                    if n>0 { let v=n-1; if v>best { best=v; } }
                }
                self.set_block_light(x,y,z,best)?;
            }}}
        }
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
        let mut level = Compound::new();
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

        let mut root = Compound::new();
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
        Ok(chunk)
    }
}

fn get_i32(map: &Compound, name: &str) -> Result<i32> {
    match map.get(name) {
        Some(NbtTag::Int(v)) => Ok(*v),
        _ => Err(MelonError::Parse(format!("missing/invalid NBT int: {name}"))),
    }
}

fn get_bytes(map: &Compound, name: &str) -> Result<Vec<u8>> {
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
        c.recalc_heightmap_column(5,6).unwrap();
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
