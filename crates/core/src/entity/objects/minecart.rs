//! Minecarts: empty, with a chest, with a furnace.

use super::{centered, drop_item, dropped_item, follow_server};
use crate::entity::{floor, using, is_normal_cube, Entity, EntityKind, MinecartData};
use crate::item::ItemStack;
use crate::math_helper::{atan2, sqrt_d};
use crate::world::World;
use crate::Vec3d;

const POWERED_RAIL: u8 = 27;
const DETECTOR_RAIL: u8 = 28;
const RAIL: u8 = 66;
/// Speed limit per axis, blocks per tick.
const MAX_SPEED: f64 = 0.4;

/// Values of `MinecartData::cart_type`.
pub const EMPTY_CART: i32 = 0;
pub const CHEST_CART: i32 = 1;
pub const FURNACE_CART: i32 = 2;
/// Slots a chest cart uses.
pub const CART_SLOTS: usize = 27;

/// A cart whose bottom is at `y`.
pub fn minecart(x: f64, y: f64, z: f64, cart_type: i32) -> Entity {
    let cart = MinecartData { cart_type, ..Default::default() };
    let mut e = centered(EntityKind::Minecart(Box::new(cart)), 0.98, 0.7, x, y, z);
    e.set_position(x, y + e.y_offset as f64, z);
    e
}

fn cart_mut(e: &mut Entity) -> &mut MinecartData {
    match &mut e.kind { EntityKind::Minecart(c) => c, _ => unreachable!("minecart tick on another kind") }
}

fn is_furnace(e: &Entity) -> bool { matches!(&e.kind, EntityKind::Minecart(c) if c.cart_type == FURNACE_CART) }

// --- damage ---

/// Throw the contents of a chest cart around in handfuls of 10 to 30.
pub(super) fn spill(e: &mut Entity, world: &mut World) {
    let cart = cart_mut(e);
    let slots: Vec<_> = cart.cargo.iter().take(CART_SLOTS).copied().flatten().collect();
    // Empty stacks stay behind for a window that is still open.
    for stack in cart.cargo.iter_mut().flatten() { stack.count = 0; }
    if cart.cart_type == CHEST_CART { using::cart_gone(world, e.id, &cart_mut(e).cargo); }
    for mut stack in slots {
        let mut spot = || (e.rand.next_f32() * 0.8 + 0.1) as f64;
        let (dx, dy, dz) = (spot(), spot(), spot());
        while stack.count > 0 {
            let n = (e.rand.next_i32_bound(21) + 10).min(stack.count as i32) as i8;
            stack.count -= n;
            let mut item = dropped_item(e.x + dx, e.y + dy, e.z + dz, ItemStack { count: n, ..stack });
            let mut fling = |up: f32| (e.rand.next_gaussian() as f32 * 0.05 + up) as f64;
            (item.motion_x, item.motion_y, item.motion_z) = (fling(0.0), fling(0.2), fling(0.0));
            world.spawn_entity(item);
        }
    }
}

pub(super) fn attack(e: &mut Entity, world: &mut World, damage: i32) -> bool {
    if world.remote || e.dead { return true; }
    let c = cart_mut(e);
    c.rocking_direction = -c.rocking_direction;
    c.time_since_hit = 10;
    c.damage += damage * 10;
    let (broken, extra) = (c.damage > 40, match c.cart_type { CHEST_CART => Some(54), FURNACE_CART => Some(61), _ => None });
    e.velocity_changed = true;
    if broken {
        super::eject_rider(e, world);
        e.remove(world);
        drop_item(e, world, 328);
        if let Some(block) = extra { drop_item(e, world, block); }
    }
    true
}

// --- track geometry ---

/// The two ends of a rail by its shape (metadata), as steps from the block's centre.
/// Shapes 2 to 5 climb; their low end has dy = -1. Shapes 6 to 9 are curves.
fn ends(shape: u8) -> [(i32, i32, i32); 2] {
    const W: (i32, i32, i32) = (-1, 0, 0);
    const E: (i32, i32, i32) = (1, 0, 0);
    const N: (i32, i32, i32) = (0, 0, -1);
    const S: (i32, i32, i32) = (0, 0, 1);
    let low = |d: (i32, i32, i32)| (d.0, -1, d.2);
    match shape {
        1 => [W, E],
        2 => [low(W), E],
        3 => [W, low(E)],
        4 => [N, low(S)],
        5 => [low(N), S],
        6 => [S, E],
        7 => [S, W],
        8 => [N, W],
        9 => [N, E],
        _ => [N, S],
    }
}

fn is_rail(id: u8) -> bool { matches!(id, RAIL | POWERED_RAIL | DETECTOR_RAIL) }

/// A rail found at or just under a point.
struct Track { x: i32, y: i32, z: i32, id: u8, meta: u8, shape: u8 }

