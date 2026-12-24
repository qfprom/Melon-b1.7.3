use crate::physics::Aabb;
use crate::world::World;

pub const MOVING_BLOCK: u8 = 36;
const STEP: f32 = 0.5;

/// A block on its way while a piston pushes or pulls it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piston {
    pub block: u8,
    pub meta: u8,
    /// Side the piston faces: 0 down, 1 up, 2 north (-z), 3 south, 4 west (-x), 5 east.
    pub facing: u8,
    pub extending: bool,
    /// Draw this block as the piston's own head. Not saved.
    pub is_base: bool,
    /// Way done, 0.0..=1.0, now and one tick ago.
    pub progress: f32,
    pub last_progress: f32,
}

impl Piston {
    pub fn direction(&self) -> (i32, i32, i32) {
        [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)][(self.facing % 6) as usize]
    }

    pub fn progress_at(&self, partial: f32) -> f32 { self.last_progress + (self.progress - self.last_progress) * partial.min(1.0) }

    /// Offset of the drawn block from its cell.
    pub fn offset(&self, partial: f32) -> (f32, f32, f32) {
        let along = if self.extending { self.progress_at(partial) - 1.0 } else { 1.0 - self.progress_at(partial) };
        let (dx, dy, dz) = self.direction();
        (along * dx as f32, along * dy as f32, along * dz as f32)
    }

    /// Move everything touching the block, which is `progress` along its way, by `distance`.
    fn push_entities(&self, world: &mut World, x: i32, y: i32, z: i32, progress: f32, distance: f32) {
        if self.block == 0 || self.block == MOVING_BLOCK { return; }
        let back = if self.extending { 1.0 - progress } else { progress - 1.0 };
        let (dx, dy, dz) = self.direction();
        // SWARM-STUB: agent 3 (collision box of `self.block` itself) and agent 5 (collided entity movement).
        let (bx, by, bz) = (x as f64 - (dx as f32 * back) as f64, y as f64 - (dy as f32 * back) as f64, z as f64 - (dz as f32 * back) as f64);
        let area = Aabb::new(bx, by, bz, bx + 1.0, by + 1.0, bz + 1.0);
        for id in world.entities_in_aabb(&area) {
            if let Some(e) = world.entity_mut(id) {
                let to = (e.x + (distance * dx as f32) as f64, e.y + (distance * dy as f32) as f64, e.z + (distance * dz as f32) as f64);
                e.set_position(to.0, to.1, to.2);
            }
        }
    }

    /// Put the carried block down now. The caller has taken this tile entity out of the world.
    pub fn finish(&mut self, world: &mut World, x: i32, y: i32, z: i32) {
        (self.progress, self.last_progress) = (1.0, 1.0);
        if world.block_id(x, y, z) == MOVING_BLOCK { world.set_block_notify(x, y, z, self.block, self.meta); }
    }

    pub fn tick(&mut self, world: &mut World, x: i32, y: i32, z: i32) {
        self.last_progress = self.progress;
        if self.last_progress >= 1.0 {
            self.push_entities(world, x, y, z, 1.0, 0.25);
            self.finish(world, x, y, z);
            return;
        }
        self.progress = (self.progress + STEP).min(1.0);
        if self.extending { self.push_entities(world, x, y, z, self.progress, self.progress - self.last_progress + 0.0625); }
    }
}
