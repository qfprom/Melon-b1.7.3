//! Everything entities ask of blocks and the world, in one place.
//!
//! SWARM-STUB: the tables here (materials, step sounds, fluid flow, light curve) repeat what agents 2, 3
//! and 4 own. On merge, point these functions at `block::info`, `block::fluids` and `World`; the callers stay.
use super::*;
use crate::item::ItemStack;

pub const LADDER: u8 = 65;
pub const SNOW_LAYER: u8 = 78;
pub const FENCE: u8 = 85;

pub fn stack(id: i32, count: i32, damage: i32) -> ItemStack { ItemStack::new(id as i16, count as i8, damage as i16) }

// --- block facts ---

pub fn is_water(id: u8) -> bool { matches!(id, 8 | 9) }
pub fn is_lava(id: u8) -> bool { matches!(id, 10 | 11) }
pub fn is_liquid(id: u8) -> bool { matches!(id, 8..=11) }
/// Does the block's material stop movement?
pub fn blocks_movement(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8..=11 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
}
/// A full cube of an opaque material: mobs stand on it and choke in it.
pub fn is_normal_cube(world: &World, x: i32, y: i32, z: i32) -> bool {
    matches!(world.block_id(x, y, z), 1..=5 | 7 | 12..=17 | 19 | 21..=25 | 35 | 41..=43 | 45 | 47..=49 | 52 | 54 | 56..=58 | 61
        | 62 | 73 | 74 | 80 | 82 | 84 | 86..=89 | 91 | 95)
}
pub fn slipperiness(id: u8) -> f32 { if id == 79 { 0.98 } else { 0.6 } }

/// Sound name, volume and pitch of a step on the block.
pub fn step_sound(id: u8) -> (&'static str, f32, f32) {
    match id {
        2 | 6 | 18 | 19 | 31 | 32 | 37..=40 | 46 | 59 | 83 => ("step.grass", 1.0, 1.0),
        3 | 13 | 60 | 82 => ("step.gravel", 1.0, 1.0),
        5 | 17 | 47 | 50 | 51 | 53 | 54 | 58 | 63..=65 | 68 | 69 | 72 | 75 | 76 | 85 | 86 | 91 | 93..=96 => ("step.wood", 1.0, 1.0),
        12 | 88 => ("step.sand", 1.0, 1.0),
        35 | 78 | 80 | 81 | 92 => ("step.cloth", 1.0, 1.0),
        27 | 28 | 41 | 42 | 52 | 57 | 66 | 71 => ("step.stone", 1.0, 1.5),
        _ => ("step.stone", 1.0, 1.0),
    }
}

/// Part of the cell above a liquid's surface.
pub fn liquid_gap(meta: u8) -> f32 { (if meta >= 8 { 0 } else { meta } + 1) as f32 / 9.0 }

// --- searching a box ---

/// Block cells a box reaches into, in the order Beta visits them: x, then y, then z.
fn cells(b: &Aabb) -> impl Iterator<Item = (i32, i32, i32)> {
    let (x0, y0, z0) = (floor(b.min_x), floor(b.min_y), floor(b.min_z));
    let (x1, y1, z1) = (floor(b.max_x + 1.0), floor(b.max_y + 1.0), floor(b.max_z + 1.0));
    (x0..x1).flat_map(move |x| (y0..y1).flat_map(move |y| (z0..z1).map(move |z| (x, y, z))))
}

fn is_area_loaded(world: &World, b: &Aabb) -> bool {
    world.area_loaded(floor(b.min_x), floor(b.min_y), floor(b.min_z), floor(b.max_x + 1.0), floor(b.max_y + 1.0), floor(b.max_z + 1.0))
}

/// Does `test(id, metadata, y)` hold for any cell the box reaches?
pub fn any_block(world: &World, b: &Aabb, test: impl Fn(u8, u8, i32) -> bool) -> bool {
    cells(b).any(|(x, y, z)| test(world.block_id(x, y, z), world.block_meta(x, y, z), y))
}

pub fn any_liquid(world: &World, b: &Aabb) -> bool {
    // Beta reaches one cell further on the negative side of each axis.
    let low = |v: f64| if v < 0.0 { v - 1.0 } else { v };
    let b = Aabb::new(low(b.min_x), low(b.min_y), low(b.min_z), b.max_x, b.max_y, b.max_z);
    any_block(world, &b, |id, _, _| is_liquid(id))
}

/// Is there fire or lava in the box?
pub fn is_burning(world: &World, b: &Aabb) -> bool {
    is_area_loaded(world, b) && any_block(world, b, |id, _, _| is_lava(id) || id == 51)
}

/// Is the box in water? The current carries `e` along.
pub fn wade(world: &World, b: &Aabb, e: &mut Entity) -> bool {
    if !is_area_loaded(world, b) { return false; }
    let top = floor(b.max_y + 1.0) as f64;
    let mut wet = false;
    let mut flow = Vec3::ZERO;
    for (x, y, z) in cells(b) {
        if !is_water(world.block_id(x, y, z)) { continue; }
        if top < ((y + 1) as f32 - liquid_gap(world.block_meta(x, y, z))) as f64 { continue; }
        wet = true;
        let f = water_flow(world, x, y, z);
        flow = flow.add(f.x, f.y, f.z);
    }
    if flow.length() > 0.0 {
        let f = flow.normalize();
        e.motion_x += f.x * 0.014;
        e.motion_y += f.y * 0.014;
        e.motion_z += f.z * 0.014;
    }
    wet
}

