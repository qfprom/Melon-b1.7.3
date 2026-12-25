//! The core's world as the renderer and the entity drawing see it.

use crate::entity_render::Surroundings;
use crate::render::environment::Dimension;
use crate::render::snapshot::{brightness_table, Cell};
use crate::render::source::{light_level, Climate, WorldSource};
use melon_core::block::{render_bounds, selection_box};
use melon_core::physics::Aabb;
use melon_core::world::World;
use melon_core::worldgen::BiomeSource;
use melon_core::{BlockPos, Vec3d};
use std::cell::RefCell;
use std::collections::HashMap;

/// Climate columns looked up so far. They only depend on the seed.
pub struct Climates {
    seed: i64,
    biomes: BiomeSource,
    seen: RefCell<HashMap<(i32, i32), Box<[Climate; 256]>>>,
}

/// Chunks of climate to keep before starting over.
const KEPT_CHUNKS: usize = 4096;

impl Climates {
    pub fn new(seed: i64) -> Self {
        Self { seed, biomes: BiomeSource::new(seed), seen: RefCell::default() }
    }

    /// Start over if the world has another seed.
    pub fn follow(&mut self, seed: i64) {
        if self.seed != seed {
            *self = Self::new(seed);
        }
    }

    fn at(&self, x: i32, z: i32) -> Climate {
        let mut seen = self.seen.borrow_mut();
        if seen.len() > KEPT_CHUNKS {
            seen.clear();
        }
        let chunk = seen.entry((x >> 4, z >> 4)).or_insert_with(|| {
            let (x0, z0) = (x & !15, z & !15);
            // The generator lists columns along z first.
            let all = self.biomes.climate(x0, z0, 16, 16);
            Box::new(std::array::from_fn(|i| Climate {
                temperature: all.temps[i],
                humidity: all.hums[i],
                sky: self.biomes.sky_noise(x0 + i as i32 / 16, z0 + i as i32 % 16),
            }))
        });
        chunk[((x & 15) << 4 | z & 15) as usize]
    }
}

pub struct Source<'a> {
    pub world: &'a World,
    pub climates: &'a Climates,
}

fn corners(b: &Aabb) -> [f64; 6] {
    [b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z]
}

fn vector([x, y, z]: [f64; 3]) -> Vec3d {
    Vec3d { x, y, z }
}

impl WorldSource for Source<'_> {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
        let Some(chunk) = self.world.chunks.get(&(x >> 4, z >> 4)) else { return Cell::default() };
        let i = ((x & 15) << 11 | (z & 15) << 7 | y) as usize;
        Cell { id: chunk.blocks[i], meta: chunk.data.at(i), sky: chunk.sky_light.at(i), block: chunk.block_light.at(i) }
    }

    fn column(&self, x: i32, z: i32, y0: i32, out: &mut [Cell]) {
        let Some(chunk) = self.world.chunks.get(&(x >> 4, z >> 4)) else { return out.fill(Cell::default()) };
        let from = ((x & 15) << 11 | (z & 15) << 7 | y0) as usize;
        for (i, (c, id)) in (from..).zip(out.iter_mut().zip(&chunk.blocks[from..])) {
            *c = Cell { id: *id, meta: chunk.data.at(i), sky: chunk.sky_light.at(i), block: chunk.block_light.at(i) };
        }
    }

    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool {
        self.world.has_chunk(cx, cz)
    }

    fn counts_as_loaded(&self, cx: i32, cz: i32) -> bool {
        self.world.counts_as_loaded(cx, cz)
    }

    fn climate(&self, x: i32, z: i32) -> Climate {
        // The Nether is one hot and dry biome.
        if self.dimension() == Dimension::Nether {
            return Climate { temperature: 1.0, humidity: 0.0, sky: 1.0 };
        }
        self.climates.at(x, z)
    }

    fn dimension(&self) -> Dimension {
        Dimension::from_id(self.world.dimension)
    }

    fn time(&self) -> i64 {
        self.world.time
    }

    fn rain(&self, partial: f32) -> f32 {
        self.world.weather.rain_at(partial)
    }

    fn thunder(&self, partial: f32) -> f32 {
        self.world.weather.thunder_at(partial)
    }

    fn sky_flash(&self) -> i32 {
        self.world.weather.flash
    }

    fn sky_dimming(&self) -> u8 {
        self.world.sky_darkening as u8
    }

    fn spawn(&self) -> [i32; 3] {
        let (x, y, z) = self.world.spawn;
        [x, y, z]
    }

    fn collision_boxes(&self, [x0, y0, z0, x1, y1, z1]: [f64; 6]) -> Vec<[f64; 6]> {
        let area = Aabb::new(x0, y0, z0, x1, y1, z1);
        let mut boxes = self.world.collision_boxes(&area);
        // Only a boat is solid by itself.
        let near = self.world.entities_in_aabb(&area.expand(0.25, 0.25, 0.25));
        let solid = near.into_iter().filter_map(|id| self.world.entity(id)).filter_map(|e| e.behavior().solid_box(e));
        boxes.extend(solid.filter(|b| b.intersects(&area)));
        boxes.iter().map(corners).collect()
    }

    fn selection_box(&self, x: i32, y: i32, z: i32) -> [f64; 6] {
        corners(&selection_box(self.world, x, y, z))
    }

    fn block_bounds(&self, x: i32, y: i32, z: i32) -> [f64; 6] {
        corners(&render_bounds(self.world, BlockPos::new(x, y, z)))
    }

    fn ray_hit(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        self.world.ray_trace(vector(from), vector(to), false, false).map(|h| [h.pos.x, h.pos.y, h.pos.z])
    }
}

