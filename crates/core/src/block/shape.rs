//! Boxes: what stops entities, what the crosshair hits, and the outline drawn around it.
use super::ids::*;
use super::pos::{DOWN, EAST, NORTH, SOUTH, UP, WEST};
use super::{behavior, doors, fire};
use crate::physics::Aabb;
use crate::world::World;
use crate::{BlockPos, Vec3d};

/// A box inside one block, as min x, y, z and max x, y, z.
type Bounds = [f32; 6];
const FULL: Bounds = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// Box centred in the block, standing on its floor.
const fn post(half: f32, height: f32) -> Bounds { [0.5 - half, 0.0, 0.5 - half, 0.5 + half, height, 0.5 + half] }
const fn floor(height: f32) -> Bounds { [0.0, 0.0, 0.0, 1.0, height, 1.0] }

/// The slab of the given thickness lying against `face`.
const fn plate(face: u8, thick: f32) -> Bounds {
    match face {
        DOWN => floor(thick),
        UP => [0.0, 1.0 - thick, 0.0, 1.0, 1.0, 1.0],
        NORTH => [0.0, 0.0, 0.0, 1.0, 1.0, thick],
        SOUTH => [0.0, 0.0, 1.0 - thick, 1.0, 1.0, 1.0],
        WEST => [0.0, 0.0, 0.0, thick, 1.0, 1.0],
        EAST => [1.0 - thick, 0.0, 0.0, 1.0, 1.0, 1.0],
        _ => FULL,
    }
}

/// A small box on a wall: half as wide as `half`, from `low` to `high`, sticking out by `depth`.
const fn knob(wall: u8, half: f32, low: f32, high: f32, depth: f32) -> Bounds {
    match wall {
        WEST => [0.0, low, 0.5 - half, depth, high, 0.5 + half],
        EAST => [1.0 - depth, low, 0.5 - half, 1.0, high, 0.5 + half],
        NORTH => [0.5 - half, low, 0.0, 0.5 + half, high, depth],
        _ => [0.5 - half, low, 1.0 - depth, 0.5 + half, high, 1.0],
    }
}

/// Wall that torches, levers and buttons with metadata 1..=4 hang on.
const fn wall_of(meta: u8) -> u8 { [WEST, EAST, NORTH, SOUTH][(meta - 1) as usize] }

const PIXEL: f32 = 0.0625;

/// Bounds of a block by metadata alone. The portal is the one shape that also looks around: see [`bounds`].
fn bounds_by_meta(id: u8, meta: u8) -> Bounds {
    let facing = meta & 7;
    match id {
        SAPLING | TALL_GRASS | DEAD_BUSH => post(0.4, 0.8),
        DANDELION | ROSE => post(0.2, 0.2 * 3.0),
        BROWN_MUSHROOM | RED_MUSHROOM => post(0.2, 0.2 * 2.0),
        WHEAT => post(0.5, 0.25),
        REEDS => post(0.375, 1.0),
        SLAB => floor(0.5),
        FARMLAND => floor(0.9375),
        BED => floor(0.5625),
        REDSTONE_WIRE => floor(PIXEL),
        REPEATER_OFF | REPEATER_ON => floor(0.125),
        RAIL | POWERED_RAIL | DETECTOR_RAIL => floor(if (2..=5).contains(&meta) { 0.625 } else { 0.125 }),
        SNOW_LAYER => floor((2 * (1 + facing as i32)) as f32 / 16.0),
        CAKE => [(1 + meta as i32 * 2) as f32 / 16.0, 0.0, PIXEL, 1.0 - PIXEL, 0.5, 1.0 - PIXEL],
        SIGN_POST => post(0.25, 1.0),
        WALL_SIGN if (2..=5).contains(&meta) => {
            let mut b = plate(meta ^ 1, 0.125);
            (b[1], b[4]) = (0.28125, 0.78125);
            b
        }
        LADDER if (2..=5).contains(&meta) => plate(meta ^ 1, 0.125),
        TORCH | REDSTONE_TORCH | REDSTONE_TORCH_OFF => match facing {
            1..=4 => knob(wall_of(facing), 0.15, 0.2, 0.8, 0.15 * 2.0),
            _ => post(0.1, 0.6),
        },
        LEVER => match facing {
            1..=4 => knob(wall_of(facing), 0.1875, 0.2, 0.8, 0.1875 * 2.0),
            _ => post(0.25, 0.6),
        },
        BUTTON if (1..=4).contains(&facing) => {
            knob(wall_of(facing), 0.1875, 0.375, 0.625, if meta & 8 != 0 { PIXEL } else { 0.125 })
        }
        STONE_PLATE | WOOD_PLATE => {
            [PIXEL, 0.0, PIXEL, 1.0 - PIXEL, if meta == 1 { 0.03125 } else { PIXEL }, 1.0 - PIXEL]
        }
        WOOD_DOOR | IRON_DOOR => plate([NORTH, EAST, SOUTH, WEST][doors::door_edge(meta) as usize], 0.1875),
        TRAPDOOR if meta & doors::OPEN != 0 => plate([SOUTH, NORTH, EAST, WEST][(meta & 3) as usize], 0.1875),
        TRAPDOOR => floor(0.1875),
        // The base of an extended piston has lost the quarter on the side it pushes to.
        PISTON | STICKY_PISTON if meta & 8 != 0 && facing < 6 => {
            let mut b = FULL;
            let axis = [1, 2, 0][facing as usize / 2];
            if facing & 1 == 0 { b[axis] = 0.25 } else { b[axis + 3] = 0.75 }
            b
        }
        PISTON_HEAD if facing < 6 => plate(facing, 0.25),
        _ => FULL,
    }
}

