//! Squid pump themselves through the water and flop about on land.

use super::super::{any_block, is_occupied, is_water, living, wade, Behavior, Entity};
use super::{data, peek};
use crate::math_helper::{atan2, cos, sin, sqrt_d as sqrt};
use crate::physics::Aabb;
use crate::world::World;

const INK_SAC: i32 = 351;
const PI: f32 = std::f32::consts::PI;

pub(super) fn roll(e: &mut Entity) { data!(e, Squid).phase_speed = beat(e); }

/// How fast the tentacles go through one stroke.
fn beat(e: &mut Entity) -> f32 { 1.0 / (e.rand.next_f32() + 1.0) * 0.2 }

/// Water this close below the middle still carries a squid.
fn reach(e: &Entity) -> Aabb { e.aabb.expand(0.0, -0.6f32 as f64, 0.0) }

pub struct Squid;
impl Behavior for Squid {
    fn hurt_sound(&self) -> Option<&'static str> { None }
    fn death_sound(&self) -> Option<&'static str> { None }
    fn volume(&self) -> f32 { 0.4 }
    fn talk_interval(&self) -> i32 { 120 }
    fn breathes_water(&self) -> bool { true }
    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { !is_occupied(world, &e.aabb) }
    fn in_water(&self, e: &Entity, world: &World) -> bool {
        any_block(world, &reach(e), |id, _, _| is_water(id))
    }
    fn travel(&self, e: &mut Entity, world: &mut World) {
        wade(world, &reach(e), e);
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    }
    fn drop_loot(&self, e: &mut Entity, world: &mut World) {
        for _ in 0..e.rand.next_i32_bound(3) + 1 { e.drop_item(world, INK_SAC, 1, 0, 0.0); }
    }

    /// Choose a direction to swim in.
    fn act(&self, e: &mut Entity, world: &mut World) {
        let s = peek!(e, Squid);
        let still = s.swim_x == 0.0 && s.swim_y == 0.0 && s.swim_z == 0.0;
        if e.rand.next_i32_bound(50) == 0 || !e.in_water || still {
            let around = e.rand.next_f32() * PI * 2.0;
            let up = -0.1 + e.rand.next_f32() * 0.2;
            let s = data!(e, Squid);
            (s.swim_x, s.swim_y, s.swim_z) = (cos(around) * 0.2, up, sin(around) * 0.2);
        }
        living::check_despawn(e, world);
    }

    fn update(&self, e: &mut Entity, world: &mut World) {
        living::update(e, world);
        // Looking for water lets the current push a second time in the tick. It shows on a client, where the
        // stroke does not replace the motion.
        let wet = wade(world, &reach(e), e);
        let s = data!(e, Squid);
        (s.prev_pitch, s.prev_roll, s.prev_phase, s.prev_tentacle) = (s.pitch, s.roll, s.phase, s.tentacle);
        s.phase += s.phase_speed;
        if s.phase > PI * 2.0 {
            s.phase -= PI * 2.0;
            if e.rand.next_i32_bound(10) == 0 {
                let speed = beat(e);
                data!(e, Squid).phase_speed = speed;
            }
        }
        let s = data!(e, Squid);
        if !wet {
            s.tentacle = sin(s.phase).abs() * PI * 0.25;
            s.pitch = (s.pitch as f64 + (-90.0 - s.pitch) as f64 * 0.02) as f32;
            if !world.remote { (e.motion_x, e.motion_y, e.motion_z) = (0.0, (e.motion_y - 0.08) * 0.98f32 as f64, 0.0); }
            return;
        }
        if s.phase < PI {
            // The stroke: a push near its end.
            let part = s.phase / PI;
            s.tentacle = sin(part * part * PI) * PI * 0.25;
            if part > 0.75 { (s.thrust, s.turn_speed) = (1.0, 1.0); } else { s.turn_speed *= 0.8; }
        } else {
            s.tentacle = 0.0;
            s.thrust *= 0.9;
            s.turn_speed *= 0.99;
        }
        if !world.remote {
            (e.motion_x, e.motion_y, e.motion_z) = ((s.swim_x * s.thrust) as f64, (s.swim_y * s.thrust) as f64, (s.swim_z * s.thrust) as f64);
        }
        let flat = sqrt(e.motion_x * e.motion_x + e.motion_z * e.motion_z) as f64;
        e.living.body_yaw += (-(atan2(e.motion_x, e.motion_z) as f32) * 180.0 / PI - e.living.body_yaw) * 0.1;
        e.yaw = e.living.body_yaw;
        s.roll += PI * s.turn_speed * 1.5;
        s.pitch += (-(atan2(flat, e.motion_y) as f32) * 180.0 / PI - s.pitch) * 0.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    #[test]
    fn a_current_pushes_twice_on_a_client() {
        let mut world = World::new();
        for x in -1..=1 { for z in -1..=1 { world.put_chunk(Chunk::new(x, z)); } }
        world.remote = true;
        for x in 0..8 { for z in 3..8 { for y in 59..63 { world.set_block_raw(x, y, z, 8, x.min(7) as u8); } } }
        let mut squid = super::super::new_by_name("Squid").unwrap();
        squid.place(4.5, 60.1, 5.5, 0.0, 0.0);
        let (mut once, mut real) = (squid.clone(), squid);
        living::update(&mut once, &mut world);
        Squid.update(&mut real, &mut world);
        assert!(once.motion_x > 0.0 && real.motion_x > once.motion_x, "{} then {}", once.motion_x, real.motion_x);
    }
}
