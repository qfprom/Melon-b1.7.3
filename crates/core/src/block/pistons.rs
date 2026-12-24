//! Pistons: pushing up to twelve blocks, sticky pulling, the head block and blocks in motion.
//!
//! While something moves, its cell holds block 36 and a [`Piston`] tile entity says what it will become.
//! Metadata of a piston or head: facing (side number) in the low bits, bit 8 for "extended" on the base
//! and "sticky" on the head.

use crate::block::redstone::{block_action, clear, drop_block, is_replaceable, power_from, SIDES};
use crate::block::{info, Behavior, Push};
use crate::entity::Entity;
use crate::physics::Aabb;
use crate::tile_entity::{Piston, TileEntity};
use crate::world::World;
use crate::BlockPos;
use std::cell::Cell;

pub const STICKY_PISTON: u8 = 29;
pub const PISTON: u8 = 33;
pub const PISTON_HEAD: u8 = 34;
pub const MOVING_BLOCK: u8 = 36;

pub const PUSH_LIMIT: usize = 12;

const OBSIDIAN: u8 = 49;
const EXTENDED: u8 = 8;
const STICKY_HEAD: u8 = 8;

const EXTEND: i32 = 0;
const RETRACT: i32 = 1;

type Pos = (i32, i32, i32);

thread_local! {
    /// A piston type (plain, sticky) ignores neighbour changes while one of its kind is acting.
    /// Beta keeps one flag per block type, and an inner action clears it for the outer one too.
    static BUSY: Cell<[bool; 2]> = const { Cell::new([false; 2]) };

    /// Bounds each piston block type was last given. Beta keeps one box per type. A ray that meets a piston
    /// or head sets it to that block's shape, a collision search near one sets it back to a full cube, and
    /// the collision box of a *moving* piston or head is whatever was set last.
    static BOUNDS: Cell<[Aabb; 4]> = const { Cell::new([FULL; 4]) };
}

const FULL: Aabb = Aabb { min_x: 0.0, min_y: 0.0, min_z: 0.0, max_x: 1.0, max_y: 1.0, max_z: 1.0 };

fn bounds_slot(id: u8) -> Option<usize> { [STICKY_PISTON, PISTON, PISTON_HEAD, MOVING_BLOCK].iter().position(|&b| b == id) }

/// The remembered bounds of a piston block type.
pub(super) fn last_bounds(id: u8) -> Aabb { bounds_slot(id).map_or(FULL, |i| BOUNDS.get()[i]) }

fn remember_bounds(id: u8, b: Aabb) {
    let Some(i) = bounds_slot(id) else { return };
    let mut all = BOUNDS.get();
    all[i] = b;
    BOUNDS.set(all);
}

/// A collision search met a piston or head at rest.
pub(super) fn forget_bounds(id: u8) { remember_bounds(id, FULL); }

/// A ray is about to be tested against the block at `p`.
pub fn aimed_at(world: &World, p: BlockPos, id: u8) {
    if bounds_slot(id).is_none() { return; }
    if id != MOVING_BLOCK { return remember_bounds(id, crate::block::shape::bounds(world, p, id)); }
    let Some(b) = moving_bounds(world, p) else { return };
    if let Some(m) = world.tile_entities.moving(&(p.x, p.y, p.z)) {
        if bounds_slot(m.block).is_some() { remember_bounds(m.block, crate::block::shape::bounds(world, p, m.block)); }
    }
    remember_bounds(MOVING_BLOCK, b);
}

/// Forget what block types remember between calls, as if the game had just started.
pub fn reset_shared_state() {
    BUSY.set([false; 2]);
    BOUNDS.set([FULL; 4]);
}

fn set_busy(id: u8, on: bool) {
    let mut b = BUSY.get();
    b[(id == STICKY_PISTON) as usize] = on;
    BUSY.set(b);
}
fn is_busy(id: u8) -> bool { BUSY.get()[(id == STICKY_PISTON) as usize] }

pub fn is_piston(id: u8) -> bool { matches!(id, STICKY_PISTON | PISTON) }

pub fn facing(meta: u8) -> u8 { meta & 7 }
pub fn is_extended(meta: u8) -> bool { meta & EXTENDED != 0 }

fn step((x, y, z): Pos, facing: u8, n: i32) -> Pos {
    let (dx, dy, dz) = SIDES.get(facing as usize).copied().unwrap_or((0, 0, 0));
    (x + dx * n, y + dy * n, z + dz * n)
}
fn opposite(facing: u8) -> u8 { facing ^ 1 }
fn block_at(world: &World, p: Pos) -> u8 { world.block_id(p.0, p.1, p.2) }
fn meta_at(world: &World, p: Pos) -> u8 { world.block_meta(p.0, p.1, p.2) }

