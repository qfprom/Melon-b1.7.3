//! Pistons: pushing up to twelve blocks, sticky pulling, the head block and blocks in motion.
//!
//! While something moves, its cell holds block 36 and a [`MovingBlock`] record says what it will become.
//! Metadata of a piston or head: facing (side number) in the low bits, bit 8 for "extended" on the base
//! and "sticky" on the head.

use crate::block::redstone::{block_action, clear, drop_block, is_replaceable, power_from, SIDES};
use crate::block::{info, Behavior, Push};
use crate::entity::Entity;
use crate::physics::Aabb;
use crate::tile_entity::Piston;
use crate::world::World;
use crate::BlockPos;
use std::cell::Cell;
use std::collections::HashMap;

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
}

/// Clear the "acting" flags, as if the game had just started.
pub fn reset_shared_state() { BUSY.set([false; 2]); }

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

/// A block on its way into the cell at `pos`.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingBlock {
    pub pos: Pos,
    pub id: u8,
    pub meta: u8,
    /// The way the piston faces. Blocks travel that way when extending and against it otherwise.
    pub facing: u8,
    pub extending: bool,
    /// This is the piston itself pulling its head back in.
    pub is_base: bool,
    pub progress: f32,
    pub last_progress: f32,
    done: bool,
}

impl MovingBlock {
    pub fn new(pos: Pos, id: u8, meta: u8, facing: u8, extending: bool, is_base: bool) -> Self {
        Self { pos, id, meta, facing, extending, is_base, progress: 0.0, last_progress: 0.0, done: false }
    }

    /// Continue from a save, which holds one progress value (0, 0.5 or 1).
    pub fn at_progress(self, progress: f32) -> Self { Self { progress, last_progress: progress, ..self } }

    /// The record of a saved tile entity.
    pub fn from_tile(pos: Pos, t: &Piston) -> Self {
        Self::new(pos, t.block, t.meta, t.facing, t.extending, t.is_base).at_progress(t.last_progress)
    }

    /// The tile entity to save for this record.
    pub fn to_tile(&self) -> Piston {
        Piston {
            block: self.id, meta: self.meta, facing: self.facing, extending: self.extending, is_base: self.is_base,
            progress: self.progress, last_progress: self.last_progress,
        }
    }

    pub fn progress_at(&self, partial: f32) -> f32 {
        self.last_progress + (self.progress - self.last_progress) * partial.min(1.0)
    }

    /// Where to draw the block relative to its cell.
    pub fn offset(&self, partial: f32) -> (f32, f32, f32) {
        let p = self.progress_at(partial);
        let back = if self.extending { p - 1.0 } else { 1.0 - p };
        let (dx, dy, dz) = SIDES[self.facing as usize];
        (back * dx as f32, back * dy as f32, back * dz as f32)
    }
}

/// All blocks in motion, in the order they started: they also arrive in that order.
///
/// A record started while the list is being ticked joins it only after the pass, and until then nobody
/// can find it by position. Pistons that trigger each other depend on that.
#[derive(Debug, Clone, Default)]
pub struct MovingBlocks {
    records: HashMap<u32, MovingBlock>,
    order: Vec<u32>,
    late: Vec<u32>,
    at: HashMap<Pos, u32>,
    ticking: bool,
    next: u32,
}

