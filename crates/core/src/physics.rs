//! Geometry shared by blocks, entities and rays: boxes, vectors, segment tests, grid traversal.
//!
//! All arithmetic is done in the order Beta 1.7.3 does it. Positions are compared bit for bit
//! against the real game (`tools/test_entity_physics_parity.py`), so do not reorder sums.
use crate::math_helper::{floor_d, sqrt_d};
use crate::world::World;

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

    /// Overlap test. Touching faces do not count.
    pub fn intersects(&self, o: &Aabb) -> bool {
        o.max_x > self.min_x && o.min_x < self.max_x
            && o.max_y > self.min_y && o.min_y < self.max_y
            && o.max_z > self.min_z && o.min_z < self.max_z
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

/// Walks the block cells crossed by `from`..`to` and returns the first hit reported by `test`,
/// which receives the cell and the remaining segment. Gives up after 200 cells.
///
/// Beta moves the segment start to each cell border while it walks, so hit points carry the
/// rounding of those steps. That is why this does not use the usual incremental traversal.
pub fn trace_cells<T>(from: Vec3, to: Vec3, mut test: impl FnMut(i32, i32, i32, Vec3, Vec3) -> Option<T>) -> Option<T> {
    let bad = |v: Vec3| v.x.is_nan() || v.y.is_nan() || v.z.is_nan();
    if bad(from) || bad(to) { return None; }
    let end = [floor_d(to.x), floor_d(to.y), floor_d(to.z)];
    let mut cell = [floor_d(from.x), floor_d(from.y), floor_d(from.z)];
    let mut at = from;
    if let Some(hit) = test(cell[0], cell[1], cell[2], at, to) { return Some(hit); }
    for _ in 0..=200 {
        if bad(at) || cell == end { return None; }
        let start = [at.x, at.y, at.z];
        let delta = [to.x - at.x, to.y - at.y, to.z - at.z];
        // Border plane of the current cell and the fraction of the segment needed to reach it.
        let mut plane = [999.0f64; 3];
        let mut t = [999.0f64; 3];
        for a in 0..3 {
            if end[a] > cell[a] { plane[a] = cell[a] as f64 + 1.0 }
            else if end[a] < cell[a] { plane[a] = cell[a] as f64 + 0.0 }
            else { continue }
            t[a] = (plane[a] - start[a]) / delta[a];
        }
        let axis = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
        let mut p = [0.0; 3];
        for a in 0..3 { p[a] = if a == axis { plane[a] } else { start[a] + delta[a] * t[axis] }; }
        let backwards = end[axis] <= cell[axis];
        at = Vec3::new(p[0], p[1], p[2]);
        cell = [floor_d(at.x), floor_d(at.y), floor_d(at.z)];
        if backwards { cell[axis] -= 1; }
        if let Some(hit) = test(cell[0], cell[1], cell[2], at, to) { return Some(hit); }
    }
    None
}

// SWARM-STUB: `is_solid`, `player_aabb` and `move_aabb` exist only for the old game.rs.
// Delete them together with it; entities use `Entity::move_entity`.

pub fn is_solid(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8 | 9 | 10 | 11 | 37 | 38 | 39 | 40 | 50 | 51 | 55 | 59 | 63 | 64 | 65 | 66 | 68 | 69 | 70 | 71 | 72 | 75 | 76 | 77 | 78 | 83 | 90)
}

pub fn player_aabb(x:f64,y:f64,z:f64)->Aabb{
    let hw=0.3; // Beta player width 0.6
    Aabb::new(x-hw, y-1.62, z-hw, x+hw, y+0.18, z+hw)
}

fn block_aabbs(world:&World, aabb:&Aabb)->Vec<Aabb>{
    let mut out=Vec::new();
    let min_x=aabb.min_x.floor() as i32 - 1;
    let max_x=aabb.max_x.floor() as i32 + 1;
    let min_y=aabb.min_y.floor() as i32 - 1;
    let max_y=aabb.max_y.floor() as i32 + 1;
    let min_z=aabb.min_z.floor() as i32 - 1;
    let max_z=aabb.max_z.floor() as i32 + 1;
    for y in min_y..=max_y { for z in min_z..=max_z { for x in min_x..=max_x {
        if y < 0 || y >= 128 { continue; }
        if let Some(id)=world.get_block(x,y,z) {
            if is_solid(id) {
                out.push(Aabb::new(x as f64,y as f64,z as f64, x as f64+1.0, y as f64+1.0, z as f64+1.0));
            }
        }
    }}}
    out
}

#[derive(Debug, Clone, Copy)]
pub struct MoveResult { pub x:f64, pub y:f64, pub z:f64, pub on_ground:bool, pub collided_x:bool, pub collided_y:bool, pub collided_z:bool }

