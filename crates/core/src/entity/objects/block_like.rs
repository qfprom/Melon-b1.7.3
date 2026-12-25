//! Blocks that left the grid: primed TNT and falling sand or gravel.

use super::{centered, drop_item};
use crate::entity::{floor, unseeded, Entity, EntityKind, FallingSandData, PrimedTntData};
use crate::math_helper::{cos, sin};
use crate::world::World;

/// Ticks from lighting TNT to the explosion.
pub const FUSE: i32 = 80;

/// TNT that was just lit at (x,y,z), hopping a little in a random direction.
pub fn primed_tnt(x: f64, y: f64, z: f64) -> Entity {
    use std::f32::consts::PI;
    let mut e = still_tnt(x, y, z, FUSE);
    // Beta turns the angle into radians twice, so the hop always points nearly the same way.
    let angle = (unseeded::math_random() * PI as f64 * 2.0) as f32 * PI / 180.0;
    e.motion_x = (-sin(angle) * 0.02) as f64;
    e.motion_y = 0.2f32 as f64;
    e.motion_z = (-cos(angle) * 0.02) as f64;
    e
}

/// Lit TNT without the hop, as from a save. It must not draw a direction: that would shift every later unseeded number.
pub(super) fn still_tnt(x: f64, y: f64, z: f64, fuse: i32) -> Entity {
    centered(EntityKind::PrimedTnt(PrimedTntData { fuse }), 0.98, 0.98, x, y, z)
}

pub fn falling_block(x: f64, y: f64, z: f64, block: u8) -> Entity {
    centered(EntityKind::FallingSand(FallingSandData { block_id: block, fall_time: 0 }), 0.98, 0.98, x, y, z)
}

/// Gravity, movement and drag shared by both.
fn fall(e: &mut Entity, world: &mut World) {
    (e.prev_x, e.prev_y, e.prev_z) = (e.x, e.y, e.z);
    e.motion_y -= 0.04f32 as f64;
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    let drag = 0.98f32 as f64;
    e.motion_x *= drag;
    e.motion_y *= drag;
    e.motion_z *= drag;
}

fn bounce(e: &mut Entity) {
    e.motion_x *= 0.7f32 as f64;
    e.motion_z *= 0.7f32 as f64;
    e.motion_y *= -0.5;
}

pub(super) fn tick_tnt(e: &mut Entity, world: &mut World) {
    fall(e, world);
    if e.on_ground { bounce(e); }
    let EntityKind::PrimedTnt(tnt) = &mut e.kind else { return };
    let left = tnt.fuse;
    tnt.fuse -= 1;
    if left > 0 {
        world.spawn_particle("smoke", e.x, e.y + 0.5, e.z, 0.0, 0.0, 0.0);
        return;
    }
    e.remove(world);
    if !world.remote { crate::explosion::explode(world, None, e.x, e.y, e.z, 4.0, false); }
}

/// Can sand fall into this block?
pub fn falls_through(world: &World, x: i32, y: i32, z: i32) -> bool {
    matches!(world.block_id(x, y, z), 0 | 8 | 9 | 10 | 11 | 51)
}

/// May a landing block replace what is here?
fn gives_way(id: u8) -> bool { matches!(id, 0 | 8 | 9 | 10 | 11 | 51 | 78) }

pub(super) fn tick_falling(e: &mut Entity, world: &mut World) {
    let EntityKind::FallingSand(sand) = &mut e.kind else { return };
    if sand.block_id == 0 { e.remove(world); return; }
    sand.fall_time += 1;
    let (block, ticks) = (sand.block_id, sand.fall_time);
    fall(e, world);
    let (x, y, z) = (floor(e.x), floor(e.y), floor(e.z));
    // The first tick takes the block it came from out of the world.
    if world.block_id(x, y, z) == block { world.set_block_id_notify(x, y, z, 0); }
    if e.on_ground {
        bounce(e);
        e.remove(world);
        let lands = gives_way(world.block_id(x, y, z)) && !falls_through(world, x, y - 1, z) && world.set_block_id_notify(x, y, z, block);
        if !lands && !world.remote { drop_item(e, world, block as i16); }
    } else if ticks > 100 && !world.remote {
        drop_item(e, world, block as i16);
        e.remove(world);
    }
}