// --- blocks in motion ---

/// Put a moving block at its cell.
pub fn start_moving(world: &mut World, p: Pos, moving: Piston) {
    let here = block_at(world, p) == MOVING_BLOCK;
    world.tile_entities.add(p, TileEntity::Piston(moving), here);
}

/// One tick of the record `k`: two of half a block each, and the third stores the block.
pub(crate) fn tick_moving(world: &mut World, k: u32) {
    let Some((p, m)) = world.tile_entities.piston_mut(k) else { return };
    m.last_progress = m.progress;
    if m.last_progress >= 1.0 {
        let m = m.clone();
        push_entities(world, p, &m, 1.0, 0.25);
        arrive(world, k, p, &m);
        return;
    }
    m.progress = (m.progress + 0.5).min(1.0);
    if m.extending {
        let m = m.clone();
        push_entities(world, p, &m, m.progress, m.progress - m.last_progress + 0.0625);
    }
}

fn arrive(world: &mut World, k: u32, (x, y, z): Pos, m: &Piston) {
    world.tile_entities.remove(&(x, y, z));
    world.tile_entities.finish(k);
    if world.block_id(x, y, z) == MOVING_BLOCK { world.set_block_notify(x, y, z, m.block, m.meta); }
}

/// End the motion at once, when a piston turns round before the block arrived.
fn arrive_now(world: &mut World, k: u32) {
    let Some((p, m)) = world.tile_entities.piston_mut(k) else { return };
    if m.last_progress >= 1.0 { return; }
    (m.progress, m.last_progress) = (1.0, 1.0);
    let m = m.clone();
    arrive(world, k, p, &m);
}

/// The record of the block moving through a cell.
fn moving_key(world: &World, p: Pos) -> Option<u32> {
    world.tile_entities.key_at(&p).filter(|k| world.tile_entities.piston(*k).is_some())
}

fn push_entities(world: &mut World, p: Pos, m: &Piston, progress: f32, distance: f32) {
    let back = if m.extending { 1.0 - progress } else { progress - 1.0 };
    let Some(area) = swept_box(world, p, m, back) else { return };
    let (dx, dy, dz) = SIDES[m.facing as usize];
    let (dx, dy, dz) = ((distance * dx as f32) as f64, (distance * dy as f32) as f64, (distance * dz as f32) as f64);
    for id in world.entities_in_aabb(&area) {
        world.with_entity(id, |e, world| e.move_entity(world, dx, dy, dz));
    }
}

/// How far behind its cell the block was a tick ago, in blocks along the piston's direction.
fn lag(m: &Piston) -> f32 {
    let p = m.progress_at(0.0);
    if m.extending { 1.0 - p } else { p }
}

/// Collision box of the moving block, `back` blocks behind its cell.
fn swept_box(world: &World, (x, y, z): Pos, m: &Piston, back: f32) -> Option<Aabb> {
    if m.block == 0 || m.block == MOVING_BLOCK { return None; }
    let b = crate::block::shape::single_collision_box(world, BlockPos::new(x, y, z), m.block)?;
    let (dx, dy, dz) = SIDES[m.facing as usize];
    Some(b.offset(-((dx as f32 * back) as f64), -((dy as f32 * back) as f64), -((dz as f32 * back) as f64)))
}

/// Collision box of a cell something is moving through.
pub fn moving_collision_box(world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let m = world.tile_entities.moving(&(x, y, z))?;
    swept_box(world, (x, y, z), m, lag(m))
}

/// Bounds of a cell something is moving through, relative to the cell: those of the block inside, shifted.
fn moving_bounds(world: &World, p: BlockPos) -> Option<Aabb> {
    let m = world.tile_entities.moving(&(p.x, p.y, p.z))?;
    if m.block == 0 || m.block == MOVING_BLOCK { return None; }
    let (dx, dy, dz) = SIDES[m.facing as usize];
    let by = |d: i32| -((d as f32 * lag(m)) as f64);
    Some(crate::block::shape::bounds(world, p, m.block).offset(by(dx), by(dy), by(dz)))
}

// --- what can move ---

#[derive(PartialEq, Eq)]
enum Mobility { Moves, Breaks, Fixed }

