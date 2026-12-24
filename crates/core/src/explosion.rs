//! Explosions: which blocks give way, who gets hurt and thrown, fire and drops.

use crate::entity::{floor, unseeded, Attacker, Entity};
use crate::math_helper::sqrt_d;
use crate::physics::Aabb;
use crate::world::World;
use crate::{BlockPos, Vec3d};
use std::collections::HashSet;

const FIRE: u8 = 51;

/// How well each block ID stands up to a blast. Read from the jar; IDs past the end have none.
#[rustfmt::skip]
static RESISTANCE: [f32; 97] = [
    0.0, 6.0, 0.6, 0.5, 6.0, 3.0, 0.0, 3_600_000.0, 100.0, 100.0, 0.0, 100.0, 0.5, 0.6, 3.0, 3.0,
    3.0, 2.0, 0.2, 0.6, 0.3, 3.0, 3.0, 3.5, 0.8, 0.8, 0.2, 0.7, 0.7, 0.5, 4.0, 0.0,
    0.0, 0.5, 0.5, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 6.0, 6.0, 6.0, 6.0, 6.0, 0.0, 1.5,
    6.0, 1200.0, 0.0, 0.0, 5.0, 3.0, 2.5, 0.0, 3.0, 6.0, 2.5, 0.0, 0.6, 3.5, 3.5, 1.0,
    3.0, 0.4, 0.7, 6.0, 1.0, 0.5, 0.5, 5.0, 0.5, 3.0, 3.0, 0.0, 0.0, 0.5, 0.1, 0.5,
    0.2, 0.4, 0.6, 0.0, 6.0, 3.0, 1.0, 0.4, 0.5, 0.3, 0.0, 1.0, 0.5, 0.0, 0.0, 0.0,
    3.0,
];

pub fn resistance(id: u8) -> f32 { RESISTANCE.get(id as usize).copied().unwrap_or(0.0) }

/// An explosion that happened. This is also what a server tells its clients.
#[derive(Debug, Clone, PartialEq)]
pub struct Explosion {
    pub x: f64, pub y: f64, pub z: f64,
    pub size: f32,
    /// Every cell the blast reached, air included. Blocks break from the last to the first.
    pub cells: Vec<BlockPos>,
}

/// Blow up at (x,y,z): hurt and push entities, set fires if `fire`, then break the blocks.
/// `exploder` is the entity that blew up; it is not hurt and gets the blame.
///
/// Sizes in Beta: ghast fireball 1, creeper 3, TNT 4, bed outside the overworld 5, charged creeper 6.
pub fn explode(world: &mut World, exploder: Option<&Entity>, x: f64, y: f64, z: f64, size: f32, fire: bool) -> Explosion {
    let blast = detonate(world, exploder, x, y, z, size, fire);
    break_blocks(world, &blast, true);
    world.events.push(crate::events::Event::Exploded(blast.clone()));
    blast
}

/// First half of [`explode`]: everything but breaking the blocks.
pub fn detonate(world: &mut World, exploder: Option<&Entity>, x: f64, y: f64, z: f64, size: f32, fire: bool) -> Explosion {
    let mut fire_rand = unseeded::new_random();
    let cells = cast_rays(world, x, y, z, size);
    push_entities(world, exploder, Vec3d::new(x, y, z), size * 2.0);
    if fire {
        for p in cells.iter().rev() {
            let bare = world.block_id(p.x, p.y, p.z) == 0 && carries_fire(world.block_id(p.x, p.y - 1, p.z));
            if bare && fire_rand.next_i32_bound(3) == 0 { world.set_block_id_notify(p.x, p.y, p.z, FIRE); }
        }
    }
    Explosion { x, y, z, size, cells }
}

/// Beta asks a table here that was filled before leaves and double slabs knew what they are.
fn carries_fire(id: u8) -> bool {
    match id { 18 => true, 43 => false, _ => crate::block::is_opaque_cube(id) }
}

/// Follow a ray from the centre through each cell on the shell of a 16x16x16 cube.
fn cast_rays(world: &mut World, x: f64, y: f64, z: f64, size: f32) -> Vec<BlockPos> {
    const RAYS: i32 = 16;
    const STEP: f32 = 0.3;
    let last = RAYS - 1;
    let dir = |i: i32| (i as f32 / last as f32 * 2.0 - 1.0) as f64;
    let mut reached = CellSet::new();
    for i in 0..RAYS {
        for j in 0..RAYS {
            for k in 0..RAYS {
                if ![i, j, k].iter().any(|v| *v == 0 || *v == last) { continue; }
                let (dx, dy, dz) = (dir(i), dir(j), dir(k));
                let len = (dx * dx + dy * dy + dz * dz).sqrt();
                let (dx, dy, dz) = (dx / len, dy / len, dz / len);
                let mut power = size * (0.7 + world.rand.next_f32() * 0.6);
                let (mut px, mut py, mut pz) = (x, y, z);
                while power > 0.0 {
                    let cell = BlockPos::new(floor(px), floor(py), floor(pz));
                    let id = world.block_id(cell.x, cell.y, cell.z);
                    if id > 0 { power -= (resistance(id) + 0.3) * STEP; }
                    if power > 0.0 { reached.insert(cell); }
                    px += dx * STEP as f64;
                    py += dy * STEP as f64;
                    pz += dz * STEP as f64;
                    power -= STEP * 0.75;
                }
            }
        }
    }
    reached.into_order()
}

