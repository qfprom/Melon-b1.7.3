//! Arrows, snowballs, eggs and ghast fireballs.
//!
//! All of them fly the same way: test the segment covered this tick against blocks and entities,
//! react to the first hit, move, turn towards the motion, slow down.

use super::geom::{clip, degrees, distance, solid_box, unwrap_angle};
use super::{new_entity, strike};
use crate::entity::{living, Attacker, Entity, EntityKind, FireballData, ProjectileData};
use crate::math_helper::{cos, sin, sqrt_d};
use crate::physics::Vec3;
use crate::world::{RayHit, World};
use crate::Vec3d;
use std::f32::consts::PI;

/// Ticks after which something stuck in a block disappears.
const STUCK_TICKS: i32 = 1200;

/// What a projectile ran into.
pub(super) enum Hit { Block(RayHit), Entity(i32) }

fn at(kind: EntityKind, size: f32, x: f64, y: f64, z: f64) -> Entity {
    let mut e = new_entity(kind, size, size);
    e.set_position(x, y, z);
    e
}

pub fn arrow(x: f64, y: f64, z: f64) -> Entity { at(EntityKind::Arrow(Default::default()), 0.5, x, y, z) }
pub fn thrown_snowball(x: f64, y: f64, z: f64) -> Entity { at(EntityKind::Snowball(Default::default()), 0.25, x, y, z) }
pub fn thrown_egg(x: f64, y: f64, z: f64) -> Entity { at(EntityKind::Egg(Default::default()), 0.25, x, y, z) }

/// Fireball at (x,y,z) accelerating along `aim`.
pub fn fireball(x: f64, y: f64, z: f64, aim: Vec3d) -> Entity {
    let mut e = at(EntityKind::Fireball(FireballData::default()), 1.0, x, y, z);
    accelerate(&mut e, toward(aim));
    (e.prev_x, e.prev_y, e.prev_z) = (x, y, z);
    e
}

fn accelerate(e: &mut Entity, by: Vec3d) {
    if let EntityKind::Fireball(f) = &mut e.kind { (f.accel_x, f.accel_y, f.accel_z) = (by.x, by.y, by.z); }
}

/// The part all flying things share.
fn flight(e: &mut Entity) -> Option<&mut ProjectileData> {
    match &mut e.kind {
        EntityKind::Arrow(p) | EntityKind::Snowball(p) | EntityKind::Egg(p) => Some(p),
        EntityKind::Fireball(f) => Some(&mut f.projectile),
        EntityKind::FishingHook(h) => Some(&mut h.projectile),
        _ => None,
    }
}

/// Who sent this flying thing off.
pub fn shot_by(e: &Entity) -> Option<i32> {
    match &e.kind {
        EntityKind::Arrow(p) | EntityKind::Snowball(p) | EntityKind::Egg(p) => p.shooter,
        EntityKind::Fireball(f) => f.projectile.shooter,
        EntityKind::FishingHook(h) => h.projectile.shooter,
        _ => None,
    }
}

fn toward(aim: Vec3d) -> Vec3d {
    let len = sqrt_d(aim.x * aim.x + aim.y * aim.y + aim.z * aim.z) as f64;
    Vec3d::new(aim.x / len * 0.1, aim.y / len * 0.1, aim.z / len * 0.1)
}

/// Put `e` in the right hand of `shooter` and send it off where the shooter looks.
pub(super) fn launch(e: &mut Entity, shooter: &Entity, eye_y: f64, strength: f32) {
    e.place(shooter.x, eye_y, shooter.z, shooter.yaw, shooter.pitch);
    let (yaw, pitch) = (e.yaw / 180.0 * PI, e.pitch / 180.0 * PI);
    e.set_position(e.x - (cos(yaw) * 0.16) as f64, e.y - 0.1f32 as f64, e.z - (sin(yaw) * 0.16) as f64);
    let aim = Vec3d::new(
        (-sin(yaw) * cos(pitch) * strength) as f64,
        (-sin(pitch) * strength) as f64,
        (cos(yaw) * cos(pitch) * strength) as f64,
    );
    throw(e, aim, 1.5, 1.0);
}

/// Set the motion to `aim` scaled to `speed`, with a random error proportional to `spread`.
pub fn throw(e: &mut Entity, aim: Vec3d, speed: f32, spread: f32) {
    let len = sqrt_d(aim.x * aim.x + aim.y * aim.y + aim.z * aim.z) as f64;
    let mut aimed = |v: f64| (v / len + e.rand.next_gaussian() * 0.0075f32 as f64 * spread as f64) * speed as f64;
    let (x, y, z) = (aimed(aim.x), aimed(aim.y), aimed(aim.z));
    (e.motion_x, e.motion_y, e.motion_z) = (x, y, z);
    face_motion(e);
    if let Some(p) = flight(e) { p.ticks_in_ground = 0; }
}

