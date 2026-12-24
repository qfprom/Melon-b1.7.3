//! Geometry queries: rays through blocks, boxes against blocks.

use super::{tables, World};
use crate::block;
use crate::physics::Aabb;
use crate::Vec3d;

/// What a ray hit: the block, the face it entered through (0 down, 1 up, 2 -z, 3 +z, 4 -x, 5 +x)
/// and the point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit { pub x: i32, pub y: i32, pub z: i32, pub face: u8, pub pos: Vec3d }

/// Squared steps smaller than this along an axis count as not moving along it.
const FLAT: f64 = 1.0000000116860974E-7;
const MAX_STEPS: usize = 201;

fn floor(v: f64) -> i32 { v.floor() as i32 }
fn array(v: Vec3d) -> [f64; 3] { [v.x, v.y, v.z] }

/// Faces met when moving up or down along x, y and z.
const FACES: [[u8; 2]; 3] = [[4, 5], [0, 1], [2, 3]];

/// Where the segment from `a` to `b` enters a box, and through which face.
pub fn clip_box(a: Vec3d, b: Vec3d, bounds: &Aabb) -> Option<(Vec3d, u8)> {
    let (a, b) = (array(a), array(b));
    let lo = [bounds.min_x, bounds.min_y, bounds.min_z];
    let hi = [bounds.max_x, bounds.max_y, bounds.max_z];
    let mut best: Option<([f64; 3], f64, u8)> = None;
    for axis in 0..3 {
        let run = b[axis] - a[axis];
        if run * run < FLAT { continue; }
        for (side, plane) in [lo[axis], hi[axis]].into_iter().enumerate() {
            let t = (plane - a[axis]) / run;
            if !(0.0..=1.0).contains(&t) { continue; }
            let hit: [f64; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
            if (0..3).any(|i| i != axis && (hit[i] < lo[i] || hit[i] > hi[i])) { continue; }
            // Beta compares distances after rounding them to floats, and the first of equals wins.
            let distance = (0..3).map(|i| (hit[i] - a[i]) * (hit[i] - a[i])).sum::<f64>().sqrt() as f32 as f64;
            if best.is_none_or(|(_, d, _)| distance < d) { best = Some((hit, distance, FACES[axis][side])); }
        }
    }
    best.map(|(h, _, face)| (Vec3d::new(h[0], h[1], h[2]), face))
}

impl World {
    /// First block hit going from `from` to `to`. `liquids` also stops at source liquid blocks;
    /// `solid_only` passes through blocks without a collision box.
    pub fn ray_trace(&self, from: Vec3d, to: Vec3d, liquids: bool, solid_only: bool) -> Option<RayHit> {
        let (mut at, end) = (array(from), array(to));
        if at.iter().chain(&end).any(|v| v.is_nan()) { return None; }
        let mut cell = at.map(floor);
        let goal = end.map(floor);
        if let Some(hit) = self.ray_block(cell, at, to, liquids, solid_only) { return Some(hit); }
        for _ in 0..MAX_STEPS {
            if at.iter().any(|v| v.is_nan()) || cell == goal { return None; }
            // Go to the nearest cell wall in the direction of travel.
            let mut wall = [None; 3];
            let mut t = [999.0; 3];
            for a in 0..3 {
                if goal[a] == cell[a] { continue; }
                let w = cell[a] as f64 + if goal[a] > cell[a] { 1.0 } else { 0.0 };
                (wall[a], t[a]) = (Some(w), (w - at[a]) / (end[a] - at[a]));
            }
            let axis = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
            let start = at;
            for a in 0..3 { at[a] = start[a] + (end[a] - start[a]) * t[axis]; }
            at[axis] = wall[axis].unwrap_or(999.0);
            let backwards = goal[axis] <= cell[axis];
            cell = at.map(floor);
            if backwards { cell[axis] -= 1; }
            if let Some(hit) = self.ray_block(cell, at, to, liquids, solid_only) { return Some(hit); }
        }
        None
    }

    fn ray_block(&self, [x, y, z]: [i32; 3], from: [f64; 3], to: Vec3d, liquids: bool, solid_only: bool) -> Option<RayHit> {
        const FIRE: u8 = 51;
        let id = self.block_id(x, y, z);
        if id == 0 || id == FIRE { return None; }
        if tables::is_liquid(id) && !(liquids && self.block_meta(x, y, z) == 0) { return None; }
        if solid_only && self.block_boxes(x, y, z).is_empty() { return None; }
        block::pistons::aimed_at(self, crate::BlockPos::new(x, y, z), id);
        // Work relative to the block, as Beta does, so rounding comes out the same.
        let (dx, dy, dz) = (x as f64, y as f64, z as f64);
        // The cactus outline is a pixel narrower than what rays hit.
        const CACTUS: u8 = 81;
        let bounds = if id == CACTUS { Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0) } else { block::selection_box(self, x, y, z).offset(-dx, -dy, -dz) };
        let a = Vec3d::new(from[0] - dx, from[1] - dy, from[2] - dz);
        let b = Vec3d::new(to.x - dx, to.y - dy, to.z - dz);
        let (p, face) = clip_box(a, b, &bounds)?;
        Some(RayHit { x, y, z, face, pos: Vec3d::new(p.x + dx, p.y + dy, p.z + dz) })
    }

    /// All collision boxes of one block.
    pub fn block_boxes(&self, x: i32, y: i32, z: i32) -> Vec<Aabb> {
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        let around = Aabb::new(fx - 1.0, fy - 1.0, fz - 1.0, fx + 2.0, fy + 2.0, fz + 2.0);
        let mut out = Vec::new();
        block::collision_boxes(self, x, y, z, &around, &mut out);
        out
    }

    /// World-space collision boxes of blocks touching `area`. Starts one block lower, because fences
    /// are taller than their cell.
    pub fn collision_boxes(&self, area: &Aabb) -> Vec<Aabb> {
        let mut out = Vec::new();
        for x in floor(area.min_x)..floor(area.max_x + 1.0) {
            for z in floor(area.min_z)..floor(area.max_z + 1.0) {
                if !self.has_chunk(x >> 4, z >> 4) { continue; }
                for y in floor(area.min_y) - 1..floor(area.max_y + 1.0) {
                    if self.block_id(x, y, z) != 0 { block::collision_boxes(self, x, y, z, area, &mut out); }
                }
            }
        }
        out
    }

    /// Does any block whose cell overlaps `area` satisfy `test(id, x, y, z)`?
    pub fn any_block_in(&self, area: &Aabb, mut test: impl FnMut(u8, i32, i32, i32) -> bool) -> bool {
        for x in floor(area.min_x)..floor(area.max_x + 1.0) {
            for y in floor(area.min_y)..floor(area.max_y + 1.0) {
                for z in floor(area.min_z)..floor(area.max_z + 1.0) {
                    if test(self.block_id(x, y, z), x, y, z) { return true; }
                }
            }
        }
        false
    }

    /// Is there any liquid in the area? Like Beta, this looks one cell further on sides that lie at
    /// negative coordinates.
    pub fn has_liquid_in(&self, area: &Aabb) -> bool {
        let wide = |v: f64| if v < 0.0 { v.floor() - 1.0 } else { v };
        let area = Aabb::new(wide(area.min_x), wide(area.min_y), wide(area.min_z), area.max_x, area.max_y, area.max_z);
        self.any_block_in(&area, |id, _, _, _| tables::is_liquid(id))
    }

    /// Is there fire or lava in the area? Never, if part of it is not loaded.
    pub fn is_burning_in(&self, area: &Aabb) -> bool {
        self.area_loaded(floor(area.min_x), floor(area.min_y), floor(area.min_z),
            floor(area.max_x + 1.0), floor(area.max_y + 1.0), floor(area.max_z + 1.0))
            && self.any_block_in(area, |id, _, _, _| id == 51 || tables::is_lava(id))
    }

    /// Share of a box that `point` can see, 0 to 1. Explosions use it to weaken damage behind cover.
    pub fn exposure(&self, point: Vec3d, area: &Aabb) -> f32 {
        let lo = [area.min_x, area.min_y, area.min_z];
        let size = [area.max_x - area.min_x, area.max_y - area.min_y, area.max_z - area.min_z];
        // The sample fractions are floats advanced by a double step, as in Beta.
        let samples = size.map(|s| {
            let step = 1.0 / (s * 2.0 + 1.0);
            std::iter::successors(Some(0.0f32), move |v| Some((*v as f64 + step) as f32)).take_while(|v| *v <= 1.0).collect::<Vec<_>>()
        });
        let (mut seen, mut total) = (0, 0);
        for &fx in &samples[0] {
            for &fy in &samples[1] {
                for &fz in &samples[2] {
                    let p = Vec3d::new(lo[0] + size[0] * fx as f64, lo[1] + size[1] * fy as f64, lo[2] + size[2] * fz as f64);
                    if self.ray_trace(p, point, false, false).is_none() { seen += 1; }
                    total += 1;
                }
            }
        }
        seen as f32 / total as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    #[test]
    fn rays_end_after_201_cells() {
        let mut world = World::new();
        world.put_chunk(Chunk::new(12, 0));
        let from = Vec3d::new(0.5, 60.5, 0.5);
        let mut reach = |x: i32| {
            world.set_block_raw(x, 60, 0, 1, 0);
            let hit = world.ray_trace(from, Vec3d::new(250.5, 60.5, 0.5), false, false);
            world.set_block_raw(x, 60, 0, 0, 0);
            hit.map(|h| h.x)
        };
        assert_eq!((reach(200), reach(201), reach(202)), (Some(200), Some(201), None));
    }

    #[test]
    fn liquid_is_felt_a_cell_further_on_the_negative_side() {
        let mut world = World::new();
        for x in [-1, 0] { for z in [-1, 0] { world.put_chunk(Chunk::new(x, z)); } }
        world.set_block_raw(-2, 60, 3, 9, 0);
        let area = |min_x| Aabb::new(min_x, 60.2, 3.2, 0.5, 60.8, 3.8);
        for (min_x, wet) in [(-1.0e-17, true), (-0.5, true), (0.0, false)] {
            assert_eq!(world.has_liquid_in(&area(min_x)), wet, "from {min_x}");
            assert_eq!(crate::entity::env::any_liquid(&world, &area(min_x)), wet, "from {min_x}");
        }
    }
}
