//! Ghasts drift between random points and spit fireballs.

use super::super::{closest_player, living, Behavior, Entity, EntityKind, FireballData, ProjectileData};
use super::hostile::voice;
use super::{data, peek};
use crate::math_helper::{cos, sin, sqrt};
use crate::world::World;

const GUNPOWDER: i32 = 289;
const PI: f32 = std::f32::consts::PI;

fn yaw_along(dx: f64, dz: f64) -> f32 { -(dx.atan2(dz) as f32) * 180.0 / PI }

/// Could the whole body slide this far without touching a block?
fn course_is_clear(e: &Entity, world: &World, to: (f64, f64, f64), distance: f64) -> bool {
    let step = ((to.0 - e.x) / distance, (to.1 - e.y) / distance, (to.2 - e.z) / distance);
    let mut body = e.aabb;
    let mut i = 1;
    while (i as f64) < distance {
        body = body.offset(step.0, step.1, step.2);
        if !world.collision_boxes(&body).is_empty() { return false; }
        i += 1;
    }
    true
}

/// SWARM-STUB: agent 7 owns fireballs.
fn fireball(e: &Entity, dx: f64, dy: f64, dz: f64) -> Entity {
    let mut f = Entity::new(EntityKind::None);
    f.set_size(1.0, 1.0);
    f.place(e.x, e.y, e.z, e.yaw, e.pitch);
    let mut off = |d: f64| d + f.rand.next_gaussian() * 0.4;
    let (dx, dy, dz) = (off(dx), off(dy), off(dz));
    let len = sqrt(dx * dx + dy * dy + dz * dz) as f64;
    let projectile = ProjectileData { shooter: Some(e.id), ..Default::default() };
    f.kind = EntityKind::Fireball(FireballData { projectile, accel_x: dx / len * 0.1, accel_y: dy / len * 0.1, accel_z: dz / len * 0.1 });
    let radians = PI / 180.0;
    let flat = -cos(-e.pitch * radians);
    f.x = e.x + (sin(-e.yaw * radians - PI) * flat) as f64 * 4.0;
    f.y = e.y + (e.height / 2.0) as f64 + 0.5;
    f.z = e.z + (cos(-e.yaw * radians - PI) * flat) as f64 * 4.0;
    f
}

pub struct Ghast;
impl Behavior for Ghast {
    voice!(Some("mob.ghast.moan"), "mob.ghast.scream", "mob.ghast.death");
    fn volume(&self) -> f32 { 10.0 }
    fn loot(&self, _e: &Entity) -> i32 { GUNPOWDER }
    fn pack_limit(&self) -> i32 { 1 }
    fn land(&self, _e: &mut Entity, _world: &mut World, _distance: f32) {}
    fn on_ladder(&self, _e: &Entity, _world: &World) -> bool { false }
    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool {
        e.rand.next_i32_bound(20) == 0 && living::has_room(e, world) && world.difficulty > 0
    }

    /// Weightless movement.
    fn travel(&self, e: &mut Entity, world: &mut World) {
        let (strafe, forward) = (e.living.strafe, e.living.forward);
        let liquid = if e.in_water { Some(0.8f32 as f64) } else if e.in_lava(world) { Some(0.5) } else { None };
        let drag = liquid.unwrap_or_else(|| living::ground_drag(e, world) as f64);
        let push = if liquid.is_none() && e.on_ground {
            let f = drag as f32;
            0.1 * (0.16277136 / (f * f * f))
        } else {
            0.02
        };
        e.accelerate(strafe, forward, push);
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
        e.motion_x *= drag;
        e.motion_y *= drag;
        e.motion_z *= drag;
        living::swing_limbs(e);
    }

    fn act(&self, e: &mut Entity, world: &mut World) {
        if !world.remote && world.difficulty == 0 { e.remove(world); }
        living::check_despawn(e, world);
        self.drift(e, world);
        self.pick_target(e, world);
        self.aim(e, world);
        let g = data!(e, Ghast);
        if !world.remote { g.charging = g.attack_counter > 10; }
    }
}

impl Ghast {
    fn drift(&self, e: &mut Entity, world: &World) {
        let g = data!(e, Ghast);
        g.prev_attack_counter = g.attack_counter;
        let (dx, dy, dz) = (g.way_x - e.x, g.way_y - e.y, g.way_z - e.z);
        let distance = sqrt(dx * dx + dy * dy + dz * dz) as f64;
        if !(1.0..=60.0).contains(&distance) {
            let mut near = |at: f64| at + ((e.rand.next_f32() * 2.0 - 1.0) * 16.0) as f64;
            (g.way_x, g.way_y, g.way_z) = (near(e.x), near(e.y), near(e.z));
        }
        let rest = g.course_cooldown;
        g.course_cooldown -= 1;
        if rest > 0 { return; }
        g.course_cooldown += e.rand.next_i32_bound(5) + 2;
        let way = (g.way_x, g.way_y, g.way_z);
        if course_is_clear(e, world, way, distance) {
            e.motion_x += dx / distance * 0.1;
            e.motion_y += dy / distance * 0.1;
            e.motion_z += dz / distance * 0.1;
        } else {
            let here = (e.x, e.y, e.z);
            let g = data!(e, Ghast);
            (g.way_x, g.way_y, g.way_z) = here;
        }
    }

    fn pick_target(&self, e: &mut Entity, world: &World) {
        let (x, y, z) = (e.x, e.y, e.z);
        let g = data!(e, Ghast);
        if g.target.is_some_and(|t| world.entity(t).is_none_or(|t| t.dead)) { g.target = None; }
        if g.target.is_some() {
            g.aggro_cooldown -= 1;
            if g.aggro_cooldown >= 0 { return; }
        }
        g.target = closest_player(world, x, y, z, 100.0).map(|p| p.id);
        if g.target.is_some() { g.aggro_cooldown = 20; }
    }

    fn aim(&self, e: &mut Entity, world: &mut World) {
        let target = peek!(e, Ghast).target.and_then(|t| world.entity(t)).filter(|t| t.distance_sq(e.x, e.y, e.z) < 4096.0);
        let mut charging = false;
        if let Some(t) = target {
            let (dx, dz) = (t.x - e.x, t.z - e.z);
            let dy = t.aabb.min_y + (t.height / 2.0) as f64 - (e.y + (e.height / 2.0) as f64);
            let visible = living::can_see(e, world, t);
            e.yaw = yaw_along(dx, dz);
            if visible {
                charging = true;
                if peek!(e, Ghast).attack_counter == 10 { living::say(e, world, "mob.ghast.charge", 10.0, 1.0); }
                data!(e, Ghast).attack_counter += 1;
                if peek!(e, Ghast).attack_counter == 20 {
                    living::say(e, world, "mob.ghast.fireball", 10.0, 1.0);
                    world.spawn_entity(fireball(e, dx, dy, dz));
                    data!(e, Ghast).attack_counter = -40;
                }
            }
        } else {
            e.yaw = yaw_along(e.motion_x, e.motion_z);
        }
        e.living.body_yaw = e.yaw;
        let g = data!(e, Ghast);
        if !charging && g.attack_counter > 0 { g.attack_counter -= 1; }
    }
}
