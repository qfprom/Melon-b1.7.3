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
pub fn collision_boxes(world: &World, x: i32, y: i32, z: i32, area: &Aabb, out: &mut Vec<Aabb>) {
    if crate::blocks::is_solid(world.block_id(x, y, z)) {
        let (x, y, z) = (x as f64, y as f64, z as f64);
        let cube = Aabb::new(x, y, z, x + 1.0, y + 1.0, z + 1.0);
        if cube.intersects(area) { out.push(cube); }
    }
}

/// World-space outline box used by the crosshair and by ray tracing.
pub fn selection_box(_world: &World, x: i32, y: i32, z: i32) -> Aabb {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    Aabb::new(x, y, z, x + 1.0, y + 1.0, z + 1.0)
}

pub fn on_entity_collide(_world: &mut World, _x: i32, _y: i32, _z: i32, _id: u8, _entity: &mut Entity) {}

/// One block of `id` lies as an item at this point.
pub fn pop_off(_world: &mut World, _at: [f64; 3], _id: u8) {}
