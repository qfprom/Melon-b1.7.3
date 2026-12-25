//! Rails: how track pieces join into curves and slopes, powered rails and detector rails.
//!
//! Shapes (low metadata bits): 0 along z, 1 along x, 2..=5 rising to +x, -x, -z, +z, and for plain
//! rails 6..=9 the curves. Powered and detector rails use bit 8 for "on".

use crate::block::redstone::{can_provide_power, is_powered, is_providing_strong_power, is_providing_weak_power, normal_at, plate_area, pop_off};
use crate::block::Behavior;
use crate::entity::{Entity, EntityKind};
use crate::world::World;
use crate::BlockPos;

pub const POWERED_RAIL: u8 = 27;
pub const DETECTOR_RAIL: u8 = 28;
pub const RAIL: u8 = 66;

/// How far power travels along a line of powered rails.
const POWER_REACH: i32 = 8;

type Pos = (i32, i32, i32);
const NORTH: (i32, i32) = (0, -1);
const SOUTH: (i32, i32) = (0, 1);
const WEST: (i32, i32) = (-1, 0);
const EAST: (i32, i32) = (1, 0);

pub fn is_rail(id: u8) -> bool { matches!(id, POWERED_RAIL | DETECTOR_RAIL | RAIL) }
pub fn is_rail_at(world: &World, x: i32, y: i32, z: i32) -> bool { is_rail(world.block_id(x, y, z)) }

/// Powered and detector rails cannot curve: that bit means "on".
fn is_straight_only(id: u8) -> bool { id != RAIL }

/// Ticks between two looks of a pressed detector rail.
const DETECTOR_DELAY: i32 = 20;

/// Shape without the power bit.
pub fn shape(id: u8, meta: u8) -> u8 { if is_straight_only(id) { meta & 7 } else { meta } }

/// The two cells a shape leads to. Slopes lead one block up at their high end.
fn ends(shape: u8, (x, y, z): Pos) -> Vec<Pos> {
    let at = |(dx, dz): (i32, i32), dy: i32| (x + dx, y + dy, z + dz);
    match shape {
        0 => vec![at(NORTH, 0), at(SOUTH, 0)],
        1 => vec![at(WEST, 0), at(EAST, 0)],
        2 => vec![at(WEST, 0), at(EAST, 1)],
        3 => vec![at(WEST, 1), at(EAST, 0)],
        4 => vec![at(NORTH, 1), at(SOUTH, 0)],
        5 => vec![at(NORTH, 0), at(SOUTH, 1)],
        6 => vec![at(EAST, 0), at(SOUTH, 0)],
        7 => vec![at(WEST, 0), at(SOUTH, 0)],
        8 => vec![at(WEST, 0), at(NORTH, 0)],
        9 => vec![at(EAST, 0), at(NORTH, 0)],
        _ => Vec::new(),
    }
}

/// A rail at this cell or one block above or below it.
fn find_rail(world: &World, (x, y, z): Pos) -> Option<Pos> {
    [y, y + 1, y - 1].into_iter().find(|&y| is_rail_at(world, x, y, z)).map(|y| (x, y, z))
}

/// One track piece while its shape is being worked out.
struct Track {
    at: Pos,
    straight_only: bool,
    joined: Vec<Pos>,
}

impl Track {
    fn at(world: &World, at: Pos) -> Self {
        let id = world.block_id(at.0, at.1, at.2);
        let shape = shape(id, world.block_meta(at.0, at.1, at.2));
        Self { at, straight_only: is_straight_only(id), joined: ends(shape, at) }
    }

    /// Height does not matter: a rail joins whatever lies in the same column.
    fn joins(&self, x: i32, z: i32) -> bool { self.joined.iter().any(|p| p.0 == x && p.2 == z) }

    /// Keep only the ends where a rail lies that leads back here.
    fn drop_loose_ends(&mut self, world: &World) {
        let (x, _, z) = self.at;
        self.joined = self.joined.iter()
            .filter_map(|&p| find_rail(world, p))
            .filter(|&p| Track::at(world, p).joins(x, z))
            .collect();
    }

    fn accepts(&self, other: &Track) -> bool { self.joins(other.at.0, other.at.2) || self.joined.len() != 2 }

    /// Would the rail towards `d` join up with this one?
    fn can_join(&self, world: &World, d: (i32, i32)) -> bool {
        let Some(p) = find_rail(world, (self.at.0 + d.0, self.at.1, self.at.2 + d.1)) else { return false };
        let mut other = Track::at(world, p);
        other.drop_loose_ends(world);
        other.accepts(self)
    }

