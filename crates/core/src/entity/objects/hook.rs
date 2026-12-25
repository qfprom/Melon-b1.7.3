//! The fishing hook.

use super::projectile::{launch, lodged, scan, turn_to_motion, Hit};
use super::{dropped_item, follow_server, new_entity, strike, submerged};
use crate::entity::{floor, Entity, EntityKind, FishingHookData, ProjectileData};
use crate::item::ItemStack;
use crate::math_helper::sqrt_d;
use crate::world::World;
use crate::Vec3d;

const RAW_FISH: i16 = 349;
const FISHING_ROD: i16 = 346;

/// A hook thrown by `angler`. The caller remembers its ID as the player's hook once it is spawned.
pub fn cast_hook(angler: &Entity) -> Entity {
    let mut e = new_entity(EntityKind::FishingHook(FishingHookData {
        projectile: ProjectileData { shooter: Some(angler.id), ..Default::default() }, ..Default::default()
    }), 0.25, 0.25);
    launch(&mut e, angler, angler.y + 1.62 - angler.y_offset as f64, 0.4);
    e
}

/// Client side: a hook the server knows about, thrown by nobody in particular.
pub fn reported_hook(x: f64, y: f64, z: f64) -> Entity {
    let mut e = new_entity(EntityKind::FishingHook(FishingHookData::default()), 0.25, 0.25);
    e.set_position(x, y, z);
    e
}

fn hook_mut(e: &mut Entity) -> &mut FishingHookData {
    match &mut e.kind { EntityKind::FishingHook(h) => h, _ => unreachable!("hook tick on another kind") }
}

pub(super) fn tick(e: &mut Entity, world: &mut World) {
    let held = fly(e, world);
    let line = line(e, world);
    let Some(angler) = hook_mut(e).projectile.shooter.and_then(|id| world.player_or_departed_mut(id)) else { return };
    if angler.fishing_hook != Some(e.id) { return; }
    if held { angler.line = line } else { angler.fishing_hook = None }
}

/// One tick of the hook itself. False when the angler let go of it: he died, put the rod away or left.
fn fly(e: &mut Entity, world: &mut World) -> bool {
    e.base_tick(world);
    let mut lerp = std::mem::take(&mut hook_mut(e).lerp);
    let moved = follow_server(e, &mut lerp);
    hook_mut(e).lerp = lerp;
    if moved { return true; }
    let angler_id = hook_mut(e).projectile.shooter;
    if !world.remote {
        let angler = angler_id.and_then(|id| world.entity(id));
        let near = |p: &Entity| {
            let (dx, dy, dz) = (e.x - p.x, e.y - p.y, e.z - p.z);
            dx * dx + dy * dy + dz * dz <= 1024.0
        };
        if !angler.is_some_and(|p| p.is_alive() && p.behavior().held_item(p).is_some_and(|s| s.id == FISHING_ROD) && near(p)) { e.remove(world); return false; }
        if let Some(id) = hook_mut(e).hooked {
            match world.entity(id).filter(|c| !c.dead) {
                Some(c) => {
                    (e.x, e.y, e.z) = (c.x, c.aabb.min_y + c.height as f64 * 0.8, c.z);
                    return true;
                }
                None => hook_mut(e).hooked = None,
            }
        }
    }
    if lodged(e, world) { return true; }
    let grace = hook_mut(e).projectile.ticks_in_air < 5;
    match scan(e, world, angler_id, grace, false) {
        Some(Hit::Entity(id)) => {
            if strike(world, id, angler_id, 0) { hook_mut(e).hooked = Some(id); }
        }
        // Which block it was is not remembered, so the hook stays put even if that block goes away.
        Some(Hit::Block(_)) => hook_mut(e).projectile.in_ground = true,
        None => {}
    }
    if hook_mut(e).projectile.in_ground { return true; }
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    turn_to_motion(e);
    let mut drag = if e.on_ground || e.collided_horizontally { 0.5 } else { 0.92f32 };
    let depth = submerged(e, world, |y| y + 0.125);
    if depth > 0.0 { wait_for_bite(e, world); }
    if hook_mut(e).ticks_catchable > 0 {
        let tug = e.rand.next_f32() * e.rand.next_f32() * e.rand.next_f32();
        e.motion_y -= tug as f64 * 0.2;
    }
    e.motion_y += 0.04f32 as f64 * (depth * 2.0 - 1.0);
    if depth > 0.0 {
        drag = (drag as f64 * 0.9) as f32;
        e.motion_y *= 0.8;
    }
    e.motion_x *= drag as f64;
    e.motion_y *= drag as f64;
    e.motion_z *= drag as f64;
    e.set_position(e.x, e.y, e.z);
    true
}

