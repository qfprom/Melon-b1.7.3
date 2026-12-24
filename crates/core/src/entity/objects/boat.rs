//! Boats.

use super::geom::{atan2, grow};
use super::trig::sin_cos;
use super::{centered, drop_item, follow_server, submerged};
use crate::entity::{floor, BoatData, Entity, EntityKind};
use crate::world::World;

const PLANKS: i16 = 5;
const STICK: i16 = 280;
const SNOW: u8 = 78;

/// Ticks of rocking after a hit.
const ROCKING: i32 = 10;

/// A boat whose bottom is at `y`.
pub fn boat(x: f64, y: f64, z: f64) -> Entity {
    let mut e = centered(EntityKind::Boat(BoatData::default()), 1.5, 0.6, x, y, z);
    e.set_position(x, y + e.y_offset as f64, z);
    e
}

fn boat_mut(e: &mut Entity) -> &mut BoatData {
    match &mut e.kind { EntityKind::Boat(b) => b, _ => unreachable!("boat tick on another kind") }
}

/// The rider sits a little towards the bow.
pub(super) fn seat_offset(yaw: f32) -> (f64, f64) {
    let (s, c) = sin_cos(yaw as f64 * std::f64::consts::PI / 180.0);
    (c * 0.4, s * 0.4)
}

fn break_up(e: &Entity, world: &mut World) {
    for id in [PLANKS, PLANKS, PLANKS, STICK, STICK] { drop_item(e, world, id); }
}

pub(super) fn attack(e: &mut Entity, world: &mut World, damage: i32) -> bool {
    if world.remote || e.dead { return true; }
    let b = boat_mut(e);
    b.rocking_direction = -b.rocking_direction;
    b.time_since_hit = ROCKING;
    b.damage += damage * 10;
    let broken = b.damage > 40;
    e.velocity_changed = true;
    if broken {
        super::eject_rider(e, world);
        break_up(e, world);
        e.remove(world);
    }
    true
}

pub(super) fn tick(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    let b = boat_mut(e);
    b.time_since_hit -= (b.time_since_hit > 0) as i32;
    b.damage -= (b.damage > 0) as i32;
    (e.prev_x, e.prev_y, e.prev_z) = (e.x, e.y, e.z);
    let depth = submerged(e, world, |y| y);
    if world.remote { drift_remote(e); return; }

    if depth < 1.0 {
        e.motion_y += 0.04f32 as f64 * (depth * 2.0 - 1.0);
    } else {
        if e.motion_y < 0.0 { e.motion_y /= 2.0; }
        e.motion_y += 0.007f32 as f64;
    }
    if let Some(r) = e.rider.and_then(|r| world.entity(r)) {
        e.motion_x += r.motion_x * 0.2;
        e.motion_z += r.motion_z * 0.2;
    }
    e.motion_x = e.motion_x.clamp(-0.4, 0.4);
    e.motion_z = e.motion_z.clamp(-0.4, 0.4);
    if e.on_ground { scale(e, 0.5, 0.5); }
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);

    let speed = (e.motion_x * e.motion_x + e.motion_z * e.motion_z).sqrt();
    if speed > 0.15 { wake(e, world, speed); }
    if e.collided_horizontally && speed > 0.15 {
        e.remove(world);
        break_up(e, world);
    } else {
        scale(e, 0.99f32 as f64, 0.95f32 as f64);
    }

    e.pitch = 0.0;
    let (dx, dz) = (e.prev_x - e.x, e.prev_z - e.z);
    let mut heading = e.yaw as f64;
    if dx * dx + dz * dz > 0.001 { heading = (atan2(dz, dx) * 180.0 / std::f64::consts::PI) as f32 as f64; }
    let mut turn = heading - e.yaw as f64;
    while turn >= 180.0 { turn -= 360.0; }
    while turn < -180.0 { turn += 360.0; }
    let yaw = (e.yaw as f64 + turn.clamp(-20.0, 20.0)) as f32;
    e.set_rotation(yaw, 0.0);

    for id in world.entities_in_aabb(&grow(&e.aabb, 0.2f32 as f64, 0.0, 0.2f32 as f64)) {
        if id == e.id || Some(id) == e.rider { continue; }
        if !world.entity(id).is_some_and(|o| matches!(o.kind, EntityKind::Boat(_))) { continue; }
        world.with_entity(id, |other, world| other.behavior().push(other, world, e));
    }
    // The hull clears thin snow at its four corners.
    for i in 0..4 {
        let x = floor(e.x + ((i % 2) as f64 - 0.5) * 0.8);
        let z = floor(e.z + ((i / 2) as f64 - 0.5) * 0.8);
        let y = floor(e.y);
        if world.block_id(x, y, z) == SNOW { world.set_block_notify(x, y, z, 0, 0); }
    }
    if e.rider.and_then(|r| world.entity(r)).is_some_and(|r| r.dead) { e.rider = None; }
}

fn scale(e: &mut Entity, flat: f64, up: f64) {
    e.motion_x *= flat;
    e.motion_y *= up;
    e.motion_z *= flat;
}

fn drift_remote(e: &mut Entity) {
    let mut lerp = std::mem::take(&mut boat_mut(e).lerp);
    let moved = follow_server(e, &mut lerp);
    boat_mut(e).lerp = lerp;
    if moved { return; }
    e.set_position(e.x + e.motion_x, e.y + e.motion_y, e.z + e.motion_z);
    if e.on_ground { scale(e, 0.5, 0.5); }
    scale(e, 0.99f32 as f64, 0.95f32 as f64);
}

/// Splashes at the bow and along the sides.
fn wake(e: &mut Entity, world: &mut World, speed: f64) {
    let (s, c) = sin_cos(e.yaw as f64 * std::f64::consts::PI / 180.0);
    let mut i = 0;
    while (i as f64) < 1.0 + speed * 60.0 {
        i += 1;
        let along = (e.rand.next_f32() * 2.0 - 1.0) as f64;
        let side = (e.rand.next_i32_bound(2) * 2 - 1) as f64 * 0.7;
        let (x, z) = if e.rand.next_bool() {
            (e.x - c * along * 0.8 + s * side, e.z - s * along * 0.8 - c * side)
        } else {
            (e.x + c + s * along * 0.7, e.z + s - c * along * 0.7)
        };
        world.spawn_particle("splash", x, e.y - 0.125, z, e.motion_x, e.motion_y, e.motion_z);
    }
}
