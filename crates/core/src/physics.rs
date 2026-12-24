//! Geometry shared by blocks, entities and rays: boxes, vectors, segment tests, grid traversal.
//!
//! All arithmetic is done in the order Beta 1.7.3 does it. Positions are compared bit for bit
//! against the real game (`tools/test_entity_physics_parity.py`), so do not reorder sums.
use crate::math_helper::sqrt_d;

/// Axis-aligned box in world space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Aabb {
    pub min_x: f64, pub min_y: f64, pub min_z: f64,
    pub max_x: f64, pub max_y: f64, pub max_z: f64,
}

impl Aabb {
    pub fn new(min_x: f64, min_y: f64, min_z: f64, max_x: f64, max_y: f64, max_z: f64) -> Self {
        Self { min_x, min_y, min_z, max_x, max_y, max_z }
    }

    /// The box moved by (dx, dy, dz).
    pub fn offset(&self, dx: f64, dy: f64, dz: f64) -> Self {
        Self::new(self.min_x + dx, self.min_y + dy, self.min_z + dz,
                  self.max_x + dx, self.max_y + dy, self.max_z + dz)
    }

    /// The box stretched along a movement, covering start and end.
    pub fn stretch(&self, dx: f64, dy: f64, dz: f64) -> Self {
        let mut b = *self;
        if dx < 0.0 { b.min_x += dx } else if dx > 0.0 { b.max_x += dx }
        if dy < 0.0 { b.min_y += dy } else if dy > 0.0 { b.max_y += dy }
        if dz < 0.0 { b.min_z += dz } else if dz > 0.0 { b.max_z += dz }
        b
    }

    /// The box grown by the given amount on both sides of each axis.
    pub fn expand(&self, x: f64, y: f64, z: f64) -> Self {
        Self::new(self.min_x - x, self.min_y - y, self.min_z - z,
                  self.max_x + x, self.max_y + y, self.max_z + z)
    }

    /// The box shrunk by the given amount on both sides of each axis.
    pub fn contract(&self, x: f64, y: f64, z: f64) -> Self {
        Self::new(self.min_x + x, self.min_y + y, self.min_z + z,
                  self.max_x - x, self.max_y - y, self.max_z - z)
    }

    /// Overlap test. Touching faces do not count. Written as "not apart" because a blast at an entity's very
    /// position leaves it with a NaN box, and in Beta such a box overlaps everything.
    pub fn intersects(&self, o: &Aabb) -> bool {
        !(o.max_x <= self.min_x || o.min_x >= self.max_x
            || o.max_y <= self.min_y || o.min_y >= self.max_y
            || o.max_z <= self.min_z || o.min_z >= self.max_z)
    }

    pub fn contains(&self, p: Vec3) -> bool {
        p.x > self.min_x && p.x < self.max_x
            && p.y > self.min_y && p.y < self.max_y
            && p.z > self.min_z && p.z < self.max_z
    }

    pub fn average_edge(&self) -> f64 {
        ((self.max_x - self.min_x) + (self.max_y - self.min_y) + (self.max_z - self.min_z)) / 3.0
    }

    /// How far `mover` may travel by `d` along X before it touches this obstacle.
    pub fn clip_x(&self, mover: &Aabb, d: f64) -> f64 {
        if !(mover.max_y > self.min_y && mover.min_y < self.max_y
            && mover.max_z > self.min_z && mover.min_z < self.max_z) { return d; }
        clip_axis(self.min_x, self.max_x, mover.min_x, mover.max_x, d)
    }

    pub fn clip_y(&self, mover: &Aabb, d: f64) -> f64 {
        if !(mover.max_x > self.min_x && mover.min_x < self.max_x
            && mover.max_z > self.min_z && mover.min_z < self.max_z) { return d; }
        clip_axis(self.min_y, self.max_y, mover.min_y, mover.max_y, d)
    }

    pub fn clip_z(&self, mover: &Aabb, d: f64) -> f64 {
        if !(mover.max_x > self.min_x && mover.min_x < self.max_x
            && mover.max_y > self.min_y && mover.min_y < self.max_y) { return d; }
        clip_axis(self.min_z, self.max_z, mover.min_z, mover.max_z, d)
    }

