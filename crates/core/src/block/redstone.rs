//! Redstone: power queries, wire, torches, repeaters, levers, buttons, pressure plates and ore.
//!
//! Sides are numbered 0 down, 1 up, 2 -z, 3 +z, 4 -x, 5 +x. Asking a block whether it powers side `s`
//! means: does it power the block that sees it when looking in direction `s`.

use crate::block::attached::{flame_position, Torch};
use crate::block::{info, is_opaque_cube, Behavior};
use crate::entity::Entity;
use crate::events::Event;
use crate::physics::Aabb;
use crate::world::World;
use crate::BlockPos;
use std::cell::{Cell, RefCell};

pub const WIRE: u8 = 55;
pub const ORE: u8 = 73;
pub const ORE_LIT: u8 = 74;
pub const LEVER: u8 = 69;
pub const STONE_PLATE: u8 = 70;
pub const WOODEN_PLATE: u8 = 72;
pub const TORCH_OFF: u8 = 75;
pub const TORCH_ON: u8 = 76;
pub const BUTTON: u8 = 77;
pub const REPEATER_OFF: u8 = 93;
pub const REPEATER_ON: u8 = 94;

const DETECTOR_RAIL: u8 = 28;

type Pos = (i32, i32, i32);
/// The cell on each side, in side order.
pub(crate) const SIDES: [Pos; 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
/// Horizontal neighbours in the order wire looks at them.
const AROUND: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
/// Which horizontal neighbour a wall-mounted block hangs on, by metadata 1..=4.
const WALLS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

pub fn tick_rate(id: u8) -> i32 {
    match id { TORCH_OFF | TORCH_ON => 2, BUTTON | STONE_PLATE | WOODEN_PLATE => 20, _ => 10 }
}

// --- block facts the circuits need ---

/// A full solid cube. Only these carry power through and hold wire, torches and rails.
pub fn is_normal_cube(id: u8) -> bool { info(id).solid_cube() }

pub(crate) fn normal_at(world: &World, x: i32, y: i32, z: i32) -> bool { is_normal_cube(world.block_id(x, y, z)) }

/// Can a new block replace this one without breaking it (air, fluids, fire, snow layer)?
pub(crate) fn is_replaceable(id: u8) -> bool { info(id).material.is_replaceable() }

/// Set to air and tell the neighbours. Air stays untouched whatever its metadata says.
pub(crate) fn clear(world: &mut World, x: i32, y: i32, z: i32) -> bool {
    world.set_block_id_notify(x, y, z, 0)
}

/// Swap the block ID, with metadata 0.
fn set_id(world: &mut World, x: i32, y: i32, z: i32, id: u8) -> bool {
    world.set_block_id_notify(x, y, z, id)
}

/// Drop what breaking the block gives. Does not remove it.
pub(crate) fn drop_block(world: &mut World, x: i32, y: i32, z: i32, id: u8, meta: u8) {
    crate::block::drop_items(world, x, y, z, id, meta, 1.0);
}

/// Drop the block with its current metadata and remove it.
pub(crate) fn pop_off(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let meta = world.block_meta(x, y, z);
    drop_block(world, x, y, z, id, meta);
    clear(world, x, y, z);
}

fn click(world: &mut World, x: i32, y: i32, z: i32, height: f64, on: bool) {
    let pitch = if on { 0.6 } else { 0.5 };
    world.play_sound(x as f64 + 0.5, y as f64 + height, z as f64 + 0.5, "random.click", 0.3, pitch);
}

fn mark_changed(world: &mut World, x: i32, y: i32, z: i32) { world.events.push(Event::BlockChanged { x, y, z }); }

/// Send a note block or piston action. It runs at once and the event goes to clients.
pub(crate) fn block_action(world: &mut World, x: i32, y: i32, z: i32, a: i32, b: i32) {
    world.events.push(Event::BlockAction { x, y, z, a, b });
    let id = world.block_id(x, y, z);
    if id != 0 { crate::block::on_block_action(world, x, y, z, id, a, b); }
}

// --- power queries ---

/// Can this block type give power at all? Its neighbours only re-check their power for such blocks.
pub fn can_provide_power(id: u8) -> bool { info(id).provides_power }

/// Power given straight to a neighbour (wire or a device) that looks at this block along `side`.
pub fn is_providing_weak_power(world: &World, x: i32, y: i32, z: i32, id: u8, side: u8) -> bool {
    weak(world, x, y, z, id, side, true)
}

/// Power that also passes through the solid block next to it.
pub fn is_providing_strong_power(world: &World, x: i32, y: i32, z: i32, id: u8, side: u8) -> bool {
    strong(world, x, y, z, id, side, true)
}

/// `wires` is false while a wire works out its own level: then no wire counts as power.
fn weak(world: &World, x: i32, y: i32, z: i32, id: u8, side: u8, wires: bool) -> bool {
    let meta = world.block_meta(x, y, z);
    match id {
        LEVER | BUTTON | DETECTOR_RAIL => meta & 8 != 0,
        STONE_PLATE | WOODEN_PLATE => meta > 0,
        TORCH_ON => !matches!((meta, side), (5, 1) | (4, 2) | (3, 3) | (2, 4) | (1, 5)),
        REPEATER_ON => side == [3, 4, 2, 5][(meta & 3) as usize],
        WIRE => wires && meta > 0 && wire_powers_side(world, x, y, z, side),
        _ => false,
    }
}

fn strong(world: &World, x: i32, y: i32, z: i32, id: u8, side: u8, wires: bool) -> bool {
    let meta = world.block_meta(x, y, z);
    match id {
        WIRE | REPEATER_ON => weak(world, x, y, z, id, side, wires),
        TORCH_ON => side == 0 && weak(world, x, y, z, id, side, wires),
        LEVER | BUTTON => meta & 8 != 0 && match meta & 7 {
            6 => id == LEVER && side == 1,
            hold @ 1..=5 => side == 6 - hold,
            _ => false,
        },
        STONE_PLATE | WOODEN_PLATE => meta != 0 && side == 1,
        DETECTOR_RAIL => meta & 8 != 0 && side == 1,
        _ => false,
    }
}

/// Is a cube at this cell strongly powered from any side?
pub fn is_strongly_powered(world: &World, x: i32, y: i32, z: i32) -> bool { cube_powered(world, x, y, z, true) }

fn cube_powered(world: &World, x: i32, y: i32, z: i32, wires: bool) -> bool {
    SIDES.iter().zip(0u8..).any(|(d, side)| {
        let (nx, ny, nz) = (x + d.0, y + d.1, z + d.2);
        strong(world, nx, ny, nz, world.block_id(nx, ny, nz), side, wires)
    })
}

/// Power coming out of this cell towards a block that looks at it along `side`. A solid cube passes
/// on strong power from any direction; other blocks give what they provide themselves.
pub fn power_from(world: &World, x: i32, y: i32, z: i32, side: u8) -> bool { emits(world, x, y, z, side, true) }

fn emits(world: &World, x: i32, y: i32, z: i32, side: u8, wires: bool) -> bool {
    let id = world.block_id(x, y, z);
    if is_normal_cube(id) { cube_powered(world, x, y, z, wires) } else { weak(world, x, y, z, id, side, wires) }
}

/// Does anything around this cell power it?
pub fn is_powered(world: &World, x: i32, y: i32, z: i32) -> bool { powered(world, x, y, z, true) }

fn powered(world: &World, x: i32, y: i32, z: i32, wires: bool) -> bool {
    SIDES.iter().zip(0u8..).any(|(d, side)| emits(world, x + d.0, y + d.1, z + d.2, side, wires))
}

/// Does wire join up with this cell? `from` is the direction of travel (0 +z, 1 -x, 2 -z, 3 +x), or
/// -1 when looking up or down a step.
pub fn wire_connects_to(world: &World, x: i32, y: i32, z: i32, from: i32) -> bool {
    match world.block_id(x, y, z) {
        WIRE => true,
        REPEATER_OFF | REPEATER_ON => from == [2, 3, 0, 1][(world.block_meta(x, y, z) & 3) as usize],
        id => can_provide_power(id),
    }
}

/// Powered wire always powers down into its floor. Sideways it powers only where it points.
fn wire_powers_side(world: &World, x: i32, y: i32, z: i32, side: u8) -> bool {
    if side == 1 { return true; }
    let roofed = normal_at(world, x, y + 1, z);
    let joins = |(dx, dz): (i32, i32), from: i32| {
        let (nx, nz) = (x + dx, z + dz);
        let wall = normal_at(world, nx, y, nz);
        wire_connects_to(world, nx, y, nz, from)
            || (!wall && wire_connects_to(world, nx, y - 1, nz, -1))
            || (wall && !roofed && wire_connects_to(world, nx, y + 1, nz, -1))
    };
    let (west, east, north, south) = (joins((-1, 0), 1), joins((1, 0), 3), joins((0, -1), 2), joins((0, 1), 0));
    match side {
        2..=5 if !(north || east || west || south) => true,
        2 => north && !west && !east,
        3 => south && !west && !east,
        4 => west && !north && !south,
        5 => east && !north && !south,
        _ => false,
    }
}

// --- wire ---

/// Cells to notify after a wire change, handed back in the order `java.util.HashSet` would: Beta's
/// update order, and with it which torch burns out first, depends on it. The table never shrinks and
/// is shared by all wire, so its size outlives one update.
struct HashOrder {
    buckets: Vec<Vec<Pos>>,
    len: usize,
}

thread_local! {
    static TABLE_SIZE: Cell<usize> = const { Cell::new(16) };
    static BURNOUTS: RefCell<Vec<(Pos, i64)>> = const { RefCell::new(Vec::new()) };
}

impl HashOrder {
    fn new() -> Self { Self { buckets: vec![Vec::new(); TABLE_SIZE.get()], len: 0 } }

    fn bucket((x, y, z): Pos, size: usize) -> usize {
        let h = x.wrapping_mul(8976890).wrapping_add(y.wrapping_mul(981131)).wrapping_add(z) as u32;
        (h ^ (h >> 16)) as usize & (size - 1)
    }

    fn insert(&mut self, p: Pos) {
        let i = Self::bucket(p, self.buckets.len());
        if self.buckets[i].contains(&p) { return; }
        // A chain of eight makes a small table grow before the load factor asks for it.
        let crowded = self.buckets[i].len() >= 8 && self.buckets.len() < 64;
        self.buckets[i].push(p);
        self.len += 1;
        if crowded { self.grow(); }
        if self.len > self.buckets.len() * 3 / 4 { self.grow(); }
    }

    fn grow(&mut self) {
        let size = self.buckets.len() * 2;
        let old = std::mem::replace(&mut self.buckets, vec![Vec::new(); size]);
        for p in old.into_iter().flatten() { self.buckets[Self::bucket(p, size)].push(p); }
        TABLE_SIZE.set(size);
    }
}

/// Forget torch burnouts and the wire table size, as if the game had just started.
pub fn reset_shared_state() {
    TABLE_SIZE.set(16);
    BURNOUTS.with(|b| b.borrow_mut().clear());
}

fn wire_level(world: &World, x: i32, y: i32, z: i32) -> Option<i32> {
    (world.block_id(x, y, z) == WIRE).then(|| world.block_meta(x, y, z) as i32)
}

/// Recompute the network around a wire, then notify everything next to wires that switched on or off.
fn update_network(world: &mut World, x: i32, y: i32, z: i32) {
    let mut changed = HashOrder::new();
    relax(world, (x, y, z), (x, y, z), &mut changed);
    for (x, y, z) in changed.buckets.into_iter().flatten() { world.notify_neighbors(x, y, z, WIRE); }
}

/// Settle one wire, then walk to every wire it leaves out of step. `from` is the wire we came from:
/// its level does not count as input.
fn relax(world: &mut World, at: Pos, from: Pos, changed: &mut HashOrder) {
    let (x, y, z) = at;
    let old = world.block_meta(x, y, z) as i32;
    let level = world.look(|world| if powered(world, x, y, z, false) {
        15
    } else {
        let roofed = normal_at(world, x, y + 1, z);
        let mut best = 0;
        let mut look = |p: Pos| if p != from { best = best.max(wire_level(world, p.0, p.1, p.2).unwrap_or(0)); };
        for (dx, dz) in AROUND {
            let (nx, nz) = (x + dx, z + dz);
            look((nx, y, nz));
            match normal_at(world, nx, y, nz) {
                true if !roofed => look((nx, y + 1, nz)),
                false => look((nx, y - 1, nz)),
                _ => {}
            }
        }
        (best - 1).max(0)
    });
    if level == old { return; }

    world.editing_blocks = true;
    world.set_meta_notify(x, y, z, level as u8);
    world.editing_blocks = false;

    let mut passed_on = level;
    for (dx, dz) in AROUND {
        let (nx, nz) = (x + dx, z + dz);
        let step = if world.look(|w| normal_at(w, nx, y, nz)) { y + 1 } else { y - 1 };
        for ny in [y, step] {
            let there = world.look(|w| wire_level(w, nx, ny, nz));
            // Walking to a neighbour can come back and change this wire, so read it again.
            passed_on = (world.block_meta(x, y, z) as i32 - 1).max(0);
            if there.is_some_and(|l| l != passed_on) { relax(world, (nx, ny, nz), at, changed); }
        }
    }
    if old == 0 || passed_on == 0 {
        for (dx, dy, dz) in [(0, 0, 0), (-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
            changed.insert((x + dx, y + dy, z + dz));
        }
    }
}

/// If this is a wire, notify the neighbours of it and of the cells around it.
fn notify_wire(world: &mut World, x: i32, y: i32, z: i32) {
    if world.look(|w| w.block_id(x, y, z)) != WIRE { return; }
    for (dx, dy, dz) in [(0, 0, 0), (-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0), (0, 1, 0)] {
        world.notify_neighbors(x + dx, y + dy, z + dz, WIRE);
    }
}

/// Notify wires that a wire placed or removed here connects to.
fn notify_connected_wires(world: &mut World, x: i32, y: i32, z: i32) {
    for (dx, dz) in AROUND { notify_wire(world, x + dx, y, z + dz); }
    for (dx, dz) in AROUND {
        let step = if world.look(|w| normal_at(w, x + dx, y, z + dz)) { 1 } else { -1 };
        notify_wire(world, x + dx, y + step, z + dz);
    }
}

// --- mounting on walls and floors ---

/// Metadata of the first wall that can hold a button or lever.
fn first_wall(world: &World, x: i32, y: i32, z: i32) -> Option<u8> {
    WALLS.iter().position(|(dx, dz)| normal_at(world, x + dx, y, z + dz)).map(|i| i as u8 + 1)
}

/// Metadata for hanging on the wall behind the clicked face, if that wall holds.
fn wall_for_face(world: &World, x: i32, y: i32, z: i32, face: u8) -> Option<u8> {
    let hold = match face { 2..=5 => 6 - face, _ => return None };
    let (dx, dz) = WALLS[hold as usize - 1];
    normal_at(world, x + dx, y, z + dz).then_some(hold)
}

pub fn can_place_at(world: &World, x: i32, y: i32, z: i32, id: u8) -> bool {
    let floor = normal_at(world, x, y - 1, z);
    match id {
        WIRE | STONE_PLATE | WOODEN_PLATE => floor,
        REPEATER_OFF | REPEATER_ON => floor && is_replaceable(world.block_id(x, y, z)),
        LEVER => floor || first_wall(world, x, y, z).is_some(),
        BUTTON => first_wall(world, x, y, z).is_some(),
        ORE | ORE_LIT => is_replaceable(world.block_id(x, y, z)),
        _ => Torch.can_place_at(world, BlockPos::new(x, y, z), id),
    }
}

/// Can the block go here when the player clicked this face?
pub fn can_place_on_face(world: &World, x: i32, y: i32, z: i32, id: u8, face: u8) -> bool {
    match id {
        LEVER if face == 1 => normal_at(world, x, y - 1, z),
        LEVER | BUTTON => wall_for_face(world, x, y, z, face).is_some(),
        _ => can_place_at(world, x, y, z, id),
    }
}

// --- hooks ---

// On a joined client (`remote`) the server works the circuits, and most of these hooks do nothing. The guards
// sit where Beta has them. A button press has none.

/// The block was stored.
pub fn on_placed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    match id {
        WIRE if world.remote => {}
        WIRE => {
            update_network(world, x, y, z);
            world.notify_neighbors(x, y + 1, z, id);
            world.notify_neighbors(x, y - 1, z, id);
            notify_connected_wires(world, x, y, z);
        }
        TORCH_OFF | TORCH_ON => {
            if world.block_meta(x, y, z) == 0 { Torch.on_placed(world, BlockPos::new(x, y, z), id); }
            if id == TORCH_ON { notify_around(world, x, y, z, id); }
        }
        REPEATER_OFF | REPEATER_ON => {
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0), (0, 1, 0)] {
                world.notify_neighbors(x + dx, y + dy, z + dz, id);
            }
        }
        _ => {}
    }
}

