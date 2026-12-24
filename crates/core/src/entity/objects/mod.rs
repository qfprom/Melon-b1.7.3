//! Entities that are not alive: dropped items, projectiles, primed blocks, vehicles, paintings
//! and lightning.
//!
//! An [`Entity`] carries position and movement; the data in its [`EntityKind`] carries the rest. While an
//! entity ticks it is out of `World::entities`, so everything here refers to other entities by ID.

use super::{unseeded, Entity, EntityKind, Lerp};
use crate::item::ItemStack;
use crate::world::World;
use crate::Vec3d;

pub mod block_like;
pub mod boat;
pub mod geom;
mod glue;
pub mod hook;
pub mod item;
pub mod minecart;
pub mod painting;
pub mod projectile;
pub mod trig;

pub use block_like::{falling_block, primed_tnt};
pub use boat::boat;
pub use glue::behavior;
pub use hook::{cast_hook, reel_in, Reeled};
pub use item::dropped_item;
pub use minecart::{minecart, CHEST_CART, EMPTY_CART, FURNACE_CART};
pub use painting::{hang_painting, painting_with, Art, ARTS};
pub use projectile::{
    arrow, dispensed, fireball, shoot_arrow, shoot_egg, shoot_fireball, shoot_snowball, thrown_egg, thrown_snowball,
};

/// Take one step towards the place the server reported. Returns false when there was nothing left to do.
fn follow_server(e: &mut Entity, lerp: &mut Lerp) -> bool {
    if lerp.steps <= 0 { return false; }
    let n = lerp.steps as f64;
    let (x, y, z) = (e.x + (lerp.x - e.x) / n, e.y + (lerp.y - e.y) / n, e.z + (lerp.z - e.z) / n);
    let mut turn = lerp.yaw - e.yaw as f64;
    while turn < -180.0 { turn += 360.0; }
    while turn >= 180.0 { turn -= 360.0; }
    e.yaw = (e.yaw as f64 + turn / n) as f32;
    e.pitch = (e.pitch as f64 + (lerp.pitch - e.pitch as f64) / n) as f32;
    lerp.steps -= 1;
    e.set_position(x, y, z);
    e.set_rotation(e.yaw, e.pitch);
    true
}

/// A fresh entity of the given size with its own random.
fn new_entity(kind: EntityKind, width: f32, height: f32) -> Entity {
    let mut e = Entity {
        kind,
        width, height,
        rand: unseeded::new_random(),
        ..Entity::default()
    };
    e.set_position(0.0, 0.0, 0.0);
    e
}

/// Like [`new_entity`], measured from the middle of its height, at (x,y,z) and at rest there.
fn centered(kind: EntityKind, width: f32, height: f32, x: f64, y: f64, z: f64) -> Entity {
    let mut e = new_entity(kind, width, height);
    e.y_offset = height / 2.0;
    e.set_position(x, y, z);
    (e.prev_x, e.prev_y, e.prev_z) = (x, y, z);
    e
}

pub fn tick(e: &mut Entity, world: &mut World) {
    use EntityKind::*;
    match e.kind {
        Item(_) => item::tick(e, world),
        Arrow(_) => projectile::tick_arrow(e, world),
        Snowball(_) | Egg(_) => projectile::tick_thrown(e, world),
        Fireball(_) => projectile::tick_fireball(e, world),
        FishingHook(_) => hook::tick(e, world),
        PrimedTnt(_) => block_like::tick_tnt(e, world),
        FallingSand(_) => block_like::tick_falling(e, world),
        Painting(_) => painting::tick(e, world),
        Boat(_) => boat::tick(e, world),
        Minecart(_) => minecart::tick(e, world),
        // Lightning lives in `World::bolts`; nothing else here is an object.
        _ => {}
    }
}

/// Hurt the object. `attacker` is an entity ID. Returns whether the blow counts as a hit.
pub fn attack(e: &mut Entity, world: &mut World, attacker: Option<i32>, damage: i32) -> bool {
    use EntityKind::*;
    match &mut e.kind {
        Item(i) => {
            i.health -= damage;
            let gone = i.health <= 0;
            e.velocity_changed = true;
            if gone { e.set_dead(world); }
            false
        }
        Boat(_) => boat::attack(e, world, damage),
        Minecart(_) => minecart::attack(e, world, damage),
        Painting(_) => painting::attack(e, world),
        Fireball(_) => projectile::deflect(e, world, attacker),
        _ => { e.velocity_changed = true; false }
    }
}

/// Can fists and projectiles touch it?
pub fn can_be_hit(e: &Entity) -> bool {
    use EntityKind::*;
    match e.kind {
        PrimedTnt(_) | FallingSand(_) | Boat(_) | Minecart(_) => !e.dead,
        Fireball(_) | Painting(_) => true,
        _ => false,
    }
}