/// Point along the motion at once, without turning.
pub(super) fn face_motion(e: &mut Entity) {
    let flat = sqrt_d(e.motion_x * e.motion_x + e.motion_z * e.motion_z);
    e.yaw = degrees(e.motion_x, e.motion_z);
    e.pitch = degrees(e.motion_y, flat as f64);
    (e.prev_yaw, e.prev_pitch) = (e.yaw, e.pitch);
}

pub fn shoot_arrow(shooter: &Entity) -> Entity {
    let data = ProjectileData { shooter: Some(shooter.id), from_player: shooter.is_player(), ..Default::default() };
    let mut e = new_entity(EntityKind::Arrow(data), 0.5, 0.5);
    launch(&mut e, shooter, shooter.y + shooter.eye_height() as f64, 1.0);
    e
}

fn thrown_by(shooter: &Entity, kind: fn(ProjectileData) -> EntityKind) -> Entity {
    let mut e = new_entity(kind(ProjectileData { shooter: Some(shooter.id), ..Default::default() }), 0.25, 0.25);
    launch(&mut e, shooter, shooter.y + shooter.eye_height() as f64, 0.4);
    e
}

pub fn shoot_snowball(shooter: &Entity) -> Entity { thrown_by(shooter, EntityKind::Snowball) }
pub fn shoot_egg(shooter: &Entity) -> Entity { thrown_by(shooter, EntityKind::Egg) }

/// Ghast shot from the shooter's position roughly along `aim`.
pub fn shoot_fireball(shooter: &Entity, aim: Vec3d) -> Entity {
    let projectile = ProjectileData { shooter: Some(shooter.id), ..Default::default() };
    let mut e = new_entity(EntityKind::Fireball(FireballData { projectile, ..Default::default() }), 1.0, 1.0);
    e.place(shooter.x, shooter.y, shooter.z, shooter.yaw, shooter.pitch);
    let mut off = |v: f64| v + e.rand.next_gaussian() * 0.4;
    let push = toward(Vec3d::new(off(aim.x), off(aim.y), off(aim.z)));
    accelerate(&mut e, push);
    e
}

/// First thing in the way of this tick's motion. The owner cannot be hit during the first `grace` ticks.
pub(super) fn scan(e: &Entity, world: &World, owner: Option<i32>, in_grace: bool, solid_only: bool) -> Option<Hit> {
    let from = Vec3d::new(e.x, e.y, e.z);
    let mut to = Vec3d::new(e.x + e.motion_x, e.y + e.motion_y, e.z + e.motion_z);
    let block = world.ray_trace(from, to, false, solid_only);
    if let Some(hit) = &block { to = hit.pos; }
    if world.remote && matches!(e.kind, EntityKind::Snowball(_) | EntityKind::Egg(_)) { return block.map(Hit::Block); }
    let area = e.aabb.stretch(e.motion_x, e.motion_y, e.motion_z).expand(1.0, 1.0, 1.0);
    let mut best: Option<i32> = None;
    let mut best_far = 0.0;
    for id in world.entities_in_aabb(&area) {
        if id == e.id || (in_grace && owner == Some(id)) { continue; }
        let Some(other) = world.entity(id) else { continue };
        if !other.behavior().is_target(other) { continue; }
        let margin = 0.3f32 as f64;
        let Some(point) = clip(&other.aabb.expand(margin, margin, margin), from, to) else { continue };
        let far = distance(from, point);
        // A hit at distance zero never counts as nearest, so a later entity replaces it.
        if far < best_far || best_far == 0.0 { (best, best_far) = (Some(id), far); }
    }
    best.map(Hit::Entity).or(block.map(Hit::Block))
}

/// Break loose from a block that vanished, with a little of the old motion left.
fn shake_loose(e: &mut Entity) {
    e.motion_x *= (e.rand.next_f32() * 0.2) as f64;
    e.motion_y *= (e.rand.next_f32() * 0.2) as f64;
    e.motion_z *= (e.rand.next_f32() * 0.2) as f64;
}