/// Two steps out from a torch: it powers through the block above it.
fn notify_around(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    for (dx, dy, dz) in [(0, -1, 0), (0, 1, 0), (-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1)] {
        world.notify_neighbors(x + dx, y + dy, z + dz, id);
    }
}

/// The block was replaced. Its metadata is still in the world.
pub fn on_removed(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let meta = world.block_meta(x, y, z);
    match id {
        WIRE if world.remote => {}
        WIRE => {
            world.notify_neighbors(x, y + 1, z, id);
            world.notify_neighbors(x, y - 1, z, id);
            update_network(world, x, y, z);
            notify_connected_wires(world, x, y, z);
        }
        TORCH_ON => notify_around(world, x, y, z, id),
        LEVER | BUTTON if meta & 8 != 0 => notify_mount(world, x, y, z, id, meta),
        STONE_PLATE | WOODEN_PLATE if meta > 0 => {
            world.notify_neighbors(x, y, z, id);
            world.notify_neighbors(x, y - 1, z, id);
        }
        _ => {}
    }
}

/// Notify around a lever or button and around the block it is mounted on.
fn notify_mount(world: &mut World, x: i32, y: i32, z: i32, id: u8, meta: u8) {
    world.notify_neighbors(x, y, z, id);
    let (dx, dy, dz) = match meta & 7 {
        hold @ 1..=4 => { let (dx, dz) = WALLS[hold as usize - 1]; (dx, 0, dz) }
        _ => (0, -1, 0),
    };
    world.notify_neighbors(x + dx, y + dy, z + dz, id);
}