impl Track {
    fn at(world: &World, x: f64, y: f64, z: f64) -> Option<Track> {
        let (x, mut y, z) = (floor(x), floor(y), floor(z));
        if is_rail(world.block_id(x, y - 1, z)) { y -= 1; }
        let id = world.block_id(x, y, z);
        if !is_rail(id) { return None; }
        let meta = world.block_meta(x, y, z);
        // The special rails keep a flag in the top bit; they have no curves.
        let shape = if id == RAIL { meta } else { meta & 7 };
        Some(Track { x, y, z, id, meta, shape })
    }

    fn climbs(&self) -> bool { (2..=5).contains(&self.shape) }

    fn base(&self) -> f64 { (self.y + self.climbs() as i32) as f64 }

    /// Extra height if the point (x,z) already left the block over its low end.
    fn drop_beyond(&self, x: f64, z: f64) -> i32 {
        ends(self.shape).into_iter()
            .find(|e| e.1 != 0 && floor(x) - self.x == e.0 && floor(z) - self.z == e.2)
            .map_or(0, |e| e.1)
    }

    /// Slide (x,z) onto the middle line: the line's start, its extent, and how far along the point is.
    fn project(&self, x: f64, z: f64) -> (Vec3d, Vec3d, f64) {
        let [a, b] = ends(self.shape);
        let point = |e: (i32, i32, i32)| Vec3d::new(
            self.x as f64 + 0.5 + e.0 as f64 * 0.5,
            self.y as f64 + 0.5 + e.1 as f64 * 0.5,
            self.z as f64 + 0.5 + e.2 as f64 * 0.5,
        );
        let (from, to) = (point(a), point(b));
        let along = Vec3d::new(to.x - from.x, (to.y - from.y) * 2.0, to.z - from.z);
        let t = if along.x == 0.0 { z - self.z as f64 }
            else if along.z == 0.0 { x - self.x as f64 }
            else { ((x - from.x) * along.x + (z - from.z) * along.z) * 2.0 };
        (from, along, t)
    }
}

/// The point of the track nearest to a cart at (x,y,z), if it is on a track.
pub fn track_point(world: &World, x: f64, y: f64, z: f64) -> Option<Vec3d> {
    let track = Track::at(world, x, y, z)?;
    let (from, along, t) = track.project(x, z);
    let mut p = Vec3d::new(from.x + along.x * t, from.y + along.y * t, from.z + along.z * t);
    if along.y < 0.0 { p.y += 1.0; }
    if along.y > 0.0 { p.y += 0.5; }
    Some(p)
}

/// The track point `ahead` blocks further along (behind if negative). The renderer tilts the cart with it.
pub fn track_point_ahead(world: &World, x: f64, y: f64, z: f64, ahead: f64) -> Option<Vec3d> {
    let track = Track::at(world, x, y, z)?;
    let [a, b] = ends(track.shape);
    let (dx, dz) = ((b.0 - a.0) as f64, (b.2 - a.2) as f64);
    let len = (dx * dx + dz * dz).sqrt();
    let (x, z) = (x + dx / len * ahead, z + dz / len * ahead);
    track_point(world, x, track.base() + track.drop_beyond(x, z) as f64, z)
}

// --- movement ---

fn scale(e: &mut Entity, flat: f64, up: f64) {
    e.motion_x *= flat;
    e.motion_y *= up;
    e.motion_z *= flat;
}

fn flat_speed(e: &Entity) -> f64 { (e.motion_x * e.motion_x + e.motion_z * e.motion_z).sqrt() }

pub(super) fn tick(e: &mut Entity, world: &mut World) {
    let c = cart_mut(e);
    c.time_since_hit -= (c.time_since_hit > 0) as i32;
    c.damage -= (c.damage > 0) as i32;
    if world.remote && c.lerp.steps > 0 {
        let mut lerp = c.lerp.clone();
        follow_server(e, &mut lerp);
        cart_mut(e).lerp = lerp;
        return;
    }
    (e.prev_x, e.prev_y, e.prev_z) = (e.x, e.y, e.z);
    e.motion_y -= 0.04f32 as f64;
    let burning = match Track::at(world, e.x, e.y, e.z) {
        Some(track) => ride(e, world, &track),
        None => { roll_free(e, world); false }
    };
    face_travel(e);
    for id in world.entities_in_aabb(&e.aabb.expand(0.2f32 as f64, 0.0, 0.2f32 as f64)) {
        if id == e.id || Some(id) == e.rider { continue; }
        if !world.entity(id).is_some_and(|o| matches!(o.kind, EntityKind::Minecart(_))) { continue; }
        world.with_entity(id, |other, world| collide(other, world, e));
    }
    if e.rider.and_then(|r| world.entity(r)).is_some_and(|r| r.dead) { e.rider = None; }
    if burning && e.rand.next_i32_bound(4) == 0 {
        let c = cart_mut(e);
        c.fuel -= 1;
        if c.fuel < 0 { (c.push_x, c.push_z) = (0.0, 0.0); }
        world.spawn_particle("largesmoke", e.x, e.y + 0.8, e.z, 0.0, 0.0, 0.0);
    }
}

