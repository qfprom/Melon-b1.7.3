//! Biome colours of plants.

use super::block_mesh::tall_grass_sample;
use super::jar::Image;
use super::snapshot::{color_map_index, ColumnColor};
use super::source::{cell, WorldSource};

pub const SPRUCE: [u8; 3] = [0x61, 0x99, 0x61];
pub const BIRCH: [u8; 3] = [0x80, 0xa7, 0x55];
const WIRE: [u8; 3] = [0x80, 0, 0];

/// The 256x256 colour tables for grass and leaves. Beta reads them again with every texture pack.
pub struct ColorMaps {
    grass: Vec<[u8; 3]>,
    foliage: Vec<[u8; 3]>,
}

fn table(img: &Image) -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = img.rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect();
    out.resize(256 * 256, [255; 3]);
    out
}

impl ColorMaps {
    pub fn new(grass: &Image, foliage: &Image) -> Self {
        Self { grass: table(grass), foliage: table(foliage) }
    }

    pub fn column(&self, w: &dyn WorldSource, x: i32, z: i32) -> ColumnColor {
        let c = w.climate(x, z);
        let i = color_map_index(c.temperature, c.humidity);
        ColumnColor { grass: self.grass[i], foliage: self.foliage[i] }
    }

    /// Colour of a block's crumbs. Only the metadata now in the world counts, even if the block is already gone.
    pub fn block(&self, w: &dyn WorldSource, id: u8, [x, y, z]: [i32; 3]) -> [u8; 3] {
        let meta = || cell(w, x, y, z).meta;
        match id {
            2 => self.column(w, x, z).grass,
            18 if meta() & 1 == 1 => SPRUCE,
            18 if meta() & 2 == 2 => BIRCH,
            18 => self.column(w, x, z).foliage,
            31 if meta() != 0 => {
                let (dx, dz) = tall_grass_sample(x, y, z);
                self.column(w, x + dx, z + dz).grass
            }
            55 => WIRE,
            _ => [255; 3],
        }
    }
}
