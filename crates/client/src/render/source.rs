//! What the renderer reads from the running world.

use super::block_info as info;
use super::environment::Dimension;
use super::snapshot::Cell;
use super::util::floor;

pub const HEIGHT: i32 = 128;

/// Climate of one column.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Climate {
    /// Both 0..1, as the biome generator returns them.
    pub temperature: f64,
    pub humidity: f64,
    /// The raw noise the sky colour is taken from (temperature before scaling).
    pub sky: f64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Precipitation {
    None,
    Rain,
    Snow,
}

impl Climate {
    /// What falls from the clouds in the overworld. Biomes are looked up in 64 steps per axis.
    pub fn precipitation(&self) -> Precipitation {
        let step = |v: f64| f64::from((v * 63.0) as i32) as f32 / 63.0;
        let t = step(self.temperature);
        let wet = step(self.humidity) * t;
        let (dry, soggy) = (wet < 0.2, wet > 0.5 && t < 0.7);
        if t < 0.1 || (t < 0.5 && !soggy) {
            Precipitation::Snow // tundra and taiga
        } else if dry && t >= 0.95 {
            Precipitation::None // desert
        } else {
            Precipitation::Rain
        }
    }
}

/// Read access to the world. Positions outside loaded chunks read as air without light.
pub trait WorldSource {
    /// Block and stored light; `y` is within 0..128.
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell;
    /// Cells of one column, from `y0` up.
    fn column(&self, x: i32, z: i32, y0: i32, out: &mut [Cell]) {
        (y0..).zip(out).for_each(|(y, c)| *c = self.cell(x, y, z));
    }
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool;
    /// The same as the rules of the game see it. In a server's world a chunk counts that has not come yet: it is
    /// air without light.
    fn counts_as_loaded(&self, cx: i32, cz: i32) -> bool {
        self.chunk_loaded(cx, cz)
    }
    fn climate(&self, x: i32, z: i32) -> Climate;
    fn dimension(&self) -> Dimension;
    /// World time in ticks.
    fn time(&self) -> i64;
    /// Rain strength, 0..1.
    fn rain(&self, partial: f32) -> f32;
    /// Thunder strength times rain strength, 0..1.
    fn thunder(&self, partial: f32) -> f32;
    /// Ticks the sky stays lit by the last lightning bolt.
    fn sky_flash(&self) -> i32;
    /// How much time and weather dim skylight, 0 to 11.
    fn sky_dimming(&self) -> u8;
    fn spawn(&self) -> [i32; 3];
    /// Collision boxes (min corner, max corner) of blocks and boats touching a box.
    fn collision_boxes(&self, area: [f64; 6]) -> Vec<[f64; 6]>;
    /// Outline of a block in world coordinates.
    fn selection_box(&self, x: i32, y: i32, z: i32) -> [f64; 6];
    /// The box that the block's type has at the moment, relative to the block. Asking for the outline or for
    /// collisions can change it for some types; asking for this never does.
    fn block_bounds(&self, x: i32, y: i32, z: i32) -> [f64; 6];
    /// First block hit between two points.
    fn ray_hit(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]>;
}

pub fn cell(w: &dyn WorldSource, x: i32, y: i32, z: i32) -> Cell {
    if (0..HEIGHT).contains(&y) {
        w.cell(x, y, z)
    } else {
        Cell::default()
    }
}

/// Light level of a cell after dimming. Slabs, stairs and farmland take the brightest neighbour.
pub fn light_level(w: &dyn WorldSource, x: i32, y: i32, z: i32) -> u8 {
    let dim = w.sky_dimming();
    let stored = |x: i32, y: i32, z: i32| match y {
        i32::MIN..=-1 => 0,
        _ => {
            // above the world the topmost cell counts
            let c = w.cell(x, y.min(HEIGHT - 1), z);
            c.sky.saturating_sub(dim).max(c.block)
        }
    };
    if info::borrows_light(cell(w, x, y, z).id) {
        [(0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
            .into_iter()
            .map(|(dx, dy, dz)| stored(x + dx, y + dy, z + dz))
            .fold(0, u8::max)
    } else {
        stored(x, y, z)
    }
}

pub fn brightness(w: &dyn WorldSource, x: i32, y: i32, z: i32) -> f32 {
    w.dimension().brightness_table()[light_level(w, x, y, z) as usize]
}

/// First free height above everything rain cannot pass, or -1 for an open column.
pub fn rain_floor(w: &dyn WorldSource, x: i32, z: i32) -> i32 {
    (1..HEIGHT)
        .rev()
        .find(|&y| {
            let id = w.cell(x, y, z).id;
            id != 0 && (info::blocks_movement(id) || info::fluid(id).is_some())
        })
        .map_or(-1, |y| y + 1)
}

/// The fluid around a viewer's eyes. `pos` is the entity position, which for players is at eye height.
pub fn fluid_at_eyes(w: &dyn WorldSource, pos: [f64; 3]) -> Option<info::Fluid> {
    let eye = pos[1] + f64::from(0.12f32);
    let (x, y, z) = (floor(pos[0]), floor(eye), floor(pos[2]));
    let c = cell(w, x, y, z);
    let fluid = info::fluid(c.id)?;
    let surface = (y + 1) as f32 - (info::fluid_gap(c.meta) - 0.11111111);
    (eye < f64::from(surface)).then_some(fluid)
}

/// Rain reaches this block.
pub fn rained_on(w: &dyn WorldSource, x: i32, y: i32, z: i32) -> bool {
    f64::from(w.rain(1.0)) > 0.2
        && (y >= HEIGHT || cell(w, x, y, z).sky == 15)
        && rain_floor(w, x, z) <= y
        && w.dimension() == Dimension::Overworld
        && w.climate(x, z).precipitation() == Precipitation::Rain
}

/// A sound the shell should play.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Sound {
    pub name: &'static str,
    pub pos: [f64; 3],
    pub volume: f32,
    pub pitch: f32,
}

/// A world for tests.
#[cfg(test)]
pub mod fake {
    use super::*;

    /// Nothing but blocks, given by their place.
    pub struct Cells<F>(pub F);

    impl<F: Fn(i32, i32, i32) -> Cell> WorldSource for Cells<F> {
        fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
            self.0(x, y, z)
        }
        fn chunk_loaded(&self, _: i32, _: i32) -> bool {
            true
        }
        fn climate(&self, _: i32, _: i32) -> Climate {
            Climate::default()
        }
        fn dimension(&self) -> Dimension {
            Dimension::Overworld
        }
        fn time(&self) -> i64 {
            0
        }
        fn rain(&self, _: f32) -> f32 {
            0.0
        }
        fn thunder(&self, _: f32) -> f32 {
            0.0
        }
        fn sky_flash(&self) -> i32 {
            0
        }
        fn sky_dimming(&self) -> u8 {
            0
        }
        fn spawn(&self) -> [i32; 3] {
            [0; 3]
        }
        fn collision_boxes(&self, _: [f64; 6]) -> Vec<[f64; 6]> {
            Vec::new()
        }
        fn selection_box(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            [0.0; 6]
        }
        fn block_bounds(&self, _: i32, _: i32, _: i32) -> [f64; 6] {
            [0.0; 6]
        }
        fn ray_hit(&self, _: [f64; 3], _: [f64; 3]) -> Option<[f64; 3]> {
            None
        }
    }
}