/// Bounds of the block at `p`, relative to it.
pub(super) fn bounds(w: &World, p: BlockPos, id: u8) -> Aabb {
    if let Some(b) = behavior(id).bounds_override(w, p, id) { return b; }
    if id == PORTAL {
        let mut b = post(0.5, 1.0);
        let thin = if fire::portal_along_x(w, p) { 2 } else { 0 };
        (b[thin], b[thin + 3]) = (0.375, 0.625);
        return local(b);
    }
    local(bounds_by_meta(id, w.meta_at(p)))
}

fn local(b: Bounds) -> Aabb { let [a, b, c, d, e, f] = b.map(f64::from); Aabb::new(a, b, c, d, e, f) }
fn at(p: BlockPos, b: Aabb) -> Aabb { b.offset(p.x as f64, p.y as f64, p.z as f64) }

/// A box whose world coordinates Beta works out in single precision, which shows far from the origin.
/// Each edge is a whole number of blocks and a fraction.
fn coarse(p: BlockPos, edges: [(i32, f32); 6]) -> Aabb {
    let base = [p.x, p.y, p.z, p.x, p.y, p.z];
    let mut v = [0.0; 6];
    for i in 0..6 { v[i] = ((base[i] + edges[i].0) as f32 + edges[i].1) as f64; }
    Aabb::new(v[0], v[1], v[2], v[3], v[4], v[5])
}

fn cactus_box(p: BlockPos, top: f32) -> Aabb {
    coarse(p, [(0, PIXEL), (0, 0.0), (0, PIXEL), (1, -PIXEL), (1, top), (1, -PIXEL)])
}

fn cake_box(p: BlockPos, meta: u8, height: f32) -> Aabb {
    let eaten = (1 + meta as i32 * 2) as f32 / 16.0;
    coarse(p, [(0, eaten), (0, 0.0), (0, PIXEL), (1, -PIXEL), (0, height), (1, -PIXEL)])
}

/// The single box Beta reports for a block, or `None` if entities pass through.
pub fn single_collision_box(w: &World, p: BlockPos, id: u8) -> Option<Aabb> {
    let meta = w.meta_at(p);
    Some(match id {
        AIR | WATER_FLOWING..=LAVA | SAPLING | WEB | TALL_GRASS | DEAD_BUSH | DANDELION | ROSE | BROWN_MUSHROOM
        | RED_MUSHROOM | WHEAT | REEDS | TORCH | REDSTONE_TORCH | REDSTONE_TORCH_OFF | FIRE | REDSTONE_WIRE
        | SIGN_POST | WALL_SIGN | LEVER | STONE_PLATE | WOOD_PLATE | BUTTON | PORTAL | RAIL | POWERED_RAIL
        | DETECTOR_RAIL | PISTON_MOVING => return None,
        FARMLAND => at(p, local(FULL)),
        FENCE => {
            let mut b = at(p, local(FULL));
            b.max_y = (p.y as f32 + 1.5) as f64;
            b
        }
        SOUL_SAND => {
            let mut b = at(p, local(FULL));
            b.max_y = ((p.y + 1) as f32 - 0.125) as f64;
            b
        }
        CACTUS => cactus_box(p, -PIXEL),
        CAKE => cake_box(p, meta, 0.5 - PIXEL),
        // Thin snow is no obstacle; from four layers up it is half a block high.
        SNOW_LAYER if meta & 7 < 3 => return None,
        SNOW_LAYER => {
            let mut b = at(p, local(FULL));
            b.max_y = (p.y as f32 + 0.5) as f64;
            b
        }
        PISTON | STICKY_PISTON | PISTON_HEAD => at(p, super::pistons::last_bounds(id)),
        _ => at(p, bounds(w, p, id)),
    })
}