fn mobility(id: u8) -> Mobility {
    let b = info(id);
    match b.push {
        _ if b.hardness < 0.0 => Mobility::Fixed,
        Push::Moves => Mobility::Moves,
        Push::Breaks => Mobility::Breaks,
        Push::Blocks => Mobility::Fixed,
    }
}

fn can_push(world: &World, p: Pos, id: u8, may_break: bool) -> bool {
    if id == OBSIDIAN { return false; }
    // A furnace that is just going on or off has no tile entity for a moment, and moves.
    if info(id).has_tile_entity && !world.tile_entities.just_taken(&p) { return false; }
    if is_piston(id) { return !is_extended(meta_at(world, p)); }
    match mobility(id) { Mobility::Moves => true, Mobility::Breaks => may_break, Mobility::Fixed => false }
}

/// The free or breakable cell that ends the row in front of the piston, or None when it is stuck.
fn end_of_row(world: &World, base: Pos, facing: u8) -> Option<Pos> {
    let mut p = step(base, facing, 1);
    for pushed in 0.. {
        if p.1 <= 0 || p.1 >= 127 { return None; }
        let id = block_at(world, p);
        if id == 0 { break; }
        if !can_push(world, p, id, true) { return None; }
        if mobility(id) == Mobility::Breaks { break; }
        if pushed == PUSH_LIMIT { return None; }
        p = step(p, facing, 1);
    }
    Some(p)
}

// --- the piston ---

/// Power from any side but the front. A piston also feels power meant for the block above it.
fn has_power(world: &World, (x, y, z): Pos, facing: u8) -> bool {
    let sees = |dx: i32, dy: i32, dz: i32, side: u8| power_from(world, x + dx, y + dy, z + dz, side);
    SIDES.iter().zip(0u8..).any(|(d, side)| side != facing && sees(d.0, d.1, d.2, side))
        || sees(0, 0, 0, 0)
        || SIDES.iter().zip(0u8..).skip(1).any(|(d, side)| sees(d.0, d.1 + 1, d.2, side))
}

/// Start extending or retracting if the power changed.
fn check_power(world: &mut World, x: i32, y: i32, z: i32) {
    let meta = world.block_meta(x, y, z);
    let facing = facing(meta);
    let on = has_power(world, (x, y, z), facing);
    if meta == 7 { return; }
    if on && !is_extended(meta) {
        if end_of_row(world, (x, y, z), facing).is_some() {
            world.set_meta_raw(x, y, z, facing | EXTENDED);
            block_action(world, x, y, z, EXTEND, facing as i32);
        }
    } else if !on && is_extended(meta) {
        world.set_meta_raw(x, y, z, facing);
        block_action(world, x, y, z, RETRACT, facing as i32);
    }
}

/// The piston action arrived: move the blocks.
pub fn on_block_action(world: &mut World, x: i32, y: i32, z: i32, id: u8, action: i32, facing: i32) {
    if !is_piston(id) { return; }
    let facing = (facing & 7) as u8;
    set_busy(id, true);
    if action == EXTEND {
        if extend(world, (x, y, z), id, facing) {
            world.set_meta_notify(x, y, z, facing | EXTENDED);
            let pitch = world.rand.next_f32() * 0.25 + 0.6;
            sound(world, (x, y, z), "tile.piston.out", pitch);
        }
    } else if action == RETRACT {
        retract(world, (x, y, z), id, facing);
    }
    set_busy(id, false);
}

fn sound(world: &mut World, (x, y, z): Pos, name: &'static str, pitch: f32) {
    world.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, name, 0.5, pitch);
}

fn put_moving(world: &mut World, (x, y, z): Pos, m: Piston, cell_meta: u8) {
    world.set_block_raw(x, y, z, MOVING_BLOCK, cell_meta);
    start_moving(world, (x, y, z), m);
}

fn extend(world: &mut World, base: Pos, id: u8, facing: u8) -> bool {
    let Some(mut p) = end_of_row(world, base, facing) else { return false };
    let last = block_at(world, p);
    if last != 0 {
        let meta = meta_at(world, p);
        drop_block(world, p.0, p.1, p.2, last, meta);
        clear(world, p.0, p.1, p.2);
    }
    // Far end first, each cell takes the block behind it. The cell in front of the piston gets the head.
    while p != base {
        let behind = step(p, facing, -1);
        let (moved, meta) = (block_at(world, behind), meta_at(world, behind));
        if behind == base && moved == id {
            let head = facing | if id == STICKY_PISTON { STICKY_HEAD } else { 0 };
            put_moving(world, p, Piston::new(PISTON_HEAD, head, facing, true, false), head);
        } else {
            put_moving(world, p, Piston::new(moved, meta, facing, true, false), meta);
        }
        p = behind;
    }
    true
}