pub fn move_aabb(world:&World, aabb:Aabb, mut dx:f64, mut dy:f64, mut dz:f64)->MoveResult{
    let mut out=aabb;
    let colliders = block_aabbs(world, &aabb.offset(if dx>0.0{dx+0.5}else{dx-0.5}, if dy>0.0{dy+0.5}else{dy-0.5}, if dz>0.0{dz+0.5}else{dz-0.5}));
    let mut collided_x=false; let mut collided_y=false; let mut collided_z=false;
    let orig_dy = dy;
    // Y
    for c in &colliders {
        if out.max_x <= c.min_x || out.min_x >= c.max_x || out.max_z <= c.min_z || out.min_z >= c.max_z { continue; }
        if dy > 0.0 && out.max_y <= c.min_y { let d = c.min_y - out.max_y; if d < dy { dy = d; collided_y=true; } }
        if dy < 0.0 && out.min_y >= c.max_y { let d = c.max_y - out.min_y; if d > dy { dy = d; collided_y=true; } }
    }
    out = out.offset(0.0,dy,0.0);
    // X
    for c in &colliders {
        if out.max_y <= c.min_y || out.min_y >= c.max_y || out.max_z <= c.min_z || out.min_z >= c.max_z { continue; }
        if dx > 0.0 && out.max_x <= c.min_x { let d = c.min_x - out.max_x; if d < dx { dx = d; collided_x=true; } }
        if dx < 0.0 && out.min_x >= c.max_x { let d = c.max_x - out.min_x; if d > dx { dx = d; collided_x=true; } }
    }
    out = out.offset(dx,0.0,0.0);
    // Z
    for c in &colliders {
        if out.max_y <= c.min_y || out.min_y >= c.max_y || out.max_x <= c.min_x || out.min_x >= c.max_x { continue; }
        if dz > 0.0 && out.max_z <= c.min_z { let d = c.min_z - out.max_z; if d < dz { dz = d; collided_z=true; } }
        if dz < 0.0 && out.min_z >= c.max_z { let d = c.max_z - out.min_z; if d > dz { dz = d; collided_z=true; } }
    }
    out = out.offset(0.0,0.0,dz);
    let on_ground = collided_y && orig_dy < 0.0;
    MoveResult { x: (out.min_x + out.max_x)/2.0, y: out.min_y + 1.62, z: (out.min_z + out.max_z)/2.0, on_ground, collided_x, collided_y, collided_z }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    fn flat_world() -> World {
        let mut w = World::new();
        // generate a simple chunk with floor at y=4
        let mut c = crate::world::Chunk::new(0,0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x,4,z,2).unwrap(); for y in 0..4 { c.set_block_id(x,y,z,3).unwrap(); } } }
        c.recalc_heightmap().unwrap();
        w.put_chunk(c);
        w
    }

    #[test]
    fn lands_on_floor() {
        let w = flat_world();
        let mut y = 10.0f64;
        let mut vy = 0.0f64;
        let mut on_ground = false;
        for _ in 0..=200 {
            vy -= 0.08; vy *= 0.98;
            let aabb = player_aabb(8.5, y, 8.5);
            let r = move_aabb(&w, aabb, 0.0, vy, 0.0);
            y = r.y; on_ground = r.on_ground; if r.collided_y { vy = 0.0; }
            if on_ground { break; }
        }
        assert!(on_ground);
        assert!((y - 6.62).abs() < 0.01, "y={y}"); // floor top 5.0 + 1.62
    }

    #[test]
    fn stopped_by_wall() {
        let mut w = flat_world();
        // wall at x=10
        for y in 5..8 { let _ = w.set_block(10,y,8,1,0); }
        let mut x = 8.5f64;
        let y = 6.62f64;
        for _ in 0..=200 {
            let aabb = player_aabb(x, y, 8.5);
            let r = move_aabb(&w, aabb, 0.2, 0.0, 0.0);
            x = r.x;
        }
        assert!(x < 9.8, "x should be stopped before wall, got {x}");
    }

    #[test]
    fn jump_height() {
        let w = flat_world();
        let mut y = 6.62f64; // on floor
        let mut vy = 0.42f64; // jump
        let mut max_y = y;
        for _ in 0..=200 {
            let aabb = player_aabb(8.5, y, 8.5);
            let r = move_aabb(&w, aabb, 0.0, vy, 0.0);
            y = r.y; if r.collided_y { vy = 0.0; }
            if y > max_y { max_y = y; }
            vy -= 0.08; vy *= 0.98;
            if r.on_ground && max_y > 6.7 { break; }
        }
        let h = max_y - 6.62;
        assert!(h > 1.0 && h < 1.3, "jump height {h}");
    }
}
