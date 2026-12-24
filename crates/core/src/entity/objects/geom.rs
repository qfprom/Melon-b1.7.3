//! Distances, angles and segments as the flying objects compute them.

use crate::math_helper::{atan2, sqrt_d};
use crate::physics::{Aabb, Vec3};
use crate::world::World;
use crate::Vec3d;

pub fn distance(a: Vec3d, b: Vec3d) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    sqrt_d(dx * dx + dy * dy + dz * dz) as f64
}

/// Where the segment enters the box.
pub fn clip(b: &Aabb, from: Vec3d, to: Vec3d) -> Option<Vec3d> {
    let point = |v: Vec3d| Vec3::new(v.x, v.y, v.z);
    b.ray_hit(point(from), point(to)).map(|(_, p)| Vec3d::new(p.x, p.y, p.z))
}

/// The box that surrounds everything solid in one block, if there is anything solid.
pub fn solid_box(world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let (fx, fy, fz) = (x as f64, y as f64, z as f64);
    let area = Aabb::new(fx - 0.5, fy - 0.5, fz - 0.5, fx + 1.5, fy + 2.0, fz + 1.5);
    let mut parts = Vec::new();
    crate::block::collision_boxes(world, x, y, z, &area, &mut parts);
    parts.into_iter().reduce(|a, b| {
        Aabb::new(
            a.min_x.min(b.min_x), a.min_y.min(b.min_y), a.min_z.min(b.min_z),
            a.max_x.max(b.max_x), a.max_y.max(b.max_y), a.max_z.max(b.max_z),
        )
    })
}

pub use crate::math_helper::atan2;

/// Angle in degrees of the vector (`along`, `up`), as the flying objects compute it.
pub fn degrees(y: f64, x: f64) -> f32 { (atan2(y, x) * 180.0 / std::f32::consts::PI as f64) as f32 }

/// Bring `prev` within half a turn of `now`.
pub fn unwrap_angle(now: f32, mut prev: f32) -> f32 {
    while now - prev < -180.0 { prev -= 360.0; }
    while now - prev >= 180.0 { prev += 360.0; }
    prev
}