/// The player placed the block against `face`.
pub fn on_placed_face(world: &mut World, x: i32, y: i32, z: i32, id: u8, face: u8) {
    let meta = world.block_meta(x, y, z);
    match id {
        TORCH_OFF | TORCH_ON => Torch.on_placed_on_face(world, BlockPos::new(x, y, z), id, face),
        LEVER => {
            let hold = if face == 1 && normal_at(world, x, y - 1, z) {
                Some(5 + world.rand.next_i32_bound(2) as u8)
            } else {
                world.look(|w| wall_for_face(w, x, y, z, face))
            };
            match hold {
                Some(hold) => world.set_meta_notify(x, y, z, hold + (meta & 8)),
                None => pop_off(world, x, y, z, id),
            }
        }
        BUTTON => {
            let hold = world.look(|w| wall_for_face(w, x, y, z, face).or_else(|| first_wall(w, x, y, z))).unwrap_or(1);
            world.set_meta_notify(x, y, z, hold + (meta & 8));
        }
        _ => {}
    }
}

/// Quarter turn (0..=3) a player with this yaw looks towards.
pub(crate) fn quarter(yaw: f32) -> i32 { ((yaw * 4.0 / 360.0) as f64 + 0.5).floor() as i32 & 3 }

/// The block was placed by somebody looking along `yaw`.
pub fn on_placed_by(world: &mut World, x: i32, y: i32, z: i32, id: u8, yaw: f32) {
    if !matches!(id, REPEATER_OFF | REPEATER_ON) { return; }
    let meta = ((quarter(yaw) + 2) % 4) as u8;
    world.set_meta_notify(x, y, z, meta);
    if world.look(|w| repeater_input(w, x, y, z, meta)) { world.schedule_tick(x, y, z, id, 1); }
}

