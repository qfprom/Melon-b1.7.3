//! A copy of the blocks around a section, so meshing can run on another thread while the world changes.

use super::block_info::{self as info, Neighbours};
use super::block_mesh::BlockView;
use std::hash::{DefaultHasher, Hasher};

const HEIGHT: i32 = 128;
const OUTSIDE: Cell = Cell { id: 0, meta: 0, sky: 0, block: 0 };

/// One block with its light, as stored in the chunk.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub id: u8,
    pub meta: u8,
    pub sky: u8,
    pub block: u8,
}

/// Grass and foliage colour of one column.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnColor {
    pub grass: [u8; 3],
    pub foliage: [u8; 3],
}

pub struct Snapshot {
    min: [i32; 3],
    size: [i32; 3],
    /// Column by column.
    cells: Vec<Cell>,
    colors: Vec<ColumnColor>,
    color_min: [i32; 2],
    color_size: [i32; 2],
    /// How much the time of day and weather dim skylight, 0 to 11.
    sky_dimming: u8,
    brightness: [f32; 16],
}

/// Blocks further out than this never change how a block looks. Portals look furthest: two past their neighbour.
pub const BLOCK_MARGIN: i32 = 3;
/// Tall grass takes its colour from up to this many blocks away, towards positive x and z.
pub const COLOR_MARGIN: i32 = 31;

impl Snapshot {
    /// Copies a box of blocks (with `BLOCK_MARGIN` around it) starting at `min`.
    pub fn new(
        min: [i32; 3],
        size: [i32; 3],
        sky_dimming: u8,
        brightness: [f32; 16],
        mut cell: impl FnMut(i32, i32, i32) -> Cell,
        color: impl FnMut(i32, i32) -> ColumnColor,
    ) -> Self {
        let column = |x, z, y0, out: &mut [Cell]| (y0..).zip(out).for_each(|(y, c)| *c = cell(x, y, z));
        Self::from_columns(min, size, sky_dimming, brightness, column, color)
    }

    /// Like `new`, for blocks that come in columns: `column(x, z, y0, out)` fills `out` from height `y0` up.
    pub fn from_columns(
        min: [i32; 3],
        size: [i32; 3],
        sky_dimming: u8,
        brightness: [f32; 16],
        mut column: impl FnMut(i32, i32, i32, &mut [Cell]),
        mut color: impl FnMut(i32, i32) -> ColumnColor,
    ) -> Self {
        let color_min = [min[0], min[2]];
        let color_size = [size[0] + COLOR_MARGIN, size[2] + COLOR_MARGIN];
        let min = min.map(|v| v - BLOCK_MARGIN);
        let size = size.map(|v| v + 2 * BLOCK_MARGIN);
        let mut cells = vec![OUTSIDE; (size[0] * size[1] * size[2]) as usize];
        // The part of each column that lies in the world.
        let (y0, y1) = (min[1].clamp(0, HEIGHT), (min[1] + size[1]).clamp(0, HEIGHT));
        let part = (y0 - min[1]) as usize..(y1 - min[1]) as usize;
        for (i, out) in cells.chunks_exact_mut(size[1] as usize).enumerate() {
            let i = i as i32;
            column(min[0] + i / size[2], min[2] + i % size[2], y0, &mut out[part.clone()]);
        }
        let tinted = cells.iter().any(|c| matches!(c.id, 2 | 18 | 31));
        let mut colors = Vec::new();
        if tinted {
            for z in color_min[1]..color_min[1] + color_size[1] {
                for x in color_min[0]..color_min[0] + color_size[0] {
                    colors.push(color(x, z));
                }
            }
        }
        Self { min, size, cells, colors, color_min, color_size, sky_dimming, brightness }
    }

    /// Fingerprint of all that decides how these blocks look. Still and flowing liquid look alike: a lake that
    /// settles changes blocks for minutes and looks the same all the time.
    pub fn look(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        let mut words = [0u32; 256];
        for cells in self.cells.chunks(words.len()) {
            for (word, c) in words.iter_mut().zip(cells) {
                let id = if matches!(c.id, 8 | 10) { c.id + 1 } else { c.id };
                *word = u32::from_le_bytes([id, c.meta, c.sky, c.block]);
            }
            hash.write(bytemuck::cast_slice(&words[..cells.len()]));
        }
        for c in &self.colors {
            hash.write(&c.grass);
            hash.write(&c.foliage);
        }
        hash.write_u8(self.sky_dimming);
        hash.write(bytemuck::cast_slice(&self.brightness));
        hash.finish()
    }

    /// Nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|c| c.id == 0)
    }

    pub fn has_skylight(&self) -> bool {
        self.cells.iter().any(|c| c.sky > 0)
    }

    fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
        let p = [x - self.min[0], y - self.min[1], z - self.min[2]];
        if (0..3).any(|i| p[i] < 0 || p[i] >= self.size[i]) {
            return OUTSIDE;
        }
        self.cells[((p[0] * self.size[2] + p[2]) * self.size[1] + p[1]) as usize]
    }

    fn color(&self, x: i32, z: i32) -> ColumnColor {
        let (cx, cz) = (x - self.color_min[0], z - self.color_min[1]);
        if cx < 0 || cz < 0 || cx >= self.color_size[0] || cz >= self.color_size[1] {
            return ColumnColor::default();
        }
        self.colors.get((cz * self.color_size[0] + cx) as usize).copied().unwrap_or_default()
    }

    /// Light stored in one cell. Above the world it is open sky, below it is dark.
    fn stored_light(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            0
        } else if y >= HEIGHT {
            15u8.saturating_sub(self.sky_dimming)
        } else {
            let c = self.cell(x, y, z);
            c.sky.saturating_sub(self.sky_dimming).max(c.block)
        }
    }
}

impl Neighbours for Snapshot {
    fn id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.cell(x, y, z).id
    }
}

impl BlockView for Snapshot {
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 {
        self.cell(x, y, z).meta
    }

    fn light(&self, x: i32, y: i32, z: i32) -> u8 {
        if !info::borrows_light(self.id(x, y, z)) {
            return self.stored_light(x, y, z);
        }
        [(0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
            .map(|(dx, dy, dz)| self.stored_light(x + dx, y + dy, z + dz))
            .into_iter()
            .max()
            .unwrap_or(0)
    }

    fn brightness_table(&self) -> &[f32; 16] {
        &self.brightness
    }

    fn grass_color(&self, x: i32, z: i32) -> [u8; 3] {
        self.color(x, z).grass
    }

    fn foliage_color(&self, x: i32, z: i32) -> [u8; 3] {
        self.color(x, z).foliage
    }
}

/// Brightness of each light level. The darkest level is 5% in the overworld and 10% in the Nether.
pub fn brightness_table(nether: bool) -> [f32; 16] {
    let floor: f32 = if nether { 0.1 } else { 0.05 };
    std::array::from_fn(|level| {
        let dark = 1.0 - level as f32 / 15.0;
        (1.0 - dark) / (dark * 3.0 + 1.0) * (1.0 - floor) + floor
    })
}

/// Index into the 256x256 grass and foliage colour maps for a climate.
pub fn color_map_index(temperature: f64, humidity: f64) -> usize {
    let wet = humidity * temperature;
    let row = ((1.0 - wet) * 255.0) as usize;
    let column = ((1.0 - temperature) * 255.0) as usize;
    row << 8 | column
}