/// Off the rails: slide with strong ground friction.
fn roll_free(e: &mut Entity, world: &mut World) {
    e.motion_x = e.motion_x.clamp(-MAX_SPEED, MAX_SPEED);
    e.motion_z = e.motion_z.clamp(-MAX_SPEED, MAX_SPEED);
    if e.on_ground { scale(e, 0.5, 0.5); }
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    if !e.on_ground { scale(e, 0.95f32 as f64, 0.95f32 as f64); }
}

/// One tick on the rails. Returns whether a furnace is burning.
fn ride(e: &mut Entity, world: &mut World, track: &Track) -> bool {
    let before = track_point(world, e.x, e.y, e.z);
    let powered = track.id == POWERED_RAIL && track.meta & 8 != 0;
    let braking = track.id == POWERED_RAIL && !powered;
    e.y = track.base();
    // Gravity along the slope.
    let pull = 0.0078125;
    match track.shape {
        2 => e.motion_x -= pull,
        3 => e.motion_x += pull,
        4 => e.motion_z += pull,
        5 => e.motion_z -= pull,
        _ => {}
    }
    align(e, track.shape);
    if braking {
        if flat_speed(e) < 0.03 { scale(e, 0.0, 0.0); } else { scale(e, 0.5, 0.0); }
    }
    let (from, along, t) = track.project(e.x, e.z);
    let (x, z) = (from.x + along.x * t, from.z + along.z * t);
    e.set_position(x, e.y + e.y_offset as f64, z);

    let load = if e.rider.is_some() { 0.75 } else { 1.0 };
    let step = |v: f64| (v * load).clamp(-MAX_SPEED, MAX_SPEED);
    e.move_entity(world, step(e.motion_x), 0.0, step(e.motion_z));
    let drop = track.drop_beyond(e.x, e.z);
    if drop != 0 { e.set_position(e.x, e.y + drop as f64, e.z); }

    let burning = drag_and_thrust(e);
    if let (Some(before), Some(after)) = (before, track_point(world, e.x, e.y, e.z)) {
        // Height lost becomes speed.
        let gain = (before.y - after.y) * 0.05;
        let speed = flat_speed(e);
        if speed > 0.0 {
            e.motion_x = e.motion_x / speed * (speed + gain);
            e.motion_z = e.motion_z / speed * (speed + gain);
        }
        e.set_position(e.x, after.y, e.z);
    }
    let (dx, dz) = (floor(e.x) - track.x, floor(e.z) - track.z);
    if dx != 0 || dz != 0 {
        let speed = flat_speed(e);
        (e.motion_x, e.motion_z) = (speed * dx as f64, speed * dz as f64);
    }
    steer_furnace(e);
    if powered { boost(e, world, track); }
    burning
}

/// Turn the horizontal motion into the direction of the rail, keeping its size.
fn align(e: &mut Entity, shape: u8) {
    let [a, b] = ends(shape);
    let (mut dx, mut dz) = ((b.0 - a.0) as f64, (b.2 - a.2) as f64);
    let len = (dx * dx + dz * dz).sqrt();
    if e.motion_x * dx + e.motion_z * dz < 0.0 { (dx, dz) = (-dx, -dz); }
    let speed = flat_speed(e);
    e.motion_x = speed * dx / len;
    e.motion_z = speed * dz / len;
}

fn drag_and_thrust(e: &mut Entity) -> bool {
    if e.rider.is_some() { scale(e, 0.997f32 as f64, 0.0); return false; }
    let mut burning = false;
    let c = cart_mut(e);
    if c.cart_type == FURNACE_CART {
        let strength = sqrt_d(c.push_x * c.push_x + c.push_z * c.push_z) as f64;
        burning = strength > 0.01;
        if burning {
            c.push_x /= strength;
            c.push_z /= strength;
            let (x, z) = (c.push_x, c.push_z);
            scale(e, 0.8f32 as f64, 0.0);
            e.motion_x += x * 0.04;
            e.motion_z += z * 0.04;
        } else {
            scale(e, 0.9f32 as f64, 0.0);
        }
    }
    scale(e, 0.96f32 as f64, 0.0);
    burning
}