/// Every box that stops entities.
pub(super) fn collision(w: &World, p: BlockPos, id: u8) -> Vec<Aabb> {
    let meta = w.meta_at(p);
    let parts: Vec<Bounds> = match id {
        WOOD_STAIRS | STONE_STAIRS => {
            let (axis, low_first) = (if meta < 2 { 0 } else { 2 }, meta & 1 == 0);
            let (mut first, mut second) = (FULL, FULL);
            (first[axis + 3], second[axis]) = (0.5, 0.5);
            if low_first { first[4] = 0.5 } else { second[4] = 0.5 }
            if meta < 4 { vec![first, second] } else { vec![] }
        }
        // Pistons at rest stop entities with the full block even when the base is drawn shortened.
        PISTON | STICKY_PISTON => {
            super::pistons::forget_bounds(id);
            vec![FULL]
        }
        PISTON_HEAD => {
            super::pistons::forget_bounds(id);
            const ARM: (f32, f32) = (0.375, 0.625);
            let rod = match meta & 7 {
                0 => [ARM.0, 0.25, ARM.0, ARM.1, 1.0, ARM.1],
                1 => [ARM.0, 0.0, ARM.0, ARM.1, 0.75, ARM.1],
                // Beta made the rods of sideways pistons wider in one direction.
                2 => [0.25, ARM.0, 0.25, 0.75, ARM.1, 1.0],
                3 => [0.25, ARM.0, 0.0, 0.75, ARM.1, 0.75],
                4 => [ARM.0, 0.25, 0.25, ARM.1, 0.75, 1.0],
                5 => [0.0, ARM.0, 0.25, 0.75, ARM.1, 0.75],
                _ => return Vec::new(),
            };
            vec![plate(meta & 7, 0.25), rod]
        }
        _ => return single_collision_box(w, p, id).into_iter().collect(),
    };
    parts.into_iter().map(|b| at(p, local(b))).collect()
}

/// World-space outline box used by the crosshair.
pub fn selection_box(w: &World, x: i32, y: i32, z: i32) -> Aabb {
    let p = BlockPos::new(x, y, z);
    match w.id_at(p) {
        CACTUS => cactus_box(p, 0.0),
        CAKE => cake_box(p, w.meta_at(p), 0.5),
        id => at(p, bounds(w, p, id)),
    }
}

/// Box a block has in the inventory and in hand.
pub fn item_box(id: u8) -> Aabb {
    local(match id {
        WOOD_PLATE | STONE_PLATE => [0.0, 0.375, 0.0, 1.0, 0.625, 1.0],
        BUTTON => [0.5 - 0.1875, 0.375, 0.375, 0.5 + 0.1875, 0.625, 0.625],
        TRAPDOOR => [0.0, 0.5 - 0.1875 / 2.0, 0.0, 1.0, 0.5 + 0.1875 / 2.0, 1.0],
        WALL_SIGN => bounds_by_meta(SIGN_POST, 0),
        WOOD_DOOR | IRON_DOOR | PISTON_HEAD | TORCH | REDSTONE_TORCH | REDSTONE_TORCH_OFF | LEVER => FULL,
        _ => bounds_by_meta(id, 0),
    })
}

/// Bounds of the block at `p` relative to it, as the renderer and the ray test use them.
pub fn render_bounds(w: &World, p: BlockPos) -> Aabb { bounds(w, p, w.id_at(p)) }

/// Where a line from `from` to `to` first touches the block at (x,y,z): the face and the point.
pub fn ray_hit(w: &World, x: i32, y: i32, z: i32, from: Vec3d, to: Vec3d) -> Option<(u8, Vec3d)> {
    let p = BlockPos::new(x, y, z);
    let b = render_bounds(w, p);
    let corner = [x as f64, y as f64, z as f64];
    let start = [from.x - corner[0], from.y - corner[1], from.z - corner[2]];
    let end = [to.x - corner[0], to.y - corner[1], to.z - corner[2]];
    let step = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let (low, high) = ([b.min_x, b.min_y, b.min_z], [b.max_x, b.max_y, b.max_z]);

    let mut best: Option<(f32, u8, [f64; 3])> = None;
    for (face, axis, plane) in
        [(WEST, 0, low[0]), (EAST, 0, high[0]), (DOWN, 1, low[1]), (UP, 1, high[1]), (NORTH, 2, low[2]), (SOUTH, 2, high[2])]
    {
        if step[axis] * step[axis] < 1.0e-7f32 as f64 { continue; }
        let t = (plane - start[axis]) / step[axis];
        if !(0.0..=1.0).contains(&t) { continue; }
        let hit = [0, 1, 2].map(|i| start[i] + step[i] * t);
        if (0..3).any(|i| i != axis && !(low[i]..=high[i]).contains(&hit[i])) { continue; }
        let away = [0, 1, 2].map(|i| hit[i] - start[i]);
        let distance = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt() as f32;
        if best.is_none_or(|(d, ..)| distance < d) { best = Some((distance, face, hit)); }
    }
    best.map(|(_, face, h)| (face, Vec3d::new(h[0] + corner[0], h[1] + corner[1], h[2] + corner[2])))
}