/// Turn a fifth of the way from the previous angles towards the motion.
pub(super) fn turn_to_motion(e: &mut Entity) {
    let flat = sqrt_d(e.motion_x * e.motion_x + e.motion_z * e.motion_z);
    let (yaw, pitch) = (degrees(e.motion_x, e.motion_z), degrees(e.motion_y, flat as f64));
    e.prev_pitch = unwrap_angle(pitch, e.prev_pitch);
    e.prev_yaw = unwrap_angle(yaw, e.prev_yaw);
    e.pitch = e.prev_pitch + (pitch - e.prev_pitch) * 0.2;
    e.yaw = e.prev_yaw + (yaw - e.prev_yaw) * 0.2;
}

fn advance(e: &mut Entity) {
    e.x += e.motion_x;
    e.y += e.motion_y;
    e.z += e.motion_z;
    turn_to_motion(e);
}

/// Bubbles when under water. Returns the drag to use.
fn drag_with_bubbles(e: &Entity, world: &mut World, in_air: f32) -> f64 {
    if !e.in_water { return in_air as f64; }
    for _ in 0..4 {
        let (x, y, z) = (e.x - e.motion_x * 0.25, e.y - e.motion_y * 0.25, e.z - e.motion_z * 0.25);
        world.spawn_particle("bubble", x, y, z, e.motion_x, e.motion_y, e.motion_z);
    }
    0.8f32 as f64
}

fn slow(e: &mut Entity, drag: f64) {
    e.motion_x *= drag;
    e.motion_y *= drag;
    e.motion_z *= drag;
}

fn arrow_mut(e: &mut Entity) -> &mut ProjectileData {
    match &mut e.kind { EntityKind::Arrow(a) => a, _ => unreachable!("arrow tick on another kind") }
}

pub(super) fn tick_arrow(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    if e.prev_pitch == 0.0 && e.prev_yaw == 0.0 { face_motion(e); }
    let here = Vec3d::new(e.x, e.y, e.z);
    let (x, y, z) = arrow_mut(e).tile;
    if world.block_id(x, y, z) > 0 && solid_box(world, x, y, z).is_some_and(|b| b.contains(Vec3::new(here.x, here.y, here.z))) { arrow_mut(e).in_ground = true; }
    let a = arrow_mut(e);
    if a.shake > 0 { a.shake -= 1; }
    if a.in_ground {
        if (world.block_id(x, y, z) as i32, world.block_meta(x, y, z) as i32) == (a.in_tile, a.in_data) {
            a.ticks_in_ground += 1;
            if a.ticks_in_ground == STUCK_TICKS { e.remove(world); }
        } else {
            a.in_ground = false;
            (a.ticks_in_ground, a.ticks_in_air) = (0, 0);
            shake_loose(e);
        }
        return;
    }
    a.ticks_in_air += 1;
    let (owner, grace) = (a.shooter, a.ticks_in_air < 5);
    match scan(e, world, owner, grace, true) {
        Some(Hit::Entity(id)) => {
            if world.with_entity(id, |other, world| strike(other, world, owner, 4)) == Some(true) {
                hit_sound(e, world);
                e.remove(world);
            } else {
                slow(e, -0.1f32 as f64);
                e.yaw += 180.0;
                e.prev_yaw += 180.0;
                arrow_mut(e).ticks_in_air = 0;
            }
        }
        Some(Hit::Block(hit)) => {
            let (id, meta) = (world.block_id(hit.x, hit.y, hit.z), world.block_meta(hit.x, hit.y, hit.z));
            let a = arrow_mut(e);
            a.tile = (hit.x, hit.y, hit.z);
            (a.in_tile, a.in_data, a.in_ground) = (id as i32, meta as i32, true);
            a.shake = 7;
            e.motion_x = (hit.pos.x - e.x) as f32 as f64;
            e.motion_y = (hit.pos.y - e.y) as f32 as f64;
            e.motion_z = (hit.pos.z - e.z) as f32 as f64;
            let far = sqrt_d(e.motion_x * e.motion_x + e.motion_y * e.motion_y + e.motion_z * e.motion_z) as f64;
            // Stop just short of the surface.
            let back = 0.05f32 as f64;
            e.x -= e.motion_x / far * back;
            e.y -= e.motion_y / far * back;
            e.z -= e.motion_z / far * back;
            hit_sound(e, world);
        }
        None => {}
    }
    advance(e);
    let drag = drag_with_bubbles(e, world, 0.99);
    slow(e, drag);
    e.motion_y -= 0.03f32 as f64;
    e.set_position(e.x, e.y, e.z);
}

fn hit_sound(e: &mut Entity, world: &mut World) {
    let pitch = 1.2 / (e.rand.next_f32() * 0.2 + 0.9);
    world.play_sound(e.x, e.y - e.y_offset as f64, e.z, "random.drr", 1.0, pitch);
}