fn retract(world: &mut World, base: Pos, id: u8, facing: u8) {
    let head = step(base, facing, 1);
    if let Some(k) = moving_key(world, head) { arrive_now(world, k); }
    put_moving(world, base, Piston::new(id, facing, facing, false, true), facing);

    let mut heard_at = base;
    if id == STICKY_PISTON && finish_push(world, step(base, facing, 2), facing) {
        // The block was still on its way out: it stays where it was going, and so does the head.
    } else {
        // What the piston's own changes set off reaches it again, so it may answer to them.
        let far = step(base, facing, 2);
        let (far_id, far_meta) = (block_at(world, far), meta_at(world, far));
        if id == STICKY_PISTON && can_pull(world, far, far_id) {
            set_busy(id, false);
            clear(world, far.0, far.1, far.2);
            set_busy(id, true);
            put_moving(world, head, Piston::new(far_id, far_meta, facing, false, false), far_meta);
            heard_at = head;
        } else {
            set_busy(id, false);
            clear(world, head.0, head.1, head.2);
            set_busy(id, true);
        }
    }
    let pitch = world.rand.next_f32() * 0.15 + 0.6;
    sound(world, heard_at, "tile.piston.in", pitch);
}

/// If a block is still being pushed into this cell in the piston's direction, put it down at once.
fn finish_push(world: &mut World, p: Pos, facing: u8) -> bool {
    if block_at(world, p) != MOVING_BLOCK { return false; }
    let Some(k) = moving_key(world, p) else { return false };
    if !world.tile_entities.piston(k).is_some_and(|(_, m)| m.facing == facing && m.extending) { return false; }
    arrive_now(world, k);
    true
}

fn can_pull(world: &World, p: Pos, id: u8) -> bool {
    id != 0 && can_push(world, p, id, false) && (mobility(id) == Mobility::Moves || is_piston(id))
}

/// Side a piston faces when placed: towards the player, or up/down when he stands close and looks from
/// above or below. `player_y` is the entity's own position and `y_offset` its eye offset.
pub fn facing_for_placer(x: i32, y: i32, z: i32, player: (f64, f64, f64), y_offset: f32, yaw: f32) -> u8 {
    let near = |a: f64, b: i32| (a as f32 - b as f32).abs() < 2.0;
    if near(player.0, x) && near(player.2, z) {
        let eye = player.1 + 1.82 - y_offset as f64;
        if eye - y as f64 > 2.0 { return 1; }
        if y as f64 - eye > 0.0 { return 0; }
    }
    [2, 5, 3, 4][crate::block::redstone::quarter(yaw) as usize]
}

// --- hooks ---

// On a joined client pistons wait for the server, which sends their moves as block actions.

pub fn on_placed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    if is_piston(id) && !world.remote && !world.tile_entities.contains_key(&(x, y, z)) { check_power(world, x, y, z); }
}

pub fn on_placed_by(world: &mut World, x: i32, y: i32, z: i32, id: u8, player: (f64, f64, f64), y_offset: f32, yaw: f32) {
    if !is_piston(id) { return; }
    let facing = facing_for_placer(x, y, z, player, y_offset, yaw);
    world.set_meta_notify(x, y, z, facing);
    if !world.remote { check_power(world, x, y, z); }
}

pub fn on_neighbor_change(world: &mut World, x: i32, y: i32, z: i32, id: u8, from: u8) {
    match id {
        STICKY_PISTON | PISTON => if !world.remote && !is_busy(id) { check_power(world, x, y, z); },
        PISTON_HEAD => {
            let base = step((x, y, z), facing(world.block_meta(x, y, z)), -1);
            let there = block_at(world, base);
            if is_piston(there) {
                on_neighbor_change(world, base.0, base.1, base.2, there, from);
            } else {
                clear(world, x, y, z);
            }
        }
        _ => {}
    }
}

pub fn on_removed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    match id {
        // Breaking the head breaks the piston behind it.
        PISTON_HEAD => {
            let base = step((x, y, z), opposite(facing(world.block_meta(x, y, z))), 1);
            let (there, meta) = (block_at(world, base), meta_at(world, base));
            if is_piston(there) && is_extended(meta) {
                drop_block(world, base.0, base.1, base.2, there, meta);
                clear(world, base.0, base.1, base.2);
            }
        }
        MOVING_BLOCK => match moving_key(world, (x, y, z)) {
            Some(k) => arrive_now(world, k),
            None => { world.tile_entities.remove(&(x, y, z)); }
        },
        _ => {}
    }
}

