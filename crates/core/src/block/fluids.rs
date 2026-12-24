//! Water and lava: spreading, decay, source creation, hardening and the current that pushes entities.
//!
//! Each fluid has a flowing block (8 water, 10 lava) that ticks and a still block (9, 11) that waits
//! for a neighbour to change. Metadata 0 is a source, 1..=7 a thinning flow, 8..=15 falling fluid.

use crate::block::redstone::{clear, drop_block};
use crate::block::Behavior;
use crate::java_random::JavaRandom;
use crate::world::World;
use crate::{BlockPos, Vec3d};
use std::cell::RefCell;

pub const WATER: u8 = 8;
pub const STILL_WATER: u8 = 9;
pub const LAVA: u8 = 10;
pub const STILL_LAVA: u8 = 11;

const COBBLESTONE: u8 = 4;
const OBSIDIAN: u8 = 49;
const FIRE: u8 = 51;
const ICE: u8 = 79;

/// Horizontal neighbours in the order fluids look at them.
const SPREAD: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
/// How far a fluid looks for a drop before it gives up and spreads everywhere.
const SEARCH_DEPTH: i32 = 4;
const NO_DROP: i32 = 1000;

thread_local! {
    /// The spread directions last picked by water and lava. Beta keeps one list per block type, so a
    /// tick that runs inside another (instant ticks while a chunk is populated) replaces the outer one.
    static DIRECTIONS: RefCell<[[bool; 4]; 2]> = const { RefCell::new([[false; 4]; 2]) };
    static DISPLAY_RAND: RefCell<JavaRandom> = RefCell::new(JavaRandom::new(0x57A7E));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fluid { Water, Lava }

impl Fluid {
    pub fn of(id: u8) -> Option<Fluid> {
        match id {
            WATER | STILL_WATER => Some(Fluid::Water),
            LAVA | STILL_LAVA => Some(Fluid::Lava),
            _ => None,
        }
    }
    fn slot(self) -> usize { self as usize }
}

fn is_flowing(id: u8) -> bool { id == WATER || id == LAVA }

/// Ticks between two steps of the flow.
pub fn tick_rate(id: u8) -> i32 {
    match Fluid::of(id) { Some(Fluid::Water) => 5, Some(Fluid::Lava) => 30, None => 0 }
}

/// Part of the block left empty above the surface, by metadata.
pub fn empty_part(meta: u8) -> f32 {
    let level = if meta >= 8 { 0 } else { meta };
    (level + 1) as f32 / 9.0
}

fn fluid_at(world: &World, x: i32, y: i32, z: i32) -> Option<Fluid> { Fluid::of(world.block_id(x, y, z)) }

/// Raw metadata if this fluid is here.
fn level_at(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> Option<i32> {
    (fluid_at(world, x, y, z) == Some(fluid)).then(|| world.block_meta(x, y, z) as i32)
}

/// Level with falling fluid counted as full.
fn surface_at(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> Option<i32> {
    level_at(world, x, y, z, fluid).map(|m| if m >= 8 { 0 } else { m })
}

/// Does the block's material hold water back?
fn material_blocks(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8..=11 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
}

/// Blocks no fluid enters, whatever their material: doors, signs, ladders and reeds.
fn blocks_flow(id: u8) -> bool {
    matches!(id, 63 | 64 | 65 | 71 | 83) || material_blocks(id)
}

fn can_enter(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> bool {
    let id = world.block_id(x, y, z);
    let there = Fluid::of(id);
    there != Some(fluid) && there != Some(Fluid::Lava) && !blocks_flow(id)
}

// --- hooks ---

pub fn on_placed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    harden(world, x, y, z, id);
    if is_flowing(id) && world.block_id(x, y, z) == id { world.schedule_tick(x, y, z, id, tick_rate(id)); }
}

pub fn on_neighbor_change(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    harden(world, x, y, z, id);
    if !is_flowing(id) && world.block_id(x, y, z) == id { wake(world, x, y, z, id); }
}

pub fn update_tick(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    match id {
        WATER => flow(world, x, y, z, id, Fluid::Water),
        LAVA => flow(world, x, y, z, id, Fluid::Lava),
        STILL_LAVA => ignite(world, x, y, z),
        _ => {}
    }
}

/// Still fluid starts to flow without telling the neighbours.
fn wake(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let meta = world.block_meta(x, y, z);
    world.editing_blocks = true;
    world.set_block_raw(x, y, z, id - 1, meta);
    world.schedule_tick(x, y, z, id - 1, tick_rate(id));
    world.editing_blocks = false;
}

fn settle(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let meta = world.block_meta(x, y, z);
    world.set_block_raw(x, y, z, id + 1, meta);
    world.events.push(crate::events::Event::BlockChanged { x, y, z });
}

/// Lava next to or under water turns to stone.
fn harden(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    if world.block_id(x, y, z) != id || Fluid::of(id) != Some(Fluid::Lava) { return; }
    let wet = [(0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0), (0, 1, 0)]
        .iter().any(|d| fluid_at(world, x + d.0, y + d.1, z + d.2) == Some(Fluid::Water));
    if !wet { return; }
    match world.block_meta(x, y, z) {
        0 => { world.set_block_notify(x, y, z, OBSIDIAN, 0); }
        1..=4 => { world.set_block_notify(x, y, z, COBBLESTONE, 0); }
        _ => {}
    }
    fizz(world, x, y, z);
}

fn fizz(world: &mut World, x: i32, y: i32, z: i32) {
    let pitch = 2.6 + (world.rand.next_f32() - world.rand.next_f32()) * 0.8;
    world.play_sound((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64, "random.fizz", 0.5, pitch);
    for _ in 0..8 {
        let (dx, dz) = display(|r| (r.next_f64(), r.next_f64()));
        world.spawn_particle("largesmoke", x as f64 + dx, y as f64 + 1.2, z as f64 + dz, 0.0, 0.0, 0.0);
    }
}

fn display<T>(f: impl FnOnce(&mut JavaRandom) -> T) -> T { DISPLAY_RAND.with(|r| f(&mut r.borrow_mut())) }

// --- flowing ---

fn flow(world: &mut World, x: i32, y: i32, z: i32, id: u8, fluid: Fluid) {
    // Lava thins twice as fast, except in the Nether.
    let step = if fluid == Fluid::Lava && !world_is_hot(world) { 2 } else { 1 };
    let mut level = level_at(world, x, y, z, fluid).unwrap_or(-1);

    if level > 0 {
        let mut next = fed_level(world, x, y, z, fluid, step);
        let mut may_settle = true;
        if fluid == Fluid::Lava && level < 8 && next < 8 && next > level && world.rand.next_i32_bound(4) != 0 {
            // Thinning lava usually waits for another tick.
            next = level;
            may_settle = false;
        }
        if next != level {
            level = next;
            if level < 0 {
                clear(world, x, y, z);
            } else {
                world.set_meta_notify(x, y, z, level as u8);
                world.schedule_tick(x, y, z, id, tick_rate(id));
                world.notify_neighbors(x, y, z, id);
            }
        } else if may_settle {
            settle(world, x, y, z, id);
        }
    } else {
        settle(world, x, y, z, id);
    }

    if can_enter(world, x, y - 1, z, fluid) {
        let falling = if level >= 8 { level } else { level + 8 };
        world.set_block_notify(x, y - 1, z, id, (falling & 15) as u8);
        return;
    }
    if level < 0 || !(level == 0 || blocks_flow(world.block_id(x, y - 1, z))) { return; }

    pick_directions(world, x, y, z, fluid);
    let next = if level >= 8 { 1 } else { level + step };
    if next >= 8 { return; }
    for (i, (dx, dz)) in SPREAD.into_iter().enumerate() {
        if DIRECTIONS.with(|d| d.borrow()[fluid.slot()][i]) { enter(world, x + dx, y, z + dz, id, fluid, next as u8); }
    }
}

/// The level this cell should have given what feeds it, or -1 when it dries up.
fn fed_level(world: &World, x: i32, y: i32, z: i32, fluid: Fluid, step: i32) -> i32 {
    let mut sources = 0;
    let mut best: Option<i32> = None;
    for (dx, dz) in SPREAD {
        let Some(raw) = level_at(world, x + dx, y, z + dz, fluid) else { continue };
        if raw == 0 { sources += 1; }
        let level = if raw >= 8 { 0 } else { raw };
        best = Some(best.map_or(level, |b| b.min(level)));
    }
    let mut next = match best { Some(b) if b + step < 8 => b + step, _ => -1 };
    if let Some(above) = level_at(world, x, y + 1, z, fluid) {
        next = if above >= 8 { above } else { above + 8 };
    }
    if sources >= 2 && fluid == Fluid::Water {
        // Two sources make a third, but only over solid ground. Beta means to allow it over water too,
        // but tests this cell's own level, which is never 0 here.
        if material_blocks(world.block_id(x, y - 1, z)) { next = 0; }
    }
    next
}

/// Flow into a neighbour, washing away what stands there.
fn enter(world: &mut World, x: i32, y: i32, z: i32, id: u8, fluid: Fluid, level: u8) {
    if !can_enter(world, x, y, z, fluid) { return; }
    let there = world.block_id(x, y, z);
    if there != 0 {
        if fluid == Fluid::Lava {
            fizz(world, x, y, z);
        } else {
            let meta = world.block_meta(x, y, z);
            drop_block(world, x, y, z, there, meta);
        }
    }
    world.set_block_notify(x, y, z, id, level);
}

/// Can the search for a drop pass through this cell? Sources stop it.
fn passable(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> bool {
    !blocks_flow(world.block_id(x, y, z)) && level_at(world, x, y, z, fluid) != Some(0)
}

/// Flow only towards the nearest drop. With no drop in reach every open side counts as nearest.
fn pick_directions(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) {
    let mut cost = [NO_DROP; 4];
    for (i, (dx, dz)) in SPREAD.into_iter().enumerate() {
        let (nx, nz) = (x + dx, z + dz);
        if !passable(world, nx, y, nz, fluid) { continue; }
        cost[i] = if blocks_flow(world.block_id(nx, y - 1, nz)) { drop_distance(world, nx, y, nz, fluid, 1, i) } else { 0 };
    }
    let best = cost.into_iter().min().unwrap_or(NO_DROP);
    DIRECTIONS.with(|d| d.borrow_mut()[fluid.slot()] = cost.map(|c| c == best));
}

fn drop_distance(world: &World, x: i32, y: i32, z: i32, fluid: Fluid, depth: i32, came: usize) -> i32 {
    let mut best = NO_DROP;
    for (i, (dx, dz)) in SPREAD.into_iter().enumerate() {
        if i == came ^ 1 { continue; }
        let (nx, nz) = (x + dx, z + dz);
        if !passable(world, nx, y, nz, fluid) { continue; }
        if !blocks_flow(world.block_id(nx, y - 1, nz)) { return depth; }
        if depth < SEARCH_DEPTH { best = best.min(drop_distance(world, nx, y, nz, fluid, depth + 1, i)); }
    }
    best
}

/// Still lava climbs a random path of up to two blocks and lights a fire next to something flammable.
fn ignite(world: &mut World, mut x: i32, mut y: i32, mut z: i32) {
    for _ in 0..world.rand.next_i32_bound(3) {
        x += world.rand.next_i32_bound(3) - 1;
        y += 1;
        z += world.rand.next_i32_bound(3) - 1;
        let id = world.block_id(x, y, z);
        if id == 0 {
            let near = [(-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0), (0, 1, 0)];
            if near.iter().any(|d| is_flammable(world.block_id(x + d.0, y + d.1, z + d.2))) {
                world.set_block_notify(x, y, z, FIRE, 0);
                return;
            }
        } else if material_blocks(id) {
            return;
        }
    }
}

/// Materials lava sets alight: wood, wool, leaves, TNT.
fn is_flammable(id: u8) -> bool {
    matches!(id, 5 | 17 | 18 | 25 | 26 | 35 | 46 | 47 | 53 | 54 | 58 | 63 | 64 | 68 | 72 | 84 | 85 | 95 | 96)
}

// SWARM-STUB: agent 8 (dimensions) has no "hot world" flag on World yet; the Nether needs `true` here.
fn world_is_hot(_world: &World) -> bool { false }

// --- current ---

/// Is the face at (x,y,z) looking towards `side` solid as seen from the fluid?
fn is_solid_side(world: &World, x: i32, y: i32, z: i32, fluid: Fluid, side: u8) -> bool {
    let id = world.block_id(x, y, z);
    if Fluid::of(id) == Some(fluid) || id == ICE { return false; }
    side == 1 || material_blocks(id)
}

/// Unit vector of the current at a fluid block (zero in a still pool).
pub fn flow_vector(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> Vec3d {
    let own = surface_at(world, x, y, z, fluid).unwrap_or(-1);
    let (mut vx, mut vy, mut vz) = (0.0f64, 0.0f64, 0.0f64);
    for (dx, dz) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
        let (nx, nz) = (x + dx, z + dz);
        let pull = match surface_at(world, nx, y, nz, fluid) {
            Some(level) => level - own,
            None if material_blocks(world.block_id(nx, y, nz)) => continue,
            None => match surface_at(world, nx, y - 1, nz, fluid) {
                Some(level) => level - (own - 8),
                None => continue,
            },
        };
        vx += (dx * pull) as f64;
        vz += (dz * pull) as f64;
    }
    if world.block_meta(x, y, z) >= 8 {
        let beside_wall = [(0, -1, 2), (0, 1, 3), (-1, 0, 4), (1, 0, 5)].iter().any(|&(dx, dz, side)| {
            is_solid_side(world, x + dx, y, z + dz, fluid, side) || is_solid_side(world, x + dx, y + 1, z + dz, fluid, side)
        });
        if beside_wall {
            (vx, vy, vz) = normalize(vx, vy, vz);
            vy -= 6.0;
        }
    }
    let (x, y, z) = normalize(vx, vy, vz);
    Vec3d { x, y, z }
}

/// Beta takes this length through a 32-bit square root.
fn normalize(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let len = (x * x + y * y + z * z).sqrt() as f32 as f64;
    if len < 1.0e-4 { (0.0, 0.0, 0.0) } else { (x / len, y / len, z / len) }
}

/// Angle of the surface texture, or -1000 when there is no horizontal current.
pub fn flow_angle(world: &World, x: i32, y: i32, z: i32, fluid: Fluid) -> f64 {
    let v = flow_vector(world, x, y, z, fluid);
    if v.x == 0.0 && v.z == 0.0 { -1000.0 } else { crate::math_helper::atan2(v.z, v.x) - std::f64::consts::FRAC_PI_2 }
}

/// Is the face towards the neighbour at (x,y,z) visible? `face` is the side of the fluid block.
pub fn face_visible(world: &World, x: i32, y: i32, z: i32, id: u8, face: u8) -> bool {
    let there = world.block_id(x, y, z);
    if Fluid::of(there) == Fluid::of(id) || there == ICE { return false; }
    face == 1 || !crate::block::redstone::is_opaque_cube(there)
}

/// Bubbling and lava sparks near the player. Uses `world.rand`: the caller puts a throwaway generator there first.
pub fn random_display_tick(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    match Fluid::of(id) {
        Some(Fluid::Water) if world.rand.next_i32_bound(64) == 0 => {
            if (1..8).contains(&world.block_meta(x, y, z)) {
                let (volume, pitch) = (world.rand.next_f32() * 0.25 + 0.75, world.rand.next_f32() + 0.5);
                world.play_sound((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64, "liquid.water", volume, pitch);
            }
        }
        Some(Fluid::Lava) if world.block_id(x, y + 1, z) == 0 && world.rand.next_i32_bound(100) == 0 => {
            let (px, pz) = ((x as f32 + world.rand.next_f32()) as f64, (z as f32 + world.rand.next_f32()) as f64);
            world.spawn_particle("lava", px, y as f64 + 1.0, pz, 0.0, 0.0, 0.0);
        }
        _ => {}
    }
}

// --- dispatch ---

struct Fluids;
pub static BEHAVIOR: &dyn Behavior = &Fluids;

impl Behavior for Fluids {
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) { on_neighbor_change(w, p.x, p.y, p.z, id) }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { update_tick(w, p.x, p.y, p.z, id) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { on_placed(w, p.x, p.y, p.z, id) }
    fn random_display_tick(&self, w: &mut World, p: BlockPos, id: u8) { random_display_tick(w, p.x, p.y, p.z, id) }
}
