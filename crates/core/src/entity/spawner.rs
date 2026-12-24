//! Where new mobs come from: the natural spawner, monster spawner blocks and the ambush of a bad night's sleep.

use super::mobs::{self, new_by_name, new_mob, sheep_color};
use super::player::beside_bed;
use super::{closest_player, is_normal_cube, living, pathfinding, Entity, EntityKind};
use crate::events::Event;
use crate::math_helper::floor_d as floor;
use crate::physics::Aabb;
use crate::world::{ChunkCoordSet, World};

/// Biomes, as far as mobs can tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habitat {
    /// Most of the overworld.
    Common,
    /// Forest and taiga, where wolves live.
    Woods,
    Nether,
    Sky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category { Hostile, Animal, Water }

type Entry = (&'static str, i32);

impl Category {
    const ALL: [Self; 3] = [Self::Hostile, Self::Animal, Self::Water];

    /// How many the area around one player holds.
    fn cap(self) -> i32 { match self { Self::Hostile => 70, Self::Animal => 15, Self::Water => 5 } }

    fn includes(self, kind: &EntityKind) -> bool {
        match self {
            Self::Hostile => mobs::is_enemy(kind),
            Self::Animal => mobs::is_animal(kind),
            Self::Water => matches!(kind, EntityKind::Squid(_)),
        }
    }

    /// Candidates with their weights.
    fn entries(self, habitat: Habitat) -> &'static [Entry] {
        use Habitat::*;
        match (self, habitat) {
            (Self::Hostile, Common | Woods) => &[("Spider", 10), ("Zombie", 10), ("Skeleton", 10), ("Creeper", 10), ("Slime", 10)],
            (Self::Hostile, Nether) => &[("Ghast", 10), ("PigZombie", 10)],
            (Self::Animal, Common) => &[("Sheep", 12), ("Pig", 10), ("Chicken", 10), ("Cow", 8)],
            (Self::Animal, Woods) => &[("Sheep", 12), ("Pig", 10), ("Chicken", 10), ("Cow", 8), ("Wolf", 2)],
            (Self::Animal, Sky) => &[("Chicken", 10)],
            (Self::Water, Common | Woods) => &[("Squid", 10)],
            _ => &[],
        }
    }

    /// Is there a place for one of these at this block?
    fn fits(self, world: &World, x: i32, y: i32, z: i32) -> bool {
        let wet = super::is_liquid(world.block_id(x, y, z));
        if is_normal_cube(world, x, y + 1, z) { return false; }
        if self == Self::Water { return wet; }
        !wet && is_normal_cube(world, x, y - 1, z) && !is_normal_cube(world, x, y, z)
    }
}

/// The natural spawner. Kept between ticks because the order in which it visits chunks depends on its past.
#[derive(Default)]
pub struct NaturalSpawner { chunks: ChunkCoordSet }

/// Chunks around each player in which mobs appear.
const REACH: i32 = 8;

impl NaturalSpawner {
    pub fn new() -> Self { Self::default() }

    /// One round of spawning, run every tick. `habitat` gives the biome of a chunk.
    /// Returns Beta's own count of successes, which counts early members of a pack more than once.
    pub fn run(&mut self, world: &mut World, hostile: bool, peaceful: bool, habitat: &dyn Fn(i32, i32) -> Habitat) -> i32 {
        if !hostile && !peaceful { return 0; }
        self.chunks.clear();
        for p in world.players() {
            let (px, pz) = (floor(p.x / 16.0), floor(p.z / 16.0));
            for x in -REACH..=REACH { for z in -REACH..=REACH { self.chunks.insert(px + x, pz + z); } }
        }
        let mut total = 0;
        for group in Category::ALL {
            if !(if group == Category::Hostile { hostile } else { peaceful }) { continue; }
            let alive = world.entities.iter().filter(|e| group.includes(&e.kind)).count() as i32;
            if alive > group.cap() * self.chunks.len() as i32 / 256 { continue; }
            for (cx, cz) in self.chunks.iter() {
                let entries = group.entries(habitat(cx, cz));
                if !entries.is_empty() { total += spawn_in_chunk(world, group, entries, cx, cz); }
            }
        }
        total
    }
}

thread_local! {
    /// Beta has one for as long as the program runs, so its past reaches across worlds and dimensions.
    static SPAWNER: std::cell::RefCell<NaturalSpawner> = std::cell::RefCell::default();
}

/// Forget the spawner's past, as when the program starts.
pub fn restart() { SPAWNER.take(); }

/// The world's own spawning round, once per tick. Returns what [`NaturalSpawner::run`] does.
pub fn spawn_tick(world: &mut World, hostile: bool, peaceful: bool) -> i32 {
    let terrain = world.generator.clone();
    let dimension = world.dimension;
    let habitat = |cx, cz| match dimension {
        -1 => Habitat::Nether,
        1 => Habitat::Sky,
        _ => terrain.as_ref().map_or(Habitat::Common, |t| t.habitat(cx, cz)),
    };
    SPAWNER.with_borrow_mut(|spawner| spawner.run(world, hostile, peaceful, &habitat))
}