/// The furnace keeps pushing the way the cart rolls, and gives up when it rolls backwards.
fn steer_furnace(e: &mut Entity) {
    let (mx, mz) = (e.motion_x, e.motion_z);
    let c = cart_mut(e);
    if c.cart_type != FURNACE_CART { return; }
    let strength = sqrt_d(c.push_x * c.push_x + c.push_z * c.push_z) as f64;
    if strength > 0.01 && mx * mx + mz * mz > 0.001 {
        c.push_x /= strength;
        c.push_z /= strength;
        (c.push_x, c.push_z) = if c.push_x * mx + c.push_z * mz < 0.0 { (0.0, 0.0) } else { (mx, mz) };
    }
}

/// Powered rail: faster if moving, or a kick away from a solid block at the end of the line.
fn boost(e: &mut Entity, world: &World, track: &Track) {
    let speed = flat_speed(e);
    if speed > 0.01 {
        e.motion_x += e.motion_x / speed * 0.06;
        e.motion_z += e.motion_z / speed * 0.06;
        return;
    }
    let wall = |dx: i32, dz: i32| is_normal_cube(world, track.x + dx, track.y, track.z + dz);
    match track.shape {
        1 if wall(-1, 0) => e.motion_x = 0.02,
        1 if wall(1, 0) => e.motion_x = -0.02,
        0 if wall(0, -1) => e.motion_z = 0.02,
        0 if wall(0, 1) => e.motion_z = -0.02,
        _ => {}
    }
}

/// Face against the direction of travel, flipping instead of turning around.
fn face_travel(e: &mut Entity) {
    e.pitch = 0.0;
    let (dx, dz) = (e.prev_x - e.x, e.prev_z - e.z);
    let reversed = cart_mut(e).flipped;
    if dx * dx + dz * dz > 0.001 {
        e.yaw = (atan2(dz, dx) * 180.0 / std::f64::consts::PI) as f32;
        if reversed { e.yaw += 180.0; }
    }
    let mut turn = (e.yaw - e.prev_yaw) as f64;
    while turn >= 180.0 { turn -= 360.0; }
    while turn < -180.0 { turn += 360.0; }
    if !(-170.0..170.0).contains(&turn) {
        e.yaw += 180.0;
        cart_mut(e).flipped = !reversed;
    }
    e.set_rotation(e.yaw, e.pitch);
}

// --- collisions ---

/// `other` pushes against this cart. An empty rolling cart scoops up a mob instead.
pub fn collide(cart: &mut Entity, world: &World, other: &mut Entity) {
    if world.remote || cart.rider == Some(other.id) { return; }
    let rolling = cart.motion_x * cart.motion_x + cart.motion_z * cart.motion_z > 0.01;
    if rolling && other.kind.is_mob() && cart_mut(cart).cart_type == EMPTY_CART && cart.rider.is_none() && other.vehicle.is_none() {
        cart.rider = Some(other.id);
        other.vehicle = Some(cart.id);
        (other.ride_yaw, other.ride_pitch) = (0.0, 0.0);
    }
    let (gap_x, gap_z) = (other.x - cart.x, other.z - cart.z);
    let far_sq = gap_x * gap_x + gap_z * gap_z;
    if far_sq < 1.0E-4f32 as f64 || far_sq.is_nan() { return; }
    let far = sqrt_d(far_sq) as f64;
    let near = (1.0 / far).min(1.0);
    let push = |gap: f64| gap / far * near * 0.1f32 as f64 * (1.0 - cart.push_resistance) as f64 * 0.5;
    let (px, pz) = (push(gap_x), push(gap_z));
    if !matches!(other.kind, EntityKind::Minecart(_)) {
        cart.behavior().add_velocity(cart, -px, 0.0, -pz);
        other.behavior().add_velocity(other, px / 4.0, 0.0, pz / 4.0);
        return;
    }
    // Beta mixes the other cart's motion with its previous x here. Far from the origin this makes
    // carts ignore each other, which players know as carts passing through one another.
    let odd = gap_x * other.motion_z + gap_z * other.prev_x;
    if odd * odd > 5.0 { return; }
    let damp = |e: &mut Entity, by: f32| { e.motion_x *= by as f64; e.motion_z *= by as f64; };
    let (sum_x, sum_z) = (other.motion_x + cart.motion_x, other.motion_z + cart.motion_z);
    match (is_furnace(other), is_furnace(cart)) {
        (true, false) => {
            damp(cart, 0.2);
            cart.behavior().add_velocity(cart, other.motion_x - px, 0.0, other.motion_z - pz);
            damp(other, 0.7);
        }
        (false, true) => {
            damp(other, 0.2);
            other.behavior().add_velocity(other, cart.motion_x + px, 0.0, cart.motion_z + pz);
            damp(cart, 0.7);
        }
        _ => {
            damp(cart, 0.2);
            cart.behavior().add_velocity(cart, sum_x / 2.0 - px, 0.0, sum_z / 2.0 - pz);
            damp(other, 0.2);
            other.behavior().add_velocity(other, sum_x / 2.0 + px, 0.0, sum_z / 2.0 + pz);
        }
    }
}