/// Clicking a moving-block cell that lost its record removes it.
pub fn on_activated(world: &mut World, x: i32, y: i32, z: i32, id: u8) -> bool {
    if id != MOVING_BLOCK || world.remote || world.tile_entities.contains_key(&(x, y, z)) { return false; }
    clear(world, x, y, z);
    true
}

// --- dispatch ---

struct Pistons;
pub static BEHAVIOR: &dyn Behavior = &Pistons;

impl Behavior for Pistons {
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) { on_neighbor_change(w, p.x, p.y, p.z, id, from) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { on_placed(w, p.x, p.y, p.z, id) }
    fn on_placed_by(&self, w: &mut World, p: BlockPos, id: u8, placer: &Entity) {
        on_placed_by(w, p.x, p.y, p.z, id, (placer.x, placer.y, placer.z), placer.y_offset, placer.yaw)
    }
    fn on_removed(&self, w: &mut World, p: BlockPos, id: u8) { on_removed(w, p.x, p.y, p.z, id) }
    fn on_activated(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) -> bool { on_activated(w, p.x, p.y, p.z, id) }
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool { is_piston(id) && is_replaceable(w.block_id(p.x, p.y, p.z)) }
    fn on_block_action(&self, w: &mut World, p: BlockPos, id: u8, a: i32, b: i32) { on_block_action(w, p.x, p.y, p.z, id, a, b) }
    /// A cell in motion drops the block inside it. A head drops nothing: its piston does.
    fn drop_items(&self, w: &mut World, p: BlockPos, id: u8, _: u8, _: f32) -> bool {
        if id == MOVING_BLOCK {
            if let Some((id, meta)) = w.tile_entities.moving(&(p.x, p.y, p.z)).map(|m| (m.block, m.meta)) {
                drop_block(w, p.x, p.y, p.z, id, meta);
            }
        }
        matches!(id, MOVING_BLOCK | PISTON_HEAD)
    }
    fn collision_override(&self, w: &World, p: BlockPos, id: u8) -> Option<Vec<Aabb>> {
        (id == MOVING_BLOCK).then(|| moving_collision_box(w, p.x, p.y, p.z).into_iter().collect())
    }
    fn bounds_override(&self, w: &World, p: BlockPos, id: u8) -> Option<Aabb> {
        (id == MOVING_BLOCK).then(|| moving_bounds(w, p).unwrap_or_else(|| last_bounds(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    fn world() -> World {
        let mut w = World::with_seed(0);
        for cx in -1..2 { for cz in -1..2 { w.put_chunk(Chunk::new(cx, cz)); } }
        w
    }

    fn moving(w: &World) -> Vec<((i32, i32, i32), u8)> { w.tile_entities.all_moving().map(|(p, m)| (p, m.block)).collect() }

    /// The jar comparison is tools/test_pistons_parity.py. This guards the save and unload side of it.
    #[test]
    fn moving_blocks_leave_with_their_chunk_and_come_back() {
        let mut w = world();
        w.set_block_notify(5, 64, 5, 5, 0);
        w.set_block_raw(4, 64, 5, STICKY_PISTON, 5);
        w.set_block_raw(4, 63, 6, 1, 0);
        w.set_block_raw(4, 64, 6, crate::block::redstone::TORCH_ON, 5); // or it would pull back at once
        w.notify_block(4, 64, 5, crate::block::redstone::TORCH_ON);
        assert_eq!(moving(&w), [((6, 64, 5), 5), ((5, 64, 5), PISTON_HEAD)]);
        w.tick_tile_entities();
        assert!(w.tile_entities.take_chunk(1, 0).is_empty());
        let bundle = w.unload_chunk(0, 0).unwrap();
        assert_eq!((bundle.tile_entities.len(), moving(&w).len()), (2, 0));
        w.tick_tile_entities(); // Beta forgets them if they come back before the next pass
        w.insert_loaded(bundle);
        assert_eq!(moving(&w).len(), 2);
        for _ in 0..3 { w.tick_tile_entities(); }
        assert_eq!((w.block_id(5, 64, 5), w.block_id(6, 64, 5)), (PISTON_HEAD, 5));
        assert!(moving(&w).is_empty());
    }
}