    /// Straight shapes rise where the neighbouring rail lies one block higher.
    fn slope(&self, world: &World, shape: i32) -> u8 {
        let (x, y, z) = self.at;
        let above = |(dx, dz): (i32, i32)| is_rail_at(world, x + dx, y + 1, z + dz);
        match shape {
            0 if above(SOUTH) => 5,
            0 if above(NORTH) => 4,
            1 if above(WEST) => 3,
            1 if above(EAST) => 2,
            s => s.max(0) as u8,
        }
    }

    /// Metadata for a shape: straight-only rails keep their power bit.
    fn meta_for(&self, world: &World, shape: u8) -> u8 {
        let (x, y, z) = self.at;
        if self.straight_only { world.block_meta(x, y, z) & 8 | shape } else { shape }
    }

    /// Take in another rail and bend towards it.
    fn join(&mut self, world: &mut World, other: Pos) {
        self.joined.push(other);
        let (x, _, z) = self.at;
        let [n, s, w, e] = [NORTH, SOUTH, WEST, EAST].map(|(dx, dz)| self.joins(x + dx, z + dz));
        let mut shape = if w || e { 1 } else if n || s { 0 } else { -1 };
        if !self.straight_only {
            match (n, s, w, e) {
                (false, true, false, true) => shape = 6,
                (false, true, true, false) => shape = 7,
                (true, false, true, false) => shape = 8,
                (true, false, false, true) => shape = 9,
                _ => {}
            }
        }
        let meta = world.look(|w| self.meta_for(w, self.slope(w, shape)));
        let (x, y, z) = self.at;
        world.set_meta_notify(x, y, z, meta);
    }

    /// Choose the shape from the rails around, then let those rails join.
    /// With three or four candidates a powered switch turns the other way.
    fn settle(&mut self, world: &mut World, powered: bool, force: bool) {
        let [n, s, w, e] = world.look(|world| [NORTH, SOUTH, WEST, EAST].map(|d| self.can_join(world, d)));
        let mut shape = match (n || s, w || e) {
            (true, false) => 0,
            (false, true) => 1,
            _ => -1,
        };
        if !self.straight_only {
            match (n, s, w, e) {
                (false, true, false, true) => shape = 6,
                (false, true, true, false) => shape = 7,
                (true, false, true, false) => shape = 8,
                (true, false, false, true) => shape = 9,
                _ => {}
            }
        }
        if shape == -1 {
            if n || s { shape = 0; }
            if w || e { shape = 1; }
            if !self.straight_only {
                let curves = [(s && e, 6), (w && s, 7), (e && n, 9), (n && w, 8)];
                let picked = if powered { curves.iter().rfind(|c| c.0) } else { curves.iter().find(|c| c.0) };
                // Unpowered reads the same list from the other end, so the first match wins.
                if let Some(c) = picked { shape = c.1; }
            }
        }
        let shape = world.look(|w| self.slope(w, shape));
        self.joined = ends(shape, self.at);
        let (x, y, z) = self.at;
        let meta = self.meta_for(world, shape);
        if !force && world.block_meta(x, y, z) == meta { return; }
        world.set_meta_notify(x, y, z, meta);
        for p in self.joined.clone() {
            let other = world.look(|w| {
                let mut other = Track::at(w, find_rail(w, p)?);
                other.drop_loose_ends(w);
                Some(other)
            });
            let Some(mut other) = other else { continue };
            if other.accepts(self) { other.join(world, self.at); }
        }
    }

    /// Number of sides with a rail next to this one.
    fn neighbors(&self, world: &World) -> usize {
        let (x, y, z) = self.at;
        [NORTH, SOUTH, WEST, EAST].iter().filter(|d| find_rail(world, (x + d.0, y, z + d.1)).is_some()).count()
    }
}

fn settle(world: &mut World, x: i32, y: i32, z: i32, force: bool) {
    if world.remote { return; } // the server decides
    // Removing the block that was here before can already have popped the new rail off. Beta crashes then.
    if !is_rail_at(world, x, y, z) { return; }
    let powered = world.look(|w| is_powered(w, x, y, z));
    Track::at(world, (x, y, z)).settle(world, powered, force);
}

// --- hooks ---

pub fn on_neighbor_change(world: &mut World, x: i32, y: i32, z: i32, id: u8, from: u8) {
    if world.remote { return; }
    let meta = world.block_meta(x, y, z);
    let shape = shape(id, meta);
    let held = world.look(|w| {
        // The slope's wall is looked at even without a floor, because looking makes missing chunks.
        let wall = match shape {
            2 => normal_at(w, x + 1, y, z),
            3 => normal_at(w, x - 1, y, z),
            4 => normal_at(w, x, y, z - 1),
            5 => normal_at(w, x, y, z + 1),
            _ => true,
        };
        normal_at(w, x, y - 1, z) && wall
    });
    if !held { return pop_off(world, x, y, z, id); }

    if id == POWERED_RAIL {
        let on = world.look(|w| is_powered(w, x, y, z) || is_powered(w, x, y + 1, z)
            || line_powered(w, (x, y, z), meta, true, 0) || line_powered(w, (x, y, z), meta, false, 0));
        if on == (meta & 8 != 0) { return; }
        world.set_meta_notify(x, y, z, if on { shape | 8 } else { shape });
        world.notify_neighbors(x, y - 1, z, id);
        if (2..=5).contains(&shape) { world.notify_neighbors(x, y + 1, z, id); }
    } else if id == RAIL && can_provide_power(from) && world.look(|w| Track::at(w, (x, y, z)).neighbors(w)) == 3 {
        settle(world, x, y, z, false);
    }
}