/// One tick in the water: 1 chance in 500 for a bite, 1 in 300 when rain falls on the spot.
fn wait_for_bite(e: &mut Entity, world: &mut World) {
    if hook_mut(e).ticks_catchable > 0 { hook_mut(e).ticks_catchable -= 1; return; }
    let odds = if world.is_rained_on(floor(e.x), floor(e.y) + 1, floor(e.z)) { 300 } else { 500 };
    if e.rand.next_i32_bound(odds) != 0 { return; }
    hook_mut(e).ticks_catchable = e.rand.next_i32_bound(30) + 10;
    e.motion_y -= 0.2f32 as f64;
    let pitch = 1.0 + (e.rand.next_f32() - e.rand.next_f32()) * 0.4;
    world.play_sound(e.x, e.y - e.y_offset as f64, e.z, "random.splash", 0.25, pitch);
    splash(e, world);
}

/// Bubbles and drops where a bite pulls the hook under.
fn splash(e: &mut Entity, world: &mut World) {
    let y = (floor(e.aabb.min_y) as f32 + 1.0) as f64;
    let drops = (1.0 + e.width * 20.0).ceil() as i32;
    for name in ["bubble", "splash"] {
        for _ in 0..drops {
            let mut off = || ((e.rand.next_f32() * 2.0 - 1.0) * e.width) as f64;
            let (x, z) = (e.x + off(), e.z + off());
            let sink = if name == "bubble" { (e.rand.next_f32() * 0.2) as f64 } else { 0.0 };
            world.spawn_particle(name, x, y, z, e.motion_x, e.motion_y - sink, e.motion_z);
        }
    }
}

/// What came out of reeling in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reeled {
    /// Wear on the rod.
    pub wear: i32,
    /// A fish was caught (for the statistics page).
    pub fish: bool,
}

/// The far end of a line. The angler keeps it too, because a line stays out when its hook is gone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Line {
    dimension: i32,
    at: Vec3d,
    hooked: Option<i32>,
    pub yields: Reeled,
}

fn line(e: &mut Entity, world: &World) -> Line {
    let (dimension, at, h) = (world.dimension, Vec3d::new(e.x, e.y, e.z), hook_mut(e));
    let fish = h.hooked.is_none() && h.ticks_catchable > 0;
    let wear = if h.projectile.in_ground { 2 } else if h.hooked.is_some() { 3 } else { fish as i32 };
    Line { dimension, at, hooked: h.hooked, yields: Reeled { wear, fish } }
}

/// Pull the hook back in. The caller forgets the player's hook.
pub fn reel_in(e: &mut Entity, world: &mut World) -> Reeled {
    let line = line(e, world);
    if let Some(angler) = hook_mut(e).projectile.shooter { wind_in(world, angler, &line); }
    e.remove(world);
    line.yields
}

/// Drags a hooked entity along, or throws the biting fish to the angler. In another dimension nobody sees it.
pub fn wind_in(world: &mut World, angler: i32, line: &Line) {
    let Some(angler) = world.entity(angler).filter(|_| line.dimension == world.dimension) else { return };
    let (dx, dy, dz) = (angler.x - line.at.x, angler.y - line.at.y, angler.z - line.at.z);
    let far = sqrt_d(dx * dx + dy * dy + dz * dz) as f64;
    let pull = (dx * 0.1, dy * 0.1 + sqrt_d(far) as f64 * 0.08, dz * 0.1);
    if let Some(id) = line.hooked {
        if let Some(c) = world.entity_mut(id) { c.behavior().add_velocity(c, pull.0, pull.1, pull.2); }
    } else if line.yields.fish {
        let mut fish = dropped_item(line.at.x, line.at.y, line.at.z, ItemStack::new(RAW_FISH, 1, 0));
        (fish.motion_x, fish.motion_y, fish.motion_z) = pull;
        world.spawn_entity(fish);
    }
}