pub fn on_neighbor_change(world: &mut World, x: i32, y: i32, z: i32, id: u8, from: u8) {
    match id {
        WIRE if world.remote => {}
        WIRE if can_place_at(world, x, y, z, id) => update_network(world, x, y, z),
        STONE_PLATE | WOODEN_PLATE if can_place_at(world, x, y, z, id) => {}
        WIRE | STONE_PLATE | WOODEN_PLATE => pop_off(world, x, y, z, id),
        TORCH_OFF | TORCH_ON => {
            Torch.on_neighbor_change(world, BlockPos::new(x, y, z), id, from);
            world.schedule_tick(x, y, z, id, tick_rate(id));
        }
        LEVER | BUTTON => {
            let held = world.look(|w| can_place_at(w, x, y, z, id) && {
                // All four walls are looked at, whichever holds it, because looking makes missing chunks.
                let walls = WALLS.map(|(dx, dz)| normal_at(w, x + dx, y, z + dz));
                match w.block_meta(x, y, z) & 7 {
                    hold @ 1..=4 => walls[hold as usize - 1],
                    5 | 6 => id == BUTTON || normal_at(w, x, y - 1, z),
                    _ => true,
                }
            });
            if !held { pop_off(world, x, y, z, id); }
        }
        REPEATER_OFF | REPEATER_ON => {
            if !normal_at(world, x, y - 1, z) { return pop_off(world, x, y, z, id); }
            let meta = world.block_meta(x, y, z);
            if world.look(|w| repeater_input(w, x, y, z, meta)) != (id == REPEATER_ON) {
                world.schedule_tick(x, y, z, id, repeater_delay(meta));
            }
        }
        _ => {}
    }
}