/// Hurt and throw everything within `radius`, less so far away or behind cover.
fn push_entities(world: &mut World, exploder: Option<&Entity>, center: Vec3d, radius: f32) {
    let r = radius as f64;
    let lo = |v: f64| floor(v - r - 1.0) as f64;
    let hi = |v: f64| floor(v + r + 1.0) as f64;
    let area = Aabb::new(lo(center.x), lo(center.y), lo(center.z), hi(center.x), hi(center.y), hi(center.z));
    let mut blame = exploder.map(Attacker::of);
    for id in world.entities_in_aabb(&area) {
        if exploder.is_some_and(|e| e.id == id) { continue; }
        // Only what is blowing up itself is not at hand, and nothing can happen to it any more.
        crate::entity::with_entity(world, id, |e, world| {
            let (dx, dy, dz) = (e.x - center.x, e.y - center.y, e.z - center.z);
            let far = sqrt_d(dx * dx + dy * dy + dz * dz) as f64;
            if far / r > 1.0 { return; }
            let hit = (1.0 - far / r) * world.exposure(center, &e.aabb) as f64;
            e.hurt(world, blame.as_ref(), ((hit * hit + hit) / 2.0 * 8.0 * r + 1.0) as i32);
            e.motion_x += dx / far * hit;
            e.motion_y += dy / far * hit;
            e.motion_z += dz / far * hit;
        });
        // Wrecking the vehicle it sits in throws the exploder out, and later victims fly away from there.
        let thrown = |e: &&Entity| world.entity(e.id).filter(|left| left.vehicle != e.vehicle);
        if let (Some(b), Some(left)) = (&mut blame, exploder.as_ref().and_then(thrown)) { (b.x, b.z) = (left.x, left.z); }
    }
}

/// Second half of [`explode`]: noise, smoke, and the blocks. A client runs this for a server's explosion.
pub fn break_blocks(world: &mut World, blast: &Explosion, particles: bool) {
    let pitch = (1.0 + (world.rand.next_f32() - world.rand.next_f32()) * 0.2) * 0.7;
    world.play_sound(blast.x, blast.y, blast.z, "random.explode", 4.0, pitch);
    for p in blast.cells.iter().rev() {
        let id = world.block_id(p.x, p.y, p.z);
        if particles { smoke(world, blast, *p); }
        if id == 0 { continue; }
        // Only three in ten drops survive.
        let meta = world.block_meta(p.x, p.y, p.z);
        crate::block::drop_items(world, p.x, p.y, p.z, id, meta, 0.3);
        world.set_block_id_notify(p.x, p.y, p.z, 0);
        crate::block::on_exploded(world, p.x, p.y, p.z, id);
    }
}

fn smoke(world: &mut World, blast: &Explosion, cell: BlockPos) {
    let mut inside = |v: i32| (v as f32 + world.rand.next_f32()) as f64;
    let (x, y, z) = (inside(cell.x), inside(cell.y), inside(cell.z));
    let (dx, dy, dz) = (x - blast.x, y - blast.y, z - blast.z);
    let far = sqrt_d(dx * dx + dy * dy + dz * dz) as f64;
    let speed = 0.5 / (far / blast.size as f64 + 0.1) * (world.rand.next_f32() * world.rand.next_f32() + 0.3) as f64;
    let (vx, vy, vz) = (dx / far * speed, dy / far * speed, dz / far * speed);
    let half = |a: f64, b: f64| (a + b) / 2.0;
    world.spawn_particle("explode", half(x, blast.x), half(y, blast.y), half(z, blast.z), vx, vy, vz);
    world.spawn_particle("smoke", x, y, z, vx, vy, vz);
}

/// Cells in the order Beta's `HashSet` hands them out. That order decides which block breaks first, and
/// so which random numbers each drop gets.
struct CellSet { seen: HashSet<BlockPos>, buckets: Vec<Vec<BlockPos>> }

impl CellSet {
    fn new() -> Self { Self { seen: HashSet::new(), buckets: vec![Vec::new(); 16] } }

    fn slot(&self, p: &BlockPos) -> usize {
        let h = p.x.wrapping_mul(8976890).wrapping_add(p.y.wrapping_mul(981131)).wrapping_add(p.z) as u32;
        (h ^ h >> 16) as usize & (self.buckets.len() - 1)
    }

    fn insert(&mut self, p: BlockPos) {
        if !self.seen.insert(p) { return; }
        let slot = self.slot(&p);
        self.buckets[slot].push(p);
        // Small tables also grow when one bucket gets crowded.
        if self.buckets[slot].len() > 8 && self.buckets.len() < 64 { self.grow(); }
        if self.seen.len() > self.buckets.len() / 4 * 3 { self.grow(); }
    }

    fn grow(&mut self) {
        let old = std::mem::take(&mut self.buckets);
        self.buckets = vec![Vec::new(); old.len() * 2];
        for p in old.into_iter().flatten() {
            let slot = self.slot(&p);
            self.buckets[slot].push(p);
        }
    }

    fn into_order(self) -> Vec<BlockPos> { self.buckets.into_iter().flatten().collect() }
}