impl MovingBlocks {
    pub fn iter(&self) -> impl Iterator<Item = &MovingBlock> {
        self.order.iter().chain(&self.late).filter_map(|k| self.records.get(k)).filter(|m| !m.done)
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Option<&MovingBlock> {
        self.at.get(&(x, y, z)).and_then(|k| self.records.get(k)).filter(|m| !m.done)
    }

    /// Take out everything in a chunk that is being unloaded.
    pub fn take_chunk(&mut self, cx: i32, cz: i32) -> Vec<MovingBlock> {
        let inside = |p: &Pos| p.0 >> 4 == cx && p.2 >> 4 == cz;
        let keys: Vec<u32> = self.at.iter().filter(|(p, _)| inside(p)).map(|(_, k)| *k).collect();
        let mut out: Vec<(u32, MovingBlock)> = keys.into_iter()
            .filter_map(|k| self.records.get(&k).filter(|m| !m.done).map(|m| (k, m.clone()))).collect();
        out.sort_by_key(|(k, _)| *k);
        self.at.retain(|p, _| !inside(p));
        self.order.retain(|k| !self.records.get(k).is_some_and(|m| inside(&m.pos)));
        self.records.retain(|_, m| !inside(&m.pos));
        out.into_iter().map(|(_, m)| m).collect()
    }

    fn find(&mut self, p: Pos) -> Option<u32> {
        let k = *self.at.get(&p)?;
        if self.records.get(&k).is_some_and(|m| !m.done) { return Some(k); }
        self.at.remove(&p);
        None
    }

    fn finish(&mut self, k: u32) { if let Some(m) = self.records.get_mut(&k) { m.done = true; } }

    /// Forget the record at a cell.
    fn remove(&mut self, p: Pos) {
        let found = self.find(p);
        if let (Some(k), true) = (found, self.ticking) { return self.finish(k); }
        if let Some(k) = found { self.order.retain(|o| *o != k); }
        if let Some(k) = self.at.remove(&p) { self.finish(k); }
        self.collect();
    }

    /// Drop records nothing refers to any more.
    fn collect(&mut self) {
        let Self { records, order, late, at, .. } = self;
        records.retain(|k, m| !m.done || order.contains(k) || late.contains(k) || at.values().any(|v| v == k));
    }
}

/// Put a record at its cell. Also for loading a save.
pub fn start_moving(world: &mut World, moving: MovingBlock) {
    let here = block_at(world, moving.pos) == MOVING_BLOCK;
    let list = &mut world.moving_blocks;
    let k = list.next;
    list.next = list.next.wrapping_add(1);
    let pos = moving.pos;
    list.records.insert(k, moving);
    if list.ticking {
        list.late.push(k);
    } else {
        list.order.push(k);
        if here { list.at.insert(pos, k); }
    }
}

/// Advance every moving block by one tick. The world calls this with the other tile entities.
pub fn tick_moving_blocks(world: &mut World) {
    if world.moving_blocks.order.is_empty() && world.moving_blocks.late.is_empty() { return; }
    world.moving_blocks.ticking = true;
    let mut i = 0;
    while i < world.moving_blocks.order.len() {
        let k = world.moving_blocks.order[i];
        if !is_done(world, k) { tick_one(world, k); }
        if is_done(world, k) {
            world.moving_blocks.order.remove(i);
            let list = &mut world.moving_blocks;
            if let Some(pos) = list.records.get(&k).map(|m| m.pos) {
                if let Some(there) = list.at.remove(&pos) { list.finish(there); }
            }
        } else {
            i += 1;
        }
    }
    world.moving_blocks.ticking = false;
    for k in std::mem::take(&mut world.moving_blocks.late) {
        if is_done(world, k) { continue; }
        let Some(pos) = world.moving_blocks.records.get(&k).map(|m| m.pos) else { continue };
        world.moving_blocks.order.push(k);
        if block_at(world, pos) == MOVING_BLOCK { world.moving_blocks.at.insert(pos, k); }
    }
    world.moving_blocks.collect();
}

fn is_done(world: &World, k: u32) -> bool { world.moving_blocks.records.get(&k).is_none_or(|m| m.done) }

/// Two ticks of half a block each, and the third stores the block.
fn tick_one(world: &mut World, k: u32) {
    let Some(m) = world.moving_blocks.records.get_mut(&k) else { return };
    m.last_progress = m.progress;
    if m.last_progress >= 1.0 {
        let m = m.clone();
        push_entities(world, &m, 1.0, 0.25);
        arrive(world, k, &m);
        return;
    }
    m.progress = (m.progress + 0.5).min(1.0);
    if m.extending {
        let m = m.clone();
        push_entities(world, &m, m.progress, m.progress - m.last_progress + 0.0625);
    }
}

fn arrive(world: &mut World, k: u32, m: &MovingBlock) {
    world.moving_blocks.remove(m.pos);
    world.moving_blocks.finish(k);
    let (x, y, z) = m.pos;
    if world.block_id(x, y, z) == MOVING_BLOCK { world.set_block_notify(x, y, z, m.id, m.meta); }
}

/// End the motion at once, when a piston turns round before the block arrived.
fn arrive_now(world: &mut World, k: u32) {
    let Some(m) = world.moving_blocks.records.get_mut(&k) else { return };
    if m.last_progress >= 1.0 { return; }
    (m.progress, m.last_progress) = (1.0, 1.0);
    let m = m.clone();
    arrive(world, k, &m);
}

fn push_entities(world: &mut World, m: &MovingBlock, progress: f32, distance: f32) {
    let back = if m.extending { 1.0 - progress } else { progress - 1.0 };
    let Some(area) = swept_box(world, m, back) else { return };
    let (dx, dy, dz) = SIDES[m.facing as usize];
    let (dx, dy, dz) = ((distance * dx as f32) as f64, (distance * dy as f32) as f64, (distance * dz as f32) as f64);
    for id in world.entities_in_aabb(&area) {
        world.with_entity(id, |e, world| e.move_entity(world, dx, dy, dz));
    }
}

/// How far behind its cell the block was a tick ago, in blocks along the piston's direction.
fn lag(m: &MovingBlock) -> f32 {
    let p = m.progress_at(0.0);
    if m.extending { 1.0 - p } else { p }
}

/// Collision box of the moving block, `back` blocks behind its cell.
fn swept_box(world: &World, m: &MovingBlock, back: f32) -> Option<Aabb> {
    if m.id == 0 || m.id == MOVING_BLOCK { return None; }
    let (x, y, z) = m.pos;
    let b = crate::block::shape::single_collision_box(world, BlockPos::new(x, y, z), m.id)?;
    let (dx, dy, dz) = SIDES[m.facing as usize];
    Some(b.offset(-((dx as f32 * back) as f64), -((dy as f32 * back) as f64), -((dz as f32 * back) as f64)))
}

/// Collision box of a cell something is moving through.
pub fn moving_collision_box(world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let m = world.moving_blocks.get(x, y, z)?;
    swept_box(world, m, lag(m))
}

/// Bounds of a cell something is moving through, relative to the cell: those of the block inside, shifted.
fn moving_bounds(world: &World, p: BlockPos) -> Option<Aabb> {
    let m = world.moving_blocks.get(p.x, p.y, p.z)?;
    if m.id == 0 || m.id == MOVING_BLOCK { return None; }
    let (dx, dy, dz) = SIDES[m.facing as usize];
    let by = |d: i32| -((d as f32 * lag(m)) as f64);
    Some(crate::block::shape::bounds(world, p, m.id).offset(by(dx), by(dy), by(dz)))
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
    if id == OBSIDIAN || info(id).has_tile_entity { return false; }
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

fn put_moving(world: &mut World, m: MovingBlock, cell_meta: u8) {
    let (x, y, z) = m.pos;
    world.set_block_raw(x, y, z, MOVING_BLOCK, cell_meta);
    start_moving(world, m);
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
            put_moving(world, MovingBlock::new(p, PISTON_HEAD, head, facing, true, false), head);
        } else {
            put_moving(world, MovingBlock::new(p, moved, meta, facing, true, false), meta);
        }
        p = behind;
    }
    true
}