pub fn update_tick(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let meta = world.block_meta(x, y, z);
    match id {
        TORCH_OFF | TORCH_ON => tick_torch(world, x, y, z, id),
        REPEATER_OFF | REPEATER_ON => {
            let input = world.look(|w| repeater_input(w, x, y, z, meta));
            if id == REPEATER_ON && !input {
                world.set_block_notify(x, y, z, REPEATER_OFF, meta);
            } else if id == REPEATER_OFF {
                // It always switches on, even when the pulse is over, and then waits to switch off.
                world.set_block_notify(x, y, z, REPEATER_ON, meta);
                if !input { world.schedule_tick(x, y, z, REPEATER_ON, repeater_delay(meta)); }
            }
        }
        BUTTON | STONE_PLATE | WOODEN_PLATE if world.remote => {}
        BUTTON if meta & 8 != 0 => {
            world.set_meta_notify(x, y, z, meta & 7);
            notify_mount(world, x, y, z, id, meta);
            click(world, x, y, z, 0.5, false);
            mark_changed(world, x, y, z);
        }
        STONE_PLATE | WOODEN_PLATE if meta != 0 => update_plate(world, x, y, z, id, None),
        ORE_LIT => { set_id(world, x, y, z, ORE); }
        _ => {}
    }
}

/// Right click. True when the block used it up.
pub fn on_activated(world: &mut World, x: i32, y: i32, z: i32, id: u8) -> bool {
    let meta = world.block_meta(x, y, z);
    match id {
        LEVER if world.remote => {}
        LEVER | BUTTON => {
            if id == BUTTON && meta & 8 != 0 { return true; }
            world.set_meta_notify(x, y, z, meta ^ 8);
            mark_changed(world, x, y, z);
            click(world, x, y, z, 0.5, meta & 8 == 0);
            notify_mount(world, x, y, z, id, meta);
            if id == BUTTON { world.schedule_tick(x, y, z, id, tick_rate(id)); }
        }
        REPEATER_OFF | REPEATER_ON => world.set_meta_notify(x, y, z, (meta + 4) & 12 | meta & 3),
        ORE | ORE_LIT => { light_ore(world, x, y, z, id); return false; }
        _ => return false,
    }
    true
}