    /// First face of the box crossed by the segment `from`..`to`, with the point and Beta face
    /// index (0 bottom, 1 top, 2 -Z, 3 +Z, 4 -X, 5 +X). A start inside the box still reports
    /// the face the segment leaves through.
    pub fn ray_hit(&self, from: Vec3, to: Vec3) -> Option<(u8, Vec3)> {
        let in_x = |p: &Vec3| p.x >= self.min_x && p.x <= self.max_x;
        let in_y = |p: &Vec3| p.y >= self.min_y && p.y <= self.max_y;
        let in_z = |p: &Vec3| p.z >= self.min_z && p.z <= self.max_z;
        let candidates = [
            (4, from.at_x(to, self.min_x).filter(|p| in_y(p) && in_z(p))),
            (5, from.at_x(to, self.max_x).filter(|p| in_y(p) && in_z(p))),
            (0, from.at_y(to, self.min_y).filter(|p| in_x(p) && in_z(p))),
            (1, from.at_y(to, self.max_y).filter(|p| in_x(p) && in_z(p))),
            (2, from.at_z(to, self.min_z).filter(|p| in_x(p) && in_y(p))),
            (3, from.at_z(to, self.max_z).filter(|p| in_x(p) && in_y(p))),
        ];
        let mut best: Option<(u8, Vec3)> = None;
        for (face, point) in candidates {
            let Some(point) = point else { continue };
            if best.map_or(true, |(_, b)| from.distance_sq(point) < from.distance_sq(b)) {
                best = Some((face, point));
            }
        }
        best
    }
}

fn clip_axis(lo: f64, hi: f64, mover_lo: f64, mover_hi: f64, mut d: f64) -> f64 {
    if d > 0.0 && mover_hi <= lo {
        let gap = lo - mover_hi;
        if gap < d { d = gap; }
    }
    if d < 0.0 && mover_lo >= hi {
        let gap = hi - mover_lo;
        if gap > d { d = gap; }
    }
    d
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 { pub x: f64, pub y: f64, pub z: f64 }

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub fn new(x: f64, y: f64, z: f64) -> Self { Self { x, y, z } }
    pub fn add(self, x: f64, y: f64, z: f64) -> Self { Self::new(self.x + x, self.y + y, self.z + z) }
    pub fn distance_sq(self, o: Vec3) -> f64 {
        let (dx, dy, dz) = (o.x - self.x, o.y - self.y, o.z - self.z);
        dx * dx + dy * dy + dz * dz
    }
    /// Distance rounded through f32, as Beta does.
    pub fn distance(self, o: Vec3) -> f64 { sqrt_d(self.distance_sq(o)) as f64 }
    pub fn length(self) -> f64 { sqrt_d(self.x * self.x + self.y * self.y + self.z * self.z) as f64 }
    /// Unit vector, or zero for vectors shorter than 1e-4.
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len < 1.0e-4 { return Self::ZERO; }
        Self::new(self.x / len, self.y / len, self.z / len)
    }

    fn along(self, to: Vec3, delta: f64, wanted: f64) -> Option<Vec3> {
        if delta * delta < 1.0000000116860974e-7 { return None; }
        let t = wanted / delta;
        if !(0.0..=1.0).contains(&t) { return None; }
        Some(Self::new(self.x + (to.x - self.x) * t, self.y + (to.y - self.y) * t, self.z + (to.z - self.z) * t))
    }
    /// Point where the segment self..to crosses the plane at `x`.
    pub fn at_x(self, to: Vec3, x: f64) -> Option<Vec3> { self.along(to, to.x - self.x, x - self.x) }
    pub fn at_y(self, to: Vec3, y: f64) -> Option<Vec3> { self.along(to, to.y - self.y, y - self.y) }
    pub fn at_z(self, to: Vec3, z: f64) -> Option<Vec3> { self.along(to, to.z - self.z, z - self.z) }
}

/// A block hit by a ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockHit { pub x: i32, pub y: i32, pub z: i32, pub face: u8, pub pos: Vec3 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_enters_the_nearer_side_of_a_very_thin_box() {
        let sheet = Aabb::new(1.0, 0.0, 0.0, 1.0 + 1.0e-9, 1.0, 1.0);
        let at = |x| Vec3::new(x, 0.5, 0.5);
        assert_eq!(sheet.ray_hit(at(3.0), at(0.0)).map(|h| h.0), Some(5));
        assert_eq!(sheet.ray_hit(at(0.0), at(3.0)).map(|h| h.0), Some(4));
    }
}