/// Follow powered rails one way along the track, looking for one that is powered directly.
fn line_powered(world: &World, (mut x, mut y, mut z): Pos, meta: u8, forward: bool, steps: i32) -> bool {
    if steps >= POWER_REACH { return false; }
    let shape = meta & 7;
    // Rising towards the next piece: it lies one block up, and never one block down.
    let climbs = matches!((shape, forward), (2, false) | (3, true) | (4, false) | (5, true));
    match shape {
        0 | 4 | 5 => z += if forward { 1 } else { -1 },
        1..=3 => x += if forward { -1 } else { 1 },
        _ => {}
    }
    if climbs { y += 1; }
    let along_x = match shape { 0 | 4 | 5 => 0, 1..=3 => 1, s => s };
    piece_powered(world, (x, y, z), forward, steps, along_x)
        || (!climbs && piece_powered(world, (x, y - 1, z), forward, steps, along_x))
}

fn piece_powered(world: &World, (x, y, z): Pos, forward: bool, steps: i32, along_x: u8) -> bool {
    if world.block_id(x, y, z) != POWERED_RAIL { return false; }
    let meta = world.block_meta(x, y, z);
    let crosses = match along_x { 1 => matches!(meta & 7, 0 | 4 | 5), 0 => matches!(meta & 7, 1..=3), _ => false };
    if crosses || meta & 8 == 0 { return false; }
    is_powered(world, x, y, z) || is_powered(world, x, y + 1, z) || line_powered(world, (x, y, z), meta, forward, steps + 1)
}

pub fn update_tick(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    if id == DETECTOR_RAIL && !world.remote && world.block_meta(x, y, z) & 8 != 0 { detect(world, x, y, z, None); }
}

pub fn on_entity_collide(world: &mut World, x: i32, y: i32, z: i32, id: u8, entity: &Entity) {
    if id == DETECTOR_RAIL && !world.remote && world.block_meta(x, y, z) & 8 == 0 { detect(world, x, y, z, Some(entity)); }
}

/// Switch a detector rail by whether a minecart stands on it. `moving` is the entity that touches it while
/// it moves: that one is lifted out of the world, so the search does not see it.
fn detect(world: &mut World, x: i32, y: i32, z: i32, moving: Option<&Entity>) {
    let meta = world.block_meta(x, y, z);
    let area = plate_area(x, y, z);
    let now = world.entities_in_aabb(&area).into_iter().filter_map(|e| world.entity(e))
        .chain(moving.filter(|e| e.bounding_box().intersects(&area)))
        .any(|e| matches!(e.kind, EntityKind::Minecart(_)));
    if now != (meta & 8 != 0) {
        world.set_meta_notify(x, y, z, if now { meta | 8 } else { meta & 7 });
        world.notify_neighbors(x, y, z, DETECTOR_RAIL);
        world.notify_neighbors(x, y - 1, z, DETECTOR_RAIL);
        world.events.push(crate::events::Event::BlockChanged { x, y, z });
    }
    if now { world.schedule_tick(x, y, z, DETECTOR_RAIL, DETECTOR_DELAY); }
}

// --- dispatch ---

struct Rails;
pub static BEHAVIOR: &dyn Behavior = &Rails;

impl Behavior for Rails {
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) { on_neighbor_change(w, p.x, p.y, p.z, id, from) }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { update_tick(w, p.x, p.y, p.z, id) }
    fn on_placed(&self, w: &mut World, p: BlockPos, _: u8) { settle(w, p.x, p.y, p.z, true) }
    fn on_entity_collide(&self, w: &mut World, p: BlockPos, id: u8, e: &mut Entity) { on_entity_collide(w, p.x, p.y, p.z, id, e) }
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { normal_at(w, p.x, p.y - 1, p.z) }
    fn weak_power(&self, w: &World, p: BlockPos, id: u8, side: u8) -> bool { is_providing_weak_power(w, p.x, p.y, p.z, id, side) }
    fn strong_power(&self, w: &World, p: BlockPos, id: u8, side: u8) -> bool { is_providing_strong_power(w, p.x, p.y, p.z, id, side) }
}