/// Left click. Levers and buttons work this way too.
pub fn on_clicked(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    match id {
        LEVER | BUTTON => { on_activated(world, x, y, z, id); }
        ORE | ORE_LIT => light_ore(world, x, y, z, id),
        _ => {}
    }
}

pub fn on_entity_collide(world: &mut World, x: i32, y: i32, z: i32, id: u8, entity: &Entity) {
    if matches!(id, STONE_PLATE | WOODEN_PLATE) && !world.remote && world.block_meta(x, y, z) != 1 { update_plate(world, x, y, z, id, Some(entity)); }
}

// --- redstone ore ---

/// Touching, clicking or walking on ore makes it glow until its next random tick.
fn light_ore(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    ore_sparks(world, x, y, z);
    if id == ORE { set_id(world, x, y, z, ORE_LIT); }
}

/// One spark for each open face. Every face draws its random numbers from the world, open or not.
fn ore_sparks(world: &mut World, x: i32, y: i32, z: i32) {
    const OUT: f64 = 0.0625;
    let cell = [x, y, z];
    for (axis, dir) in [(1, 1), (1, -1), (2, 1), (2, -1), (0, 1), (0, -1)] {
        let mut p = cell.map(|v| (v as f32 + world.rand.next_f32()) as f64);
        let mut next = cell;
        next[axis] += dir;
        if !is_opaque_cube(world.look(|w| w.block_id(next[0], next[1], next[2]))) {
            p[axis] = if dir > 0 { (cell[axis] + 1) as f64 + OUT } else { cell[axis] as f64 - OUT };
        }
        // Points inside the block are not shown. Beta checks the lower y bound against the world bottom.
        let hidden = (x as f64..=(x + 1) as f64).contains(&p[0]) && (0.0..=(y + 1) as f64).contains(&p[1])
            && (z as f64..=(z + 1) as f64).contains(&p[2]);
        if !hidden { world.spawn_particle("reddust", p[0], p[1], p[2], 0.0, 0.0, 0.0); }
    }
}

// --- torches ---

const BURNOUT_WINDOW: i64 = 100;
const BURNOUT_LIMIT: usize = 8;