fn retract(world: &mut World, base: Pos, id: u8, facing: u8) {
    let head = step(base, facing, 1);
    if let Some(k) = world.moving_blocks.find(head) { arrive_now(world, k); }
    put_moving(world, MovingBlock::new(base, id, facing, facing, false, true), facing);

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
            put_moving(world, MovingBlock::new(head, far_id, far_meta, facing, false, false), far_meta);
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
    let Some(k) = world.moving_blocks.find(p) else { return false };
    if !world.moving_blocks.records.get(&k).is_some_and(|m| m.facing == facing && m.extending) { return false; }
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

pub fn on_placed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    if is_piston(id) && world.moving_blocks.find((x, y, z)).is_none() { check_power(world, x, y, z); }
}

pub fn on_placed_by(world: &mut World, x: i32, y: i32, z: i32, id: u8, player: (f64, f64, f64), y_offset: f32, yaw: f32) {
    if !is_piston(id) { return; }
    let facing = facing_for_placer(x, y, z, player, y_offset, yaw);
    world.set_meta_notify(x, y, z, facing);
    check_power(world, x, y, z);
}

pub fn on_neighbor_change(world: &mut World, x: i32, y: i32, z: i32, id: u8, from: u8) {
    match id {
        STICKY_PISTON | PISTON if !is_busy(id) => check_power(world, x, y, z),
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
        MOVING_BLOCK => match world.moving_blocks.find((x, y, z)) {
            Some(k) => arrive_now(world, k),
            None => world.moving_blocks.remove((x, y, z)),
        },
        _ => {}
    }
}

