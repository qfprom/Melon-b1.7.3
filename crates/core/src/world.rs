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

    pub fn set_block_id(&mut self, x: usize, y: usize, z: usize, id: u8) -> Result<()> {
        let i = Self::block_index(x, y, z)?;
        self.blocks[i] = id;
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
    pub fn recalc_heightmap_column(&mut self, x: usize, z: usize) -> Result<()> {
        let mut y: i32 = CHUNK_SIZE_Y as i32 - 1;
        while y > 0 {
            let id = self.get_block_id(x, y as usize, z)?;
            if id != 0 { // placeholder: any non-air blocks light
                break;
            }
            y -= 1;
        }
        self.set_height(x, z, (y + 1) as u8)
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
}
