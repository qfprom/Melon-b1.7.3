//! Decisions shared by creatures that walk, and the rules of the two big families: monsters and animals.

use super::super::{brightness_at, closest_player, living, pathfinding, Attacker, Entity};
use crate::math_helper::{atan2, cos, floor_d as floor, sin, sqrt_d as sqrt, wrap_degrees};
use crate::world::World;

const PI: f32 = std::f32::consts::PI;

/// Heading of a horizontal direction, in degrees.
fn heading(dx: f64, dz: f64) -> f32 { (atan2(dz, dx) * 180.0 / PI as f64) as f32 - 90.0 }

/// Chase a target or wander, along a path. Without a path, stand around like any other creature.
pub fn creature(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    e.living.circling = super::wolf::stays_put(e);
    match e.living.target.map(|t| (t, world.entity(t).filter(|t| t.is_alive()))) {
        None => {
            e.living.target = b.find_target(e, world);
            if e.living.target.is_some() { chase(e, world); }
        }
        Some((_, None)) => e.living.target = None,
        Some((id, Some(t))) => {
            let distance = t.distance_to(e);
            if living::can_see(e, world, id) { b.attack(e, world, id, distance) } else { b.lost_sight(e, world, id, distance) }
        }
    }

    if e.living.circling || e.living.target.is_none() || e.living.path.is_some() && e.rand.next_i32_bound(20) != 0 {
        if !e.living.circling && (e.living.path.is_none() && e.rand.next_i32_bound(80) == 0 || e.rand.next_i32_bound(80) == 0) {
            wander(e, world);
        }
    } else {
        chase(e, world);
    }

    let feet = floor(e.aabb.min_y + 0.5);
    let swimming = b.in_water(e, world) || e.in_lava(world);
    e.pitch = 0.0;
    if e.living.path.is_none() || e.rand.next_i32_bound(100) == 0 {
        living::idle(e, world);
        e.living.path = None;
        return;
    }
    let goal = advance(e);
    e.living.jumping = false;
    if let Some((x, y, z)) = goal {
        let turn = wrap_degrees(heading(x - e.x, z - e.z) - e.yaw).clamp(-30.0, 30.0);
        e.living.forward = e.living.speed;
        e.yaw += turn;
        if let Some(t) = e.living.target.filter(|_| e.living.circling).and_then(|t| world.entity_or_departed(t)) {
            let walking = e.yaw;
            e.yaw = heading(t.x - e.x, t.z - e.z);
            let off = (walking - e.yaw + 90.0) * PI / 180.0;
            e.living.strafe = -sin(off) * e.living.forward * 1.0;
            e.living.forward = cos(off) * e.living.forward * 1.0;
        }
        if y - feet as f64 > 0.0 { e.living.jumping = true; }
    }
    if let Some(t) = e.living.target { living::face(e, world, t, 30.0, 30.0); }
    if e.collided_horizontally && e.living.path.is_none() { e.living.jumping = true; }
    if e.rand.next_f32() < 0.8 && swimming { e.living.jumping = true; }
}

/// Tick off the points already reached and return the one to steer for. Drops a finished path.
fn advance(e: &mut Entity) -> Option<(f64, f64, f64)> {
    let near = (e.width * 2.0) as f64;
    loop {
        let path = e.living.path.as_mut()?;
        let (x, y, z) = path.next_position(e.width);
        let (dx, dz) = (x - e.x, z - e.z);
        if dx * dx + dz * dz >= near * near { return Some((x, y, z)); }
        path.next += 1;
        if path.is_done() { e.living.path = None; }
    }
}

fn chase(e: &mut Entity, world: &World) {
    let path = e.living.target.and_then(|t| world.entity_or_departed(t)).and_then(|t| pathfinding::to_entity(world, e, t, 16.0));
    e.living.path = path;
}

/// Pick the best liked of ten random blocks nearby and go there.
fn wander(e: &mut Entity, world: &World) {
    let b = e.behavior();
    let mut best = None;
    let mut best_weight = -99999.0;
    for _ in 0..10 {
        let mut near = |at: f64, spread: i32| floor(at + e.rand.next_i32_bound(spread * 2 + 1) as f64 - spread as f64);
        let (x, y, z) = (near(e.x, 6), near(e.y, 3), near(e.z, 6));
        let weight = b.block_weight(world, x, y, z);
        if weight > best_weight { (best, best_weight) = (Some((x, y, z)), weight); }
    }
    if let Some((x, y, z)) = best { e.living.path = pathfinding::to_block(world, e, x, y, z, 10.0); }
}