/// Clicking a moving-block cell that lost its record removes it.
pub fn on_activated(world: &mut World, x: i32, y: i32, z: i32, id: u8) -> bool {
    if id != MOVING_BLOCK || world.moving_blocks.find((x, y, z)).is_some() { return false; }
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
            if let Some((id, meta)) = w.moving_blocks.get(p.x, p.y, p.z).map(|m| (m.id, m.meta)) {
                drop_block(w, p.x, p.y, p.z, id, meta);
            }
        }
        matches!(id, MOVING_BLOCK | PISTON_HEAD)
    }
    fn collision_override(&self, w: &World, p: BlockPos, id: u8) -> Option<Vec<Aabb>> {
        (id == MOVING_BLOCK).then(|| moving_collision_box(w, p.x, p.y, p.z).into_iter().collect())
    }
    fn bounds_override(&self, w: &World, p: BlockPos, id: u8) -> Option<Aabb> {
        if id == MOVING_BLOCK { moving_bounds(w, p) } else { None }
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

    /// The jar comparison is tools/test_pistons_parity.py. This guards the save and unload side of it.
    #[test]
    fn moving_blocks_leave_with_their_chunk_and_come_back() {
        let mut w = world();
        w.set_block_notify(5, 64, 5, 5, 0);
        w.set_block_raw(4, 64, 5, STICKY_PISTON, 5);
        w.set_block_raw(4, 63, 6, 1, 0);
        w.set_block_raw(4, 64, 6, crate::block::redstone::TORCH_ON, 5); // or it would pull back at once
        w.notify_block(4, 64, 5, crate::block::redstone::TORCH_ON);
        assert_eq!(w.moving_blocks.iter().map(|m| (m.pos, m.id)).collect::<Vec<_>>(), [((6, 64, 5), 5), ((5, 64, 5), PISTON_HEAD)]);
        tick_moving_blocks(&mut w);
        assert!(w.moving_blocks.take_chunk(1, 0).is_empty());
        let saved = w.moving_blocks.take_chunk(0, 0);
        assert_eq!((saved.len(), w.moving_blocks.iter().count()), (2, 0));
        for m in saved { start_moving(&mut w, MovingBlock::from_tile(m.pos, &m.to_tile())); }
        for _ in 0..3 { tick_moving_blocks(&mut w); }
        assert_eq!((w.block_id(5, 64, 5), w.block_id(6, 64, 5)), (PISTON_HEAD, 5));
        assert_eq!(w.moving_blocks.iter().count(), 0);
    }

    /// Unloading and saving go through the chunk bundle, where moving blocks are tile entities.
    #[test]
    fn moving_blocks_travel_in_the_chunk_bundle() {
        let mut w = world();
        w.set_block_raw(6, 64, 5, MOVING_BLOCK, 0);
        start_moving(&mut w, MovingBlock::new((6, 64, 5), 5, 0, 5, true, false));
        tick_moving_blocks(&mut w);
        let bundle = w.unload_chunk(0, 0).unwrap();
        assert_eq!((bundle.tile_entities.len(), w.moving_blocks.iter().count()), (1, 0));
        w.insert_loaded(bundle);
        let m = w.moving_blocks.get(6, 64, 5).expect("the record is back");
        assert_eq!((m.id, m.facing, m.progress), (5, 5, 0.0));
        for _ in 0..3 { tick_moving_blocks(&mut w); }
        assert_eq!(w.block_id(6, 64, 5), 5);
    }
}