/// Start of a tick for everything but arrows: count time in the air, or sit in a block until it goes
/// away. Returns true when the tick is over.
pub(super) fn lodged(e: &mut Entity, world: &mut World) -> bool {
    let Some(p) = flight(e) else { return true };
    if p.shake > 0 { p.shake -= 1; }
    if !p.in_ground { p.ticks_in_air += 1; return false; }
    if world.block_id(p.tile.0, p.tile.1, p.tile.2) as i32 == p.in_tile {
        p.ticks_in_ground += 1;
        if p.ticks_in_ground == STUCK_TICKS { e.remove(world); }
        return true;
    }
    p.in_ground = false;
    (p.ticks_in_ground, p.ticks_in_air) = (0, 0);
    shake_loose(e);
    false
}

pub(super) fn tick_thrown(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    if lodged(e, world) { return; }
    let Some((owner, grace)) = flight(e).map(|p| (p.shooter, p.ticks_in_air < 5)) else { return };
    if let Some(hit) = scan(e, world, owner, grace, false) {
        if let Hit::Entity(id) = hit { world.with_entity(id, |other, world| strike(other, world, owner, 0)); }
        if matches!(e.kind, EntityKind::Egg(_)) && !world.remote && e.rand.next_i32_bound(8) == 0 {
            let chicks = if e.rand.next_i32_bound(32) == 0 { 4 } else { 1 };
            for _ in 0..chicks { hatch(e, world); }
        }
        for _ in 0..8 { world.spawn_particle("snowballpoof", e.x, e.y, e.z, 0.0, 0.0, 0.0); }
        e.remove(world);
    }
    advance(e);
    let drag = drag_with_bubbles(e, world, 0.99);
    slow(e, drag);
    e.motion_y -= 0.03f32 as f64;
    e.set_position(e.x, e.y, e.z);
}

fn hatch(egg: &Entity, world: &mut World) {
    let mut chick = crate::entity::mobs::new_mob(EntityKind::Chicken(Default::default()));
    chick.place(egg.x, egg.y, egg.z, egg.yaw, 0.0);
    world.spawn_entity(chick);
}

pub(super) fn tick_fireball(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    e.fire = 10;
    if lodged(e, world) { return; }
    let EntityKind::Fireball(f) = &e.kind else { return };
    let (owner, grace, push) = (f.projectile.shooter, f.projectile.ticks_in_air < 25, (f.accel_x, f.accel_y, f.accel_z));
    if let Some(hit) = scan(e, world, owner, grace, false) {
        if !world.remote {
            if let Hit::Entity(id) = hit { world.with_entity(id, |other, world| strike(other, world, owner, 0)); }
            crate::explosion::explode(world, None, e.x, e.y, e.z, 1.0, true);
            // The blast also throws the fireball itself. It has no distance to the centre, so Beta divides by zero.
            (e.motion_x, e.motion_y, e.motion_z) = (f64::NAN, f64::NAN, f64::NAN);
        }
        e.remove(world);
    }
    advance(e);
    let drag = drag_with_bubbles(e, world, 0.95);
    e.motion_x = (e.motion_x + push.0) * drag;
    e.motion_y = (e.motion_y + push.1) * drag;
    e.motion_z = (e.motion_z + push.2) * drag;
    world.spawn_particle("smoke", e.x, e.y + 0.5, e.z, 0.0, 0.0, 0.0);
    e.set_position(e.x, e.y, e.z);
}

/// A fireball that is hit flies off where the attacker looks.
pub(super) fn deflect(e: &mut Entity, attacker: Option<&Attacker>) -> bool {
    e.velocity_changed = true;
    let Some(by) = attacker else { return false };
    if by.kind.is_living() {
        let look = living::look(by.yaw, by.pitch);
        (e.motion_x, e.motion_y, e.motion_z) = (look.x, look.y, look.z);
        accelerate(e, Vec3d::new(look.x * 0.1, look.y * 0.1, look.z * 0.1));
    }
    true
}

/// Arrow, egg or snowball (by item ID) shot by a dispenser towards (`dx`, `dz`).
pub fn dispensed(item: i16, x: f64, y: f64, z: f64, dx: i32, dz: i32) -> Entity {
    let mut e = match item {
        262 => arrow(x, y, z),
        344 => thrown_egg(x, y, z),
        _ => thrown_snowball(x, y, z),
    };
    if let EntityKind::Arrow(p) = &mut e.kind { p.from_player = true; }
    throw(&mut e, Vec3d::new(dx as f64, 0.1f32 as f64, dz as f64), 1.1, 6.0);
    e
}
