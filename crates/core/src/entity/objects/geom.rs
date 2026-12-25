//! Distances, angles and segments as the flying objects compute them.

use crate::math_helper::{atan2, sqrt_d};
use crate::physics::{Aabb, Vec3};
use crate::world::World;
use crate::{BlockPos, Vec3d};

pub fn distance(a: Vec3d, b: Vec3d) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    sqrt_d(dx * dx + dy * dy + dz * dz) as f64
}

/// Where the segment enters the box.
pub fn clip(b: &Aabb, from: Vec3d, to: Vec3d) -> Option<Vec3d> {
    let point = |v: Vec3d| Vec3::new(v.x, v.y, v.z);
    b.ray_hit(point(from), point(to)).map(|(_, p)| Vec3d::new(p.x, p.y, p.z))
}

/// The box of a block as an arrow in it feels it. Pistons are shaped as for the crosshair: the body of one that is
/// out ends below its head, and a head is the plate alone.
pub fn solid_box(world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let (p, id) = (BlockPos::new(x, y, z), world.block_id(x, y, z));
    crate::block::pistons::aimed_at(world, p, id);
    crate::block::shape::single_collision_box(world, p, id)
}

/// Angle in degrees of the vector (`along`, `up`), as the flying objects compute it.
pub fn degrees(y: f64, x: f64) -> f32 { (atan2(y, x) * 180.0 / std::f32::consts::PI as f64) as f32 }

/// Bring `prev` within half a turn of `now`.
pub fn unwrap_angle(now: f32, mut prev: f32) -> f32 {
    while now - prev < -180.0 { prev -= 360.0; }
    while now - prev >= 180.0 { prev += 360.0; }
    prev
}