/// Beside its room to stand, a walker only appears where it does not mind being.
pub fn creature_can_spawn(e: &Entity, world: &mut World) -> bool {
    living::has_room(e, world) && e.behavior().block_weight(world, floor(e.x), floor(e.aabb.min_y), floor(e.z)) >= 0.0
}

// --- monsters ---

pub fn monster_tick(e: &mut Entity, world: &mut World) {
    living::tick(e, world);
    if !world.remote && world.difficulty == 0 { e.remove(world); }
}

/// Monsters grow stale three times as fast in the light.
pub fn monster_update(e: &mut Entity, world: &mut World) {
    if e.brightness(world) > 0.5 { e.living.idle_ticks += 2; }
    living::update(e, world);
}

pub fn catch_fire_in_daylight(e: &mut Entity, world: &World) {
    if world.sky_darkening >= 4 { return; }
    let light = e.brightness(world);
    if light > 0.5 && world.can_see_sky(floor(e.x), floor(e.y), floor(e.z)) && e.rand.next_f32() * 30.0 < (light - 0.4) * 2.0 { e.fire = 300; }
}

/// The nearest player within 16 blocks, if in sight.
pub fn visible_player(e: &Entity, world: &World) -> Option<i32> {
    closest_player(world, e.x, e.y, e.z, 16.0).filter(|p| living::can_see(e, world, p.id)).map(|p| p.id)
}

/// Take the damage, then go after whoever dealt it.
pub fn monster_hurt(e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
    if !living::hurt(e, world, by, damage) { return false; }
    if let Some(a) = by.filter(|a| e.rider != Some(a.id) && e.vehicle != Some(a.id) && a.id != e.id) { e.living.target = Some(a.id); }
    true
}

pub fn overlaps_vertically(e: &Entity, t: &Entity) -> bool { t.aabb.max_y > e.aabb.min_y && t.aabb.min_y < e.aabb.max_y }

/// Hit a target at arm's length, once a second.
pub fn melee(e: &mut Entity, world: &mut World, target: i32, distance: f32) {
    if e.living.attack_time > 0 || distance >= 2.0 || !world.entity(target).is_some_and(|t| overlaps_vertically(e, t)) { return; }
    e.living.attack_time = 20;
    let damage = e.kind.attack_strength();
    strike(e, world, target, damage);
}

pub fn strike(e: &Entity, world: &mut World, target: i32, damage: i32) {
    let me = Attacker::of(e);
    super::super::with_entity(world, target, |t, w| t.hurt(w, Some(&me), damage));
}

/// Jump at the target from a few blocks away.
pub fn pounce(e: &mut Entity, world: &World, target: i32) {
    let Some(t) = world.entity(target).filter(|_| e.on_ground) else { return };
    let (dx, dz) = (t.x - e.x, t.z - e.z);
    let len = sqrt(dx * dx + dz * dz) as f64;
    let (fifth, reach) = (0.2f32 as f64, 0.8f32 as f64);
    e.motion_x = dx / len * 0.5 * reach + e.motion_x * fifth;
    e.motion_z = dz / len * 0.5 * reach + e.motion_z * fifth;
    e.motion_y = 0.4f32 as f64;
}

/// Hostile creatures appear in the dark. A thunderstorm counts as night.
pub fn monster_can_spawn(e: &mut Entity, world: &mut World) -> bool {
    let (x, y, z) = (floor(e.x), floor(e.aabb.min_y), floor(e.z));
    if world.sky_light(x, y, z) as i32 > e.rand.next_i32_bound(32) { return false; }
    let real = world.sky_darkening;
    if world.weather.is_thundering() { world.sky_darkening = 10; }
    let light = world.light_value(x, y, z) as i32;
    world.sky_darkening = real;
    light <= e.rand.next_i32_bound(8) && creature_can_spawn(e, world)
}

pub fn dark_weight(world: &World, x: i32, y: i32, z: i32) -> f32 { 0.5 - brightness_at(world, x, y, z) }

// --- animals ---

const GRASS: u8 = 2;

/// Light of a block with the sun at full strength.
fn full_light(world: &World, x: i32, y: i32, z: i32) -> u8 { world.sky_light(x, y, z).max(world.block_light(x, y, z)) }

pub fn grass_weight(world: &World, x: i32, y: i32, z: i32) -> f32 {
    if world.block_id(x, y - 1, z) == GRASS { 10.0 } else { brightness_at(world, x, y, z) - 0.5 }
}

pub fn animal_can_spawn(e: &Entity, world: &mut World) -> bool {
    let (x, y, z) = (floor(e.x), floor(e.aabb.min_y), floor(e.z));
    world.block_id(x, y - 1, z) == GRASS && full_light(world, x, y, z) > 8 && creature_can_spawn(e, world)
}