/// Everyone sleeps: may a monster appear beside a bed? True if one woke a player.
pub fn disturb_sleepers(world: &mut World) -> bool {
    let woken = ambush_sleepers(world);
    for id in &woken { super::with_entity(world, *id, |p, w| super::player::wake_ambushed(p, w)); }
    !woken.is_empty()
}

fn spawn_in_chunk(world: &mut World, group: Category, entries: &[Entry], cx: i32, cz: i32) -> i32 {
    let mut pick = world.rand.next_i32_bound(entries.iter().map(|e| e.1).sum());
    let name = entries.iter().find(|e| { pick -= e.1; pick < 0 }).unwrap_or(&entries[0]).0;
    let x0 = cx * 16 + world.rand.next_i32_bound(16);
    let y0 = world.rand.next_i32_bound(128);
    let z0 = cz * 16 + world.rand.next_i32_bound(16);
    // Looking at a block is enough for Beta to make its chunk.
    world.reach(x0, z0);
    let right_medium = match group {
        Category::Water => matches!(world.block_id(x0, y0, z0), 8 | 9),
        _ => is_airy(world.block_id(x0, y0, z0)),
    };
    if is_normal_cube(world, x0, y0, z0) || !right_medium { return 0; }

    let (mut total, mut pack) = (0, 0);
    for _ in 0..3 {
        let (mut x, mut y, mut z) = (x0, y0, z0);
        for _ in 0..4 {
            let r = &mut world.rand;
            x += r.next_i32_bound(6) - r.next_i32_bound(6);
            y += r.next_i32_bound(1) - r.next_i32_bound(1);
            z += r.next_i32_bound(6) - r.next_i32_bound(6);
            world.reach(x, z);
            if !group.fits(world, x, y, z) { continue; }
            let (fx, fy, fz) = (x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if closest_player(world, fx as f64, fy as f64, fz as f64, 24.0).is_some() { continue; }
            let (sx, sy, sz) = world.spawn;
            let (dx, dy, dz) = (fx - sx as f32, fy - sy as f32, fz - sz as f32);
            if dx * dx + dy * dy + dz * dz < 576.0 { continue; }
            let Some(mut mob) = new_by_name(name) else { return total };
            let limit = mob.behavior().pack_limit();
            mob.place(fx as f64, fy as f64, fz as f64, world.rand.next_f32() * 360.0, 0.0);
            if mob.behavior().can_spawn(&mut mob, world) {
                pack += 1;
                settle(world, mob, fx, fy, fz);
                if pack >= limit { return total; }
            }
            total += pack;
        }
    }
    total
}

/// Blocks of the same material as air. Only air itself and nothing else in Beta.
fn is_airy(id: u8) -> bool { id == 0 }

/// Put a mob in the world with its finishing touches: a rare rider for spiders, a fleece for sheep.
fn settle(world: &mut World, mut mob: Entity, x: f32, y: f32, z: f32) -> i32 {
    let (spider, yaw) = (matches!(mob.kind, EntityKind::Spider), mob.yaw);
    let sheep = matches!(mob.kind, EntityKind::Sheep(_));
    if sheep {
        if let EntityKind::Sheep(s) = &mut mob.kind { s.color = sheep_color(&mut world.rand); }
    }
    let id = world.spawn_entity(mob);
    if spider && world.rand.next_i32_bound(100) == 0 {
        let mut rider = new_mob(EntityKind::Skeleton);
        rider.place(x as f64, y as f64, z as f64, yaw, 0.0);
        let rider = world.spawn_entity(rider);
        super::with_entity(world, rider, |r, w| r.mount(w, Some(id)));
    }
    id
}

/// Try to wake each sleeping player with a monster at the bedside. True if anyone was woken.
/// The caller gets the woken players and must take them out of bed.
pub fn ambush_sleepers(world: &mut World) -> Vec<i32> {
    let players: Vec<i32> = world.players().map(|e| e.id).collect();
    players.into_iter().filter(|p| ambush(world, *p)).collect()
}

fn ambush(world: &mut World, player: i32) -> bool {
    let Some(p) = world.entity(player) else { return false };
    let (px, py, pz) = (p.x, p.y, p.z);
    for _ in 0..20 {
        let r = &mut world.rand;
        let x = floor(px) + r.next_i32_bound(32) - r.next_i32_bound(32);
        let z = floor(pz) + r.next_i32_bound(32) - r.next_i32_bound(32);
        let near_y = (floor(py) + r.next_i32_bound(16) - r.next_i32_bound(16)).clamp(1, 128);
        let name = ["Spider", "Zombie", "Skeleton"][r.next_i32_bound(3) as usize];
        let mut y = near_y;
        world.reach(x, z);
        while y > 2 && !is_normal_cube(world, x, y - 1, z) { y -= 1; }
        let limit = (near_y + 16).min(128);
        while !Category::Hostile.fits(world, x, y, z) && y < limit { y += 1; }
        if y >= limit { continue; }
        let Some(mut mob) = new_by_name(name) else { return false };
        mob.place((x as f32 + 0.5) as f64, y as f64, (z as f32 + 0.5) as f64, world.rand.next_f32() * 360.0, 0.0);
        if !mob.behavior().can_spawn(&mut mob, world) { continue; }
        let Some(p) = world.entity(player) else { return false };
        let Some(path) = pathfinding::to_entity(world, &mob, p, 32.0).filter(|p| p.points.len() > 1) else { continue };
        let close = |a: i32, b: f64| (a as f64 - b).abs() < 1.5;
        if !path.end().is_some_and(|(ex, ey, ez)| close(ex, px) && close(ez, pz) && close(ey, py)) { continue; }
        let (bx, by, bz) = beside_bed(world, (floor(px), floor(py), floor(pz)), 1).unwrap_or((x, y + 1, z));
        let (fx, fy, fz) = (bx as f32 + 0.5, by as f32, bz as f32 + 0.5);
        mob.place(fx as f64, fy as f64, fz as f64, 0.0, 0.0);
        let id = settle(world, mob, fx, fy, fz);
        super::with_entity(world, id, |m, w| living::talk(m, w));
        return true;
    }
    false
}

/// The state of a monster spawner block.
#[derive(Debug, Clone, PartialEq)]
pub struct MobSpawner {
    /// Save name of what it makes.
    pub mob: String,
    pub delay: i32,
    /// Angle of the little figure inside.
    pub yaw: f64,
    pub prev_yaw: f64,
}

impl Default for MobSpawner {
    fn default() -> Self { Self { mob: "Pig".into(), delay: 20, yaw: 0.0, prev_yaw: 0.0 } }
}

impl MobSpawner {
    fn rest(&mut self, world: &mut World) { self.delay = 200 + world.rand.next_i32_bound(600); }

    /// One tick of the block at (x, y, z). Idle unless a player is within 16 blocks.
    pub fn tick(&mut self, world: &mut World, x: i32, y: i32, z: i32) {
        self.prev_yaw = self.yaw;
        let corner = (x as f64, y as f64, z as f64);
        if closest_player(world, corner.0 + 0.5, corner.1 + 0.5, corner.2 + 0.5, 16.0).is_none() { return; }
        let mut spot = |c: i32| (c as f32 + world.rand.next_f32()) as f64;
        flames(&mut (spot(x), spot(y), spot(z)), world);
        self.yaw += (1000.0 / (self.delay as f32 + 200.0)) as f64;
        while self.yaw > 360.0 {
            self.yaw -= 360.0;
            self.prev_yaw -= 360.0;
        }
        if world.remote { return; }
        if self.delay == -1 { self.rest(world); }
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        for _ in 0..4 {
            let Some(mut mob) = new_by_name(&self.mob) else { return };
            let around = Aabb::new(corner.0 - 8.0, corner.1 - 4.0, corner.2 - 8.0, corner.0 + 9.0, corner.1 + 5.0, corner.2 + 9.0);
            let same = std::mem::discriminant(&mob.kind);
            let alike = |id: &i32| world.entity(*id).is_some_and(|e| std::mem::discriminant(&e.kind) == same || mobs::counts_as(&e.kind, &mob.kind));
            if world.entities_in_aabb(&around).iter().filter(|id| alike(id)).count() >= 6 { return self.rest(world); }
            let r = &mut world.rand;
            let mx = corner.0 + (r.next_f64() - r.next_f64()) * 4.0;
            let my = (y + r.next_i32_bound(3) - 1) as f64;
            let mz = corner.2 + (r.next_f64() - r.next_f64()) * 4.0;
            mob.place(mx, my, mz, r.next_f32() * 360.0, 0.0);
            if !mob.behavior().can_spawn(&mut mob, world) { continue; }
            // Refused where no chunk is loaded, but it still shows its cloud.
            let mut refused = (!world.has_chunk((mx / 16.0).floor() as i32, (mz / 16.0).floor() as i32)).then(|| mob.clone());
            let id = world.spawn_entity(mob);
            for _ in 0..20 {
                let mut spot = |c: f64| c + 0.5 + (world.rand.next_f32() - 0.5) as f64 * 2.0;
                flames(&mut (spot(corner.0), spot(corner.1), spot(corner.2)), world);
            }
            match &mut refused {
                Some(mob) => living::puff(mob, world, 10.0),
                None => { super::with_entity(world, id, |m, w| living::puff(m, w, 10.0)); }
            }
            self.rest(world);
        }
    }
}

fn flames((x, y, z): &mut (f64, f64, f64), world: &mut World) {
    for name in ["smoke", "flame"] { world.events.push(Event::Particle { name, x: *x, y: *y, z: *z, vx: 0.0, vy: 0.0, vz: 0.0 }); }
}
