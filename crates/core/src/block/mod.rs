// SWARM-STUB: owned by agent 3 (blocks). Signatures the world calls; bodies are no-ops.
// On merge, take agent 3's version of this file.
use crate::entity::Entity;
use crate::physics::Aabb;
use crate::world::World;

/// Block `id` at (x,y,z): a neighbour changed into (or from) `from`.
pub fn on_neighbor_change(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _from: u8) {}
/// Scheduled or random tick. Random draws come from `world.rand`.
pub fn update_tick(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8) {}
/// Block `id` was just stored at (x,y,z).
pub fn on_placed(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8) {}
/// Block `id` was just replaced at (x,y,z).
pub fn on_removed(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8) {}
/// A lone block action (note block, piston) reached the world.
pub fn on_block_action(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _a: i32, _b: i32) {}
pub fn random_display_tick(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8) {}
pub fn can_place_at(world: &World, x: i32, y: i32, z: i32, id: u8) -> bool {
    // Snow needs a full opaque block below. Light opacity does not tell that: stairs and slabs stop light.
    let below = world.block_id(x, y - 1, z);
    id != 78 || crate::world::tables::blocks_movement(below) && crate::dimension::blocks::is_opaque_cube(below)
}
/// Does this block ask for random ticks?
pub fn ticks_randomly(_id: u8) -> bool { false }

/// Append the world-space collision boxes of the block at (x,y,z) that touch `area`.
///
/// Only the shapes agent 5's movement harness walks over; agent 3's `shape.rs` has them all.
pub fn collision_boxes(world: &World, x: i32, y: i32, z: i32, area: &Aabb, out: &mut Vec<Aabb>) {
    let (id, meta) = (world.block_id(x, y, z), world.block_meta(x, y, z));
    const FULL: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let low = |height| [0.0, 0.0, 0.0, 1.0, height, 1.0];
    const EDGE: f64 = 0.0625;
    let shapes: &[[f64; 6]] = &match id {
        0 | 6 | 8..=11 | 27 | 28 | 30..=32 | 37..=40 | 50 | 51 | 55 | 59 | 63 | 66 | 68..=70 | 72 | 75..=77 | 83 | 90 => return,
        26 => [low(0.5625), FULL],
        44 => [low(0.5), FULL],
        53 | 67 => match meta {
            0 => [[0.0, 0.0, 0.0, 0.5, 0.5, 1.0], [0.5, 0.0, 0.0, 1.0, 1.0, 1.0]],
            1 => [[0.0, 0.0, 0.0, 0.5, 1.0, 1.0], [0.5, 0.0, 0.0, 1.0, 0.5, 1.0]],
            2 => [[0.0, 0.0, 0.0, 1.0, 0.5, 0.5], [0.0, 0.0, 0.5, 1.0, 1.0, 1.0]],
            _ => [[0.0, 0.0, 0.0, 1.0, 1.0, 0.5], [0.0, 0.0, 0.5, 1.0, 0.5, 1.0]],
        },
        65 => [match meta {
            2 => [0.0, 0.0, 0.875, 1.0, 1.0, 1.0],
            3 => [0.0, 0.0, 0.0, 1.0, 1.0, 0.125],
            4 => [0.875, 0.0, 0.0, 1.0, 1.0, 1.0],
            _ => [0.0, 0.0, 0.0, 0.125, 1.0, 1.0],
        }, FULL],
        78 if meta & 7 < 3 => return,
        78 => [low(0.5), FULL],
        81 => [[EDGE, 0.0, EDGE, 1.0 - EDGE, 1.0 - EDGE, 1.0 - EDGE], FULL],
        85 => [low(1.5), FULL],
        88 => [low(0.875), FULL],
        93 | 94 => [low(0.125), FULL],
        _ => [FULL, FULL],
    };
    for s in &shapes[..if matches!(id, 53 | 67) { 2 } else { 1 }] {
        let b = Aabb::new(s[0], s[1], s[2], s[3], s[4], s[5]).offset(x as f64, y as f64, z as f64);
        if b.intersects(area) { out.push(b); }
    }
}

/// World-space outline box used by the crosshair and by ray tracing.
pub fn selection_box(world: &World, x: i32, y: i32, z: i32) -> Aabb {
    let height = match world.block_id(x, y, z) { 44 => 0.5, 26 => 0.5625, 60 => 0.9375, _ => 1.0 };
    let (x, y, z) = (x as f64, y as f64, z as f64);
    Aabb::new(x, y, z, x + 1.0, y + height, z + 1.0)
}

/// An entity's body reaches into the block.
pub fn on_entity_collide(world: &mut World, _x: i32, _y: i32, _z: i32, id: u8, e: &mut Entity) {
    match id {
        30 => e.in_web = true,
        81 => { e.hurt(world, None, 1); }
        88 => { e.motion_x *= 0.4; e.motion_z *= 0.4; }
        90 => if e.rider.is_none() && e.vehicle.is_none() { e.behavior().in_portal(e); },
        _ => {}
    }
}
/// An entity took a step on the block.
pub fn on_entity_walk(world: &mut World, x: i32, y: i32, z: i32, id: u8, _e: &mut Entity) {
    if id == 60 && world.rand.next_i32_bound(4) == 0 { world.set_block_notify(x, y, z, 3, 0); }
}
/// A player starts digging.
pub fn on_clicked(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _player: &mut Entity) {}
/// A player broke the block; it is already gone and had `meta`.
pub fn on_broken(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _meta: u8) {}
/// The player's tool can harvest the broken block: drop what it gives (Beta's `harvestBlock`).
pub fn harvest(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _meta: u8, _player: &mut Entity) {}

/// One block of `id` lies as an item at this point.
pub fn pop_off(_world: &mut World, _at: [f64; 3], _id: u8) {}
