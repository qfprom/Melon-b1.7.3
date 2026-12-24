//! What server packets do to the world of a client.

use super::region::{ChunkArraysMut, Region};
use crate::packets::Packet;
use crate::world::{Chunk, NibbleArray, World};

/// World operations that server packets cause on a client.
pub trait ClientWorld {
    /// Create an empty chunk, also in place of one that is there, or drop one.
    fn prepare_chunk(&mut self, cx: i32, cz: i32, load: bool);
    /// Overwrite a box with blocks, metadata and light.
    fn apply_region(&mut self, region: &Region, raw: &[u8]);
    fn set_block(&mut self, x: i32, y: i32, z: i32, block: u8, meta: u8);
    fn block(&self, x: i32, y: i32, z: i32) -> (u8, u8);
    /// Forget every chunk: login or another dimension.
    fn reset(&mut self, dimension: i8);
    /// A piston moves or a note block plays. A world that shows this changes the blocks by itself.
    fn act_on_block(&mut self, _at: (i32, i32, i32), _a: u8, _b: u8) {}
    /// An explosion packet. False when the world leaves it to the client to take the blocks away.
    fn explode(&mut self, _packet: &Packet) -> bool {
        false
    }
    /// Blocks that the world changed by itself since the last call, with what was there before.
    fn take_guesses(&mut self) -> Vec<((i32, i32, i32), (u8, u8))> {
        Vec::new()
    }
}

impl ClientWorld for World {
    fn prepare_chunk(&mut self, cx: i32, cz: i32, load: bool) {
        self.tile_entities.take_chunk(cx, cz);
        if !load {
            self.remove_chunk(cx, cz);
        } else {
            let mut chunk = Chunk::new(cx, cz);
            // The game fills new client chunks with full sky light.
            chunk.sky_light = NibbleArray::from_raw(vec![0xFF; chunk.sky_light.as_raw().len()]);
            self.put_chunk(chunk);
        }
    }

    fn apply_region(&mut self, region: &Region, raw: &[u8]) {
        region.distribute(raw, |cx, cz, apply| {
            let Some(chunk) = self.chunks.get_mut(&(cx, cz)) else { return };
            let mut meta = chunk.data.as_raw().to_vec();
            let mut block_light = chunk.block_light.as_raw().to_vec();
            let mut sky_light = chunk.sky_light.as_raw().to_vec();
            apply(ChunkArraysMut {
                blocks: &mut chunk.blocks,
                meta: &mut meta,
                block_light: &mut block_light,
                sky_light: &mut sky_light,
            });
            chunk.data = NibbleArray::from_raw(meta);
            chunk.block_light = NibbleArray::from_raw(block_light);
            chunk.sky_light = NibbleArray::from_raw(sky_light);
            let _ = chunk.recalc_heightmap();
        });
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32, block: u8, meta: u8) {
        if self.set_block_raw(x, y, z, block, meta) {
            self.mark_block_changed(x, y, z);
        }
    }

    fn block(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        (self.get_block(x, y, z).unwrap_or(0), self.get_block_meta(x, y, z).unwrap_or(0))
    }

    fn reset(&mut self, dimension: i8) {
        self.chunks.clear();
        self.tile_entities.clear();
        self.set_dimension(dimension as i32);
    }
}