/// Boats and carts are shoved by whoever walks into them.
pub fn is_vehicle(e: &Entity) -> bool { matches!(e.kind, EntityKind::Boat(_) | EntityKind::Minecart(_)) }

/// Does moving count as walking (step sounds, trampling)? Beta switched it off for these only.
pub fn makes_steps(e: &Entity) -> bool {
    use EntityKind::*;
    !matches!(e.kind, Item(_) | PrimedTnt(_) | FallingSand(_) | Boat(_) | Minecart(_))
}

/// How far around its box an object can still be targeted by the crosshair.
pub fn target_margin(e: &Entity) -> f32 { if matches!(e.kind, EntityKind::Fireball(_)) { 1.0 } else { 0.1 } }

/// Runs just before the entity is marked dead.
pub fn on_death(e: &mut Entity, world: &mut World) {
    if matches!(e.kind, EntityKind::Minecart(_)) { minecart::spill(e, world); }
}

/// Put `rider` on the seat of `vehicle`.
pub fn seat(vehicle: &Entity, rider: &mut Entity) {
    let above = if is_vehicle(vehicle) { -0.3f32 as f64 } else { vehicle.height as f64 * 0.75 };
    let (dx, dz) = if matches!(vehicle.kind, EntityKind::Boat(_)) { boat::seat_offset(vehicle.yaw) } else { (0.0, 0.0) };
    // Players sit half a block deeper than they stand.
    let sink = if rider.is_player() { rider.y_offset - 0.5 } else { rider.y_offset };
    rider.set_position(vehicle.x + dx, vehicle.y + above + sink as f64, vehicle.z + dz);
}

/// Something tried to push a painting: it falls off.
pub fn shaken(e: &mut Entity, world: &mut World, x: f64, y: f64, z: f64) {
    if !world.remote && x * x + y * y + z * z > 0.0 { painting::fall(e, world); }
}

/// A player walked into the object. `take` offers a stack to the player's inventory: it lowers the
/// count by what fitted and says whether anything did. Returns the number of items picked up.
pub fn touched_by_player(e: &mut Entity, world: &mut World, player: i32, take: &mut dyn FnMut(&mut ItemStack) -> bool) -> i32 {
    if world.remote || e.dead { return 0; }
    let mut one_arrow = ItemStack::new(262, 1, 0);
    let (picked, emptied) = match &mut e.kind {
        EntityKind::Item(i) => {
            let before = i.stack.count;
            if i.pickup_delay != 0 || !take(&mut i.stack) { return 0; }
            (before as i32, i.stack.count <= 0)
        }
        EntityKind::Arrow(a) => {
            if !(a.in_ground && a.from_player && a.shake <= 0 && take(&mut one_arrow)) { return 0; }
            (1, true)
        }
        // Thrown things that stuck (only possible in an edited save) hand back an arrow, as in Beta.
        EntityKind::Snowball(t) | EntityKind::Egg(t) => {
            if !(t.in_ground && t.shooter == Some(player) && t.shake <= 0 && take(&mut one_arrow)) { return 0; }
            (1, true)
        }
        _ => return 0,
    };
    let pitch = ((e.rand.next_f32() - e.rand.next_f32()) * 0.7 + 1.0) * 2.0;
    world.play_sound(e.x, e.y - e.y_offset as f64, e.z, "random.pop", 0.2, pitch);
    if emptied { e.set_dead(world); }
    picked
}

/// What a right click on an object asks the player to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interaction {
    /// Nothing to do with this entity: the click goes on to the held item.
    Pass,
    /// Handled, nothing more to do.
    Done,
    /// Sit down in it (or get up from it).
    Ride,
    /// Open the 27 slots of this chest minecart.
    OpenChest,
    /// One piece of coal was taken as fuel.
    UseCoal,
}

/// Right click with `held` (item ID) by a player standing at `from`.
pub fn interact(e: &mut Entity, world: &World, player: i32, from: Vec3d, held: Option<i16>) -> Interaction {
    const COAL: i16 = 263;
    let taken = e.rider.is_some_and(|r| r != player && world.entity(r).is_some_and(|r| r.is_player()));
    let (dx, dz) = (e.x - from.x, e.z - from.z);
    match &mut e.kind {
        EntityKind::Boat(_) => if taken { Interaction::Done } else { Interaction::Ride },
        EntityKind::Minecart(c) => match c.cart_type {
            EMPTY_CART => if taken { Interaction::Done } else { Interaction::Ride },
            CHEST_CART => Interaction::OpenChest,
            _ => {
                let fed = held == Some(COAL);
                if fed { c.fuel += 1200; }
                (c.push_x, c.push_z) = (dx, dz);
                if fed { Interaction::UseCoal } else { Interaction::Done }
            }
        },
        _ => Interaction::Pass,
    }
}