/// Has this torch switched off too often lately? `record` counts one more time.
fn burned_out(at: Pos, time: i64, record: bool) -> bool {
    BURNOUTS.with(|b| {
        let mut b = b.borrow_mut();
        if record { b.push((at, time)); }
        b.iter().filter(|(p, _)| *p == at).count() >= BURNOUT_LIMIT
    })
}

/// Is the block the torch hangs on powered?
fn torch_input(world: &World, x: i32, y: i32, z: i32) -> bool {
    match world.block_meta(x, y, z) {
        5 => power_from(world, x, y - 1, z, 0),
        3 => power_from(world, x, y, z - 1, 2),
        4 => power_from(world, x, y, z + 1, 3),
        1 => power_from(world, x - 1, y, z, 4),
        2 => power_from(world, x + 1, y, z, 5),
        _ => false,
    }
}

fn tick_torch(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    let input = world.look(|w| torch_input(w, x, y, z));
    let time = world.time;
    BURNOUTS.with(|b| {
        let mut b = b.borrow_mut();
        let old = b.iter().take_while(|(_, t)| time - t > BURNOUT_WINDOW).count();
        b.drain(..old);
    });
    let meta = world.block_meta(x, y, z);
    if id == TORCH_ON && input {
        world.set_block_notify(x, y, z, TORCH_OFF, meta);
        if burned_out((x, y, z), time, true) {
            let pitch = 2.6 + (world.rand.next_f32() - world.rand.next_f32()) * 0.8;
            world.play_sound((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64, "random.fizz", 0.5, pitch);
            for _ in 0..5 {
                let px = x as f64 + world.rand.next_f64() * 0.6 + 0.2;
                let py = y as f64 + world.rand.next_f64() * 0.6 + 0.2;
                let pz = z as f64 + world.rand.next_f64() * 0.6 + 0.2;
                world.spawn_particle("smoke", px, py, pz, 0.0, 0.0, 0.0);
            }
        }
    } else if id == TORCH_OFF && !input && !burned_out((x, y, z), time, false) {
        world.set_block_notify(x, y, z, TORCH_ON, meta);
    }
}

// --- repeaters ---

/// Delay in ticks: 2, 4, 6 or 8.
pub fn repeater_delay(meta: u8) -> i32 { ((meta >> 2 & 3) as i32 + 1) * 2 }

fn repeater_input(world: &World, x: i32, y: i32, z: i32, meta: u8) -> bool {
    let (dx, dz, side) = [(0, 1, 3), (-1, 0, 4), (0, -1, 2), (1, 0, 5)][(meta & 3) as usize];
    let (nx, nz) = (x + dx, z + dz);
    power_from(world, nx, y, nz, side) || wire_level(world, nx, y, nz).is_some_and(|l| l > 0)
}

// --- pressure plates ---

/// The thin box above a plate or detector rail in which things count as standing on it.
pub(crate) fn plate_area(x: i32, y: i32, z: i32) -> Aabb {
    let edge = 0.125f32;
    Aabb::new((x as f32 + edge) as f64, y as f64, (z as f32 + edge) as f64,
        ((x + 1) as f32 - edge) as f64, y as f64 + 0.25, ((z + 1) as f32 - edge) as f64)
}

/// Stone plates feel living things, wooden ones feel everything.
fn presses(id: u8, entity: &Entity) -> bool { id == WOODEN_PLATE || entity.is_living() }

/// `moving` is the entity that steps on the plate. It is lifted out of the world while it moves, and what stands in
/// for it there still has the box from before the move.
fn update_plate(world: &mut World, x: i32, y: i32, z: i32, id: u8, moving: Option<&Entity>) {
    let was = world.block_meta(x, y, z) == 1;
    let area = plate_area(x, y, z);
    let now = world.entities_in_aabb_except(&area, moving.map_or(-1, |e| e.id)).into_iter().filter_map(|e| world.entity(e))
        .chain(moving.filter(|e| e.bounding_box().intersects(&area)))
        .any(|e| presses(id, e));
    if now != was {
        world.set_meta_notify(x, y, z, now as u8);
        world.notify_neighbors(x, y, z, id);
        world.notify_neighbors(x, y - 1, z, id);
        mark_changed(world, x, y, z);
        click(world, x, y, z, 0.1, now);
    }
    if now { world.schedule_tick(x, y, z, id, tick_rate(id)); }
}

// --- sparks ---

/// Sparks near the player. Uses `world.rand`: the caller puts a throwaway generator there first.
pub fn random_display_tick(world: &mut World, x: i32, y: i32, z: i32, id: u8) {
    if id == ORE_LIT { return ore_sparks(world, x, y, z); }
    let meta = world.block_meta(x, y, z);
    let mut rand = world.rand.clone();
    match id {
        WIRE if meta > 0 => {
            let px = x as f64 + 0.5 + (rand.next_f32() as f64 - 0.5) * 0.2;
            let pz = z as f64 + 0.5 + (rand.next_f32() as f64 - 0.5) * 0.2;
            let power = meta as f32 / 15.0;
            // Particle velocity carries the colour.
            let red = power * 0.6 + 0.4;
            let green = (power * power * 0.7 - 0.5).max(0.0);
            let blue = (power * power * 0.6 - 0.7).max(0.0);
            world.spawn_particle("reddust", px, (y as f32 + 0.0625) as f64, pz, red as f64, green as f64, blue as f64);
        }
        TORCH_ON => {
            let tip = flame_position(BlockPos::new(x, y, z), meta);
            let [px, py, pz] = [tip.0, tip.1, tip.2].map(|v| v + (rand.next_f32() - 0.5) as f64 * 0.2);
            world.spawn_particle("reddust", px, py, pz, 0.0, 0.0, 0.0);
        }
        REPEATER_ON => {
            let [px, py, pz] = [(x, 0.5f32), (y, 0.4), (z, 0.5)].map(|(v, up)| (v as f32 + up) as f64 + (rand.next_f32() - 0.5) as f64 * 0.2);
            // Alternate between the fixed torch and the one that slides with the delay.
            let along = if rand.next_i32_bound(2) == 0 { -0.3125 } else { [-0.0625, 0.0625, 0.1875, 0.3125][(meta >> 2 & 3) as usize] };
            let (dx, dz) = [(0.0, along), (-along, 0.0), (0.0, -along), (along, 0.0)][(meta & 3) as usize];
            world.spawn_particle("reddust", px + dx, py, pz + dz, 0.0, 0.0, 0.0);
        }
        _ => {}
    }
    world.rand = rand;
}

// --- dispatch ---

struct Redstone;
pub static BEHAVIOR: &dyn Behavior = &Redstone;

impl Behavior for Redstone {
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) { on_neighbor_change(w, p.x, p.y, p.z, id, from) }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { update_tick(w, p.x, p.y, p.z, id) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { on_placed(w, p.x, p.y, p.z, id) }
    fn on_placed_on_face(&self, w: &mut World, p: BlockPos, id: u8, face: u8) { on_placed_face(w, p.x, p.y, p.z, id, face) }
    fn on_placed_by(&self, w: &mut World, p: BlockPos, id: u8, placer: &Entity) { on_placed_by(w, p.x, p.y, p.z, id, placer.yaw) }
    fn on_removed(&self, w: &mut World, p: BlockPos, id: u8) { on_removed(w, p.x, p.y, p.z, id) }
    fn on_activated(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) -> bool { on_activated(w, p.x, p.y, p.z, id) }
    fn on_clicked(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) { on_clicked(w, p.x, p.y, p.z, id) }
    fn on_entity_collide(&self, w: &mut World, p: BlockPos, id: u8, e: &mut Entity) { on_entity_collide(w, p.x, p.y, p.z, id, e) }
    fn on_entity_walk(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) {
        if matches!(id, ORE | ORE_LIT) { light_ore(w, p.x, p.y, p.z, id); }
    }
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool { can_place_at(w, p.x, p.y, p.z, id) }
    fn can_place_on_face(&self, w: &World, p: BlockPos, id: u8, face: u8) -> bool { can_place_on_face(w, p.x, p.y, p.z, id, face) }
    fn can_stay(&self, w: &World, p: BlockPos, id: u8) -> bool {
        !matches!(id, REPEATER_OFF | REPEATER_ON) || normal_at(w, p.x, p.y - 1, p.z)
    }
    fn random_display_tick(&self, w: &mut World, p: BlockPos, id: u8) { random_display_tick(w, p.x, p.y, p.z, id) }
    fn weak_power(&self, w: &World, p: BlockPos, id: u8, side: u8) -> bool { is_providing_weak_power(w, p.x, p.y, p.z, id, side) }
    fn strong_power(&self, w: &World, p: BlockPos, id: u8, side: u8) -> bool { is_providing_strong_power(w, p.x, p.y, p.z, id, side) }
}