/// Direction water flows in a cell: towards lower neighbours, and down along walls when falling.
pub fn water_flow(world: &World, x: i32, y: i32, z: i32) -> Vec3 {
    let level = |x, y, z| is_water(world.block_id(x, y, z)).then(|| match world.block_meta(x, y, z) { 8.. => 0, m => m as i32 });
    let here = level(x, y, z).unwrap_or(-1);
    let mut flow = Vec3::ZERO;
    for (dx, dz) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
        let drop = match level(x + dx, y, z + dz) {
            Some(there) => there - here,
            None if blocks_movement(world.block_id(x + dx, y, z + dz)) => continue,
            None => match level(x + dx, y - 1, z + dz) { Some(below) => below - (here - 8), None => continue },
        };
        flow = flow.add((dx * drop) as f64, 0.0, (dz * drop) as f64);
    }
    if world.block_meta(x, y, z) >= 8 {
        let is_wall = |x, y, z| { let id = world.block_id(x, y, z); id != 79 && blocks_movement(id) };
        let walled = [(0, -1), (0, 1), (-1, 0), (1, 0)].iter().any(|(dx, dz)| is_wall(x + dx, y, z + dz) || is_wall(x + dx, y + 1, z + dz));
        if walled { flow = flow.normalize().add(0.0, -6.0, 0.0); }
    }
    flow.normalize()
}

/// Boxes that stop `e` inside `area`: blocks first, then solid entities.
pub fn obstacles(world: &World, e: &Entity, area: &Aabb) -> Vec<Aabb> {
    let mut boxes = world.collision_boxes(area);
    for id in world.entities_in_aabb(&area.expand(0.25, 0.25, 0.25)) {
        let Some(other) = world.entity(id).filter(|o| o.id != e.id) else { continue };
        boxes.extend(other.behavior().solid_box(other).filter(|b| b.intersects(area)));
        boxes.extend(e.behavior().blocked_by(e, other).filter(|b| b.intersects(area)));
    }
    boxes
}

/// Do any entities that block placement stand here?
pub fn is_occupied(world: &World, area: &Aabb) -> bool {
    world.entities_in_aabb(area).into_iter().any(|id| world.entity(id).is_some_and(|e| !e.dead && e.prevents_spawning))
}

/// The closest player within `range`, or at any distance when `range` is negative.
pub fn closest_player(world: &World, x: f64, y: f64, z: f64, range: f64) -> Option<&Entity> {
    let mut best: Option<(&Entity, f64)> = None;
    for p in world.entities.iter().filter(|e| e.is_player()) {
        let d = p.distance_sq(x, y, z);
        if (range < 0.0 || d < range * range) && best.is_none_or(|(_, b)| d < b) { best = Some((p, d)); }
    }
    best.map(|(p, _)| p)
}

/// Is the straight line free of blocks?
pub fn clear_line(world: &World, from: Vec3, to: Vec3) -> bool {
    trace_blocks(world, from, to, false).is_none()
}

/// First block with an outline between two points. `liquids` also stops at source liquid blocks.
pub fn trace_blocks(world: &World, from: Vec3, to: Vec3, liquids: bool) -> Option<BlockHit> {
    trace_cells(from, to, |x, y, z, from, to| {
        let id = world.block_id(x, y, z);
        if id == 0 || id == 51 || id == 90 || is_liquid(id) && !(liquids && world.block_meta(x, y, z) == 0) { return None; }
        crate::block::selection_box(world, x, y, z).ray_hit(from, to).map(|(face, pos)| BlockHit { x, y, z, face, pos })
    })
}

// --- light and weather ---

pub fn brightness_at(world: &World, x: i32, y: i32, z: i32) -> f32 {
    let dark = 1.0 - world.light_value(x, y, z) as f32 / 15.0;
    (1.0 - dark) / (dark * 3.0 + 1.0) * 0.95 + 0.05
}
/// SWARM-STUB: becomes `World::is_rained_on` (agent 2).
pub fn raining_at(_world: &World, _x: i32, _y: i32, _z: i32) -> bool { false }
/// SWARM-STUB: becomes `World::is_day` (agent 2).
pub fn is_day(world: &World) -> bool { world.sky_darkening < 4 }

// --- acting on other entities ---

/// Take an entity out of the world, let `f` change both, and put it back. A stand-in with the same ID and
/// box holds its place. `None` when there is no such entity or it is already taken out.
///
/// SWARM-STUB: becomes `World::with_entity` (agent 2).
pub fn with_entity<R>(world: &mut World, id: i32, f: impl FnOnce(&mut Entity, &mut World) -> R) -> Option<R> {
    let i = world.entities.iter().position(|e| e.id == id && e.kind != EntityKind::None)?;
    let real = &world.entities[i];
    let stand_in = Entity {
        id, x: real.x, y: real.y, z: real.z, width: real.width, height: real.height, y_offset: real.y_offset,
        aabb: real.aabb, rider: real.rider, vehicle: real.vehicle, ..Entity::default()
    };
    let mut e = std::mem::replace(&mut world.entities[i], stand_in);
    let result = f(&mut e, world);
    if let Some(i) = world.entities.iter().position(|e| e.id == id) {
        e.dead |= world.entities[i].dead;
        world.entities[i] = e;
    }
    Some(result)
}

/// Pass a fall on to whoever rides `e`.
pub fn pass_fall(e: &Entity, world: &mut World, distance: f32) {
    if let Some(id) = e.rider { with_entity(world, id, |r, w| r.behavior().land(r, w, distance)); }
}
