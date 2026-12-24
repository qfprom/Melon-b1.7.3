//! Dropped items.

use super::new_entity;
use crate::entity::{floor, unseeded, Entity, EntityKind, ItemData};
use crate::item::ItemStack;
use crate::world::World;

/// A stack dropped at (x,y,z), hopping up with a small random drift.
pub fn dropped_item(x: f64, y: f64, z: f64, stack: ItemStack) -> Entity {
    let mut e = still_item(x, y, z, stack);
    e.yaw = (unseeded::math_random() * 360.0) as f32;
    let drift = || (unseeded::math_random() * 0.2f32 as f64 - 0.1f32 as f64) as f32 as f64;
    e.motion_x = drift();
    e.motion_y = 0.2f32 as f64;
    e.motion_z = drift();
    e
}

/// An item without the hop, as one from a save starts out.
pub(super) fn still_item(x: f64, y: f64, z: f64, stack: ItemStack) -> Entity {
    let hover_start = (unseeded::math_random() * std::f64::consts::PI * 2.0) as f32;
    let mut e = new_entity(EntityKind::Item(ItemData { hover_start, ..ItemData::new(stack) }), 0.25, 0.25);
    e.y_offset = e.height / 2.0;
    e.set_position(x, y, z);
    e
}

pub(super) fn tick(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    let EntityKind::Item(item) = &mut e.kind else { return };
    if item.pickup_delay > 0 { item.pickup_delay -= 1; }
    (e.prev_x, e.prev_y, e.prev_z) = (e.x, e.y, e.z);
    e.motion_y -= 0.04f32 as f64;
    if matches!(world.block_id(floor(e.x), floor(e.y), floor(e.z)), 10 | 11) {
        e.motion_y = 0.2f32 as f64;
        e.motion_x = ((e.rand.next_f32() - e.rand.next_f32()) * 0.2) as f64;
        e.motion_z = ((e.rand.next_f32() - e.rand.next_f32()) * 0.2) as f64;
        let pitch = 2.0 + e.rand.next_f32() * 0.4;
        world.play_sound(e.x, e.y - e.y_offset as f64, e.z, "random.fizz", 0.4, pitch);
    }
    e.push_out_of_block(world, e.x, (e.aabb.min_y + e.aabb.max_y) / 2.0, e.z);
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    let mut drag = 0.98f32;
    if e.on_ground {
        // Over nothing (the edge of a block) it slides like on plain ground, up to rounding.
        drag = match world.block_id(floor(e.x), floor(e.aabb.min_y) - 1, floor(e.z)) {
            0 => 0.588_000_06,
            79 => 0.98 * 0.98,
            _ => 0.6 * 0.98,
        };
    }
    e.motion_x *= drag as f64;
    e.motion_y *= 0.98f32 as f64;
    e.motion_z *= drag as f64;
    if e.on_ground { e.motion_y *= -0.5; }
    let EntityKind::Item(item) = &mut e.kind else { return };
    item.age += 1;
    if item.age >= 6000 { e.remove(world); }
}