/// `rider` gets on `vehicle`, or off if it already sits there. Whoever sat there before falls out.
pub fn ride(world: &mut World, rider: i32, vehicle: i32) {
    let Some(r) = world.entity_mut(rider) else { return };
    (r.ride_yaw, r.ride_pitch) = (0.0, 0.0);
    let old = r.vehicle.take();
    if let Some(v) = old.and_then(|v| world.entity_mut(v)) { v.rider = None; }
    if old == Some(vehicle) {
        let Some(v) = world.entity(vehicle) else { return };
        let (x, y, z) = (v.x, v.aabb.min_y + v.height as f64, v.z);
        if let Some(r) = world.entity_mut(rider) { r.place(x, y, z, r.yaw, r.pitch); }
        return;
    }
    let Some(v) = world.entity_mut(vehicle) else { return };
    let before = v.rider.replace(rider);
    if let Some(b) = before.and_then(|b| world.entity_mut(b)) { b.vehicle = None; }
    if let Some(r) = world.entity_mut(rider) { r.vehicle = Some(vehicle); }
}

/// Drop one stack where the entity is, as broken vehicles do.
fn drop_item(e: &Entity, world: &mut World, id: i16) {
    let mut item = dropped_item(e.x, e.y, e.z, ItemStack::new(id, 1, 0));
    if let EntityKind::Item(i) = &mut item.kind { i.pickup_delay = 10; }
    world.spawn_entity(item);
}

/// Share of the box that is under water, counted in fifths of its height.
fn submerged(e: &Entity, world: &World, slices: impl Fn(f64) -> f64) -> f64 {
    let b = e.aabb;
    let level = |n: i32| slices(b.min_y + (b.max_y - b.min_y) * n as f64 / 5.0 - 0.125);
    let mut part = 0.0;
    for i in 0..5 {
        let slice = crate::physics::Aabb::new(b.min_x, level(i), b.min_z, b.max_x, level(i + 1), b.max_z);
        if glue::in_water_level(world, &slice) { part += 1.0 / 5.0; }
    }
    part
}

/// Direction in which the water at a block runs.
pub fn water_flow(world: &World, x: i32, y: i32, z: i32) -> Vec3d {
    crate::block::fluids::flow_vector(world, x, y, z, crate::block::fluids::Fluid::Water)
}

type Motion = (f64, f64, f64);

/// Smoothing state, the last motion the server sent, and by how much the smoothing is stretched.
fn lerp_mut(e: &mut Entity) -> Option<(&mut Lerp, &mut Motion, i32)> {
    match &mut e.kind {
        EntityKind::Boat(b) => Some((&mut b.lerp, &mut b.lerp_motion, 4)),
        EntityKind::Minecart(c) => Some((&mut c.lerp, &mut c.lerp_motion, 2)),
        EntityKind::FishingHook(h) => Some((&mut h.lerp, &mut h.lerp_motion, 0)),
        _ => None,
    }
}

/// Client side: the server says the object is now here; get there in `steps` ticks.
pub fn move_from_server(e: &mut Entity, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, steps: i32) {
    let Some((lerp, motion, extra)) = lerp_mut(e) else {
        e.set_position(x, y, z);
        e.set_rotation(yaw, pitch);
        return;
    };
    *lerp = Lerp { steps: steps + extra, x, y, z, yaw: yaw as f64, pitch: pitch as f64 };
    (e.motion_x, e.motion_y, e.motion_z) = *motion;
}

/// Client side: the server says the object now moves like this.
pub fn motion_from_server(e: &mut Entity, x: f64, y: f64, z: f64) {
    (e.motion_x, e.motion_y, e.motion_z) = (x, y, z);
    if let Some((_, motion, _)) = lerp_mut(e) { *motion = (x, y, z); }
    let flies = matches!(e.kind, EntityKind::Arrow(_) | EntityKind::Snowball(_) | EntityKind::Egg(_));
    if flies && e.prev_pitch == 0.0 && e.prev_yaw == 0.0 { projectile::face_motion(e); }
}

/// Make whoever sits in `vehicle` get up; they end up on top of it.
fn eject_rider(vehicle: &mut Entity, world: &mut World) {
    let Some(rider) = vehicle.rider.take().and_then(|r| world.entity_mut(r)) else { return };
    rider.vehicle = None;
    (rider.ride_yaw, rider.ride_pitch) = (0.0, 0.0);
    let (yaw, pitch) = (rider.yaw, rider.pitch);
    rider.place(vehicle.x, vehicle.aabb.min_y + vehicle.height as f64, vehicle.z, yaw, pitch);
}