impl Surroundings for Source<'_> {
    fn carries_shadow(&self, x: i32, y: i32, z: i32) -> bool {
        melon_core::block::info(self.world.block_id(x, y, z)).cube
    }

    fn light_level(&self, x: i32, y: i32, z: i32) -> i32 {
        i32::from(light_level(self, x, y, z))
    }

    fn brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        brightness_table(self.dimension() == Dimension::Nether)[light_level(self, x, y, z) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use melon_core::game::finished_chunk;

    #[test]
    fn particles_land_on_a_boat() {
        let mut world = World::with_seed(7);
        world.put_chunk(finished_chunk(7, -1, 0));
        let boat = melon_core::entity::objects::boat(-7.5, 110.0, 5.5);
        let top = boat.aabb.max_y;
        world.spawn_entity(boat);
        let climates = Climates::new(7);
        let w = Source { world: &world, climates: &climates };
        let mut drop = [-7.6, 111.0, 5.4, -7.4, 111.2, 5.6];
        let moved = crate::render::collide::slide(&w, &mut drop, [0.0, -5.0, 0.0]);
        assert_eq!((drop[1], moved[1]), (top, top - 111.0));
    }

    #[test]
    fn rays_pass_fire_and_hit_all_of_a_cactus() {
        let mut world = World::with_seed(7);
        world.put_chunk(finished_chunk(7, -1, 0));
        let climates = Climates::new(7);
        world.set_block_raw(-5, 100, 5, 51, 0);
        world.set_block_raw(-3, 100, 5, 81, 0);
        let w = Source { world: &world, climates: &climates };
        assert_eq!(w.ray_hit([-7.5, 100.5, 5.5], [-1.5, 100.5, 5.5]), Some([-3.0, 100.5, 5.5]));
        assert_eq!(w.ray_hit([-2.98, 102.5, 5.5], [-2.98, 99.0, 5.5]), Some([-2.98, 101.0, 5.5]));
    }

    #[test]
    fn shows_the_worlds_cells_and_climate() {
        let mut world = World::with_seed(7);
        world.put_chunk(finished_chunk(7, -1, 0));
        world.set_block_raw(-3, 100, 5, 35, 14);
        let climates = Climates::new(7);
        let w = Source { world: &world, climates: &climates };
        let cell = w.cell(-3, 100, 5);
        assert_eq!((cell.id, cell.meta), (35, 14));
        assert_eq!(w.cell(-3, 120, 5).sky, 15);
        let mut column = [Cell::default(); 40];
        w.column(-3, 5, 88, &mut column);
        assert!((88..).zip(column).all(|(y, c)| c == w.cell(-3, y, 5)));
        w.column(3, 5, 0, &mut column);
        assert_eq!(column, [Cell::default(); 40]);
        assert!(w.chunk_loaded(-1, 0) && !w.chunk_loaded(0, 0));
        assert_eq!(w.cell(3, 10, 5), Cell::default());

        let at = w.climate(-3, 5);
        let direct = BiomeSource::new(7).climate(-3, 5, 1, 1);
        assert_eq!((at.temperature, at.humidity), (direct.temps[0], direct.hums[0]));
        assert_eq!(w.selection_box(-3, 100, 5), [-3.0, 100.0, 5.0, -2.0, 101.0, 6.0]);
        assert_eq!(w.block_bounds(-3, 100, 5), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(w.ray_hit([-2.5, 110.0, 5.5], [-2.5, 90.0, 5.5]), Some([-2.5, 101.0, 5.5]));
    }
}
