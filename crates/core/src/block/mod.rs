// SWARM-STUB: owned by agent 3 (blocks). This holds agent 3's `Behavior` trait and dispatch, and just
// enough of the other blocks for the circuit harnesses. On merge, take agent 3's version of this file.
use crate::entity::{Entity, EntityKind};
use crate::physics::Aabb;
use crate::tile_entity::TileEntity;
use crate::world::World;
use crate::BlockPos;

pub mod fluids;
pub mod pistons;
pub mod rails;
pub mod redstone;

/// The rules of one block or a family of blocks. Every method has the default Beta gives a plain cube.
///
/// Random draws come from `world.rand`, in the same order as Beta.
#[allow(unused_variables)]
pub trait Behavior: Sync {
    /// A neighbour changed; `from` is the ID now there (0 when it was removed).
    fn on_neighbor_change(&self, world: &mut World, p: BlockPos, id: u8, from: u8) {}
    /// Scheduled or random tick.
    fn update_tick(&self, world: &mut World, p: BlockPos, id: u8) {}
    /// The block was just stored at `p`, by anyone or anything.
    fn on_placed(&self, world: &mut World, p: BlockPos, id: u8) {}
    /// A player clicked `face` of a neighbour to put the block here.
    fn on_placed_on_face(&self, world: &mut World, p: BlockPos, id: u8, face: u8) {}
    /// Runs after [`on_placed_on_face`](Self::on_placed_on_face), with whoever placed it.
    fn on_placed_by(&self, world: &mut World, p: BlockPos, id: u8, placer: &Entity) {}
    /// The block was just replaced. Its metadata is still at `p`.
    fn on_removed(&self, world: &mut World, p: BlockPos, id: u8) {}
    /// A player finished breaking the block; it is already gone and had `meta`.
    fn on_broken(&self, world: &mut World, p: BlockPos, id: u8, meta: u8) {}
    fn on_exploded(&self, world: &mut World, p: BlockPos, id: u8) {}
    /// Right click. True means the click is used up.
    fn on_activated(&self, world: &mut World, p: BlockPos, id: u8, player: &mut Entity) -> bool { false }
    /// Left click, when digging starts.
    fn on_clicked(&self, world: &mut World, p: BlockPos, id: u8, player: &mut Entity) {}
    fn on_entity_collide(&self, world: &mut World, p: BlockPos, id: u8, entity: &mut Entity) {}
    fn on_entity_walk(&self, world: &mut World, p: BlockPos, id: u8, entity: &mut Entity) {}
    fn can_place_at(&self, world: &World, p: BlockPos, id: u8) -> bool { is_replaceable(world, p) }
    /// Like [`can_place_at`](Self::can_place_at) for a player clicking `face`.
    fn can_place_on_face(&self, world: &World, p: BlockPos, id: u8, face: u8) -> bool { self.can_place_at(world, p, id) }
    fn can_stay(&self, world: &World, p: BlockPos, id: u8) -> bool { true }
    /// Particles and ambient sounds near the player.
    fn random_display_tick(&self, world: &mut World, p: BlockPos, id: u8) {}
    /// Does the block power whatever is on its `side`-opposite neighbour? `side` is the face Beta passes.
    fn weak_power(&self, world: &World, p: BlockPos, id: u8, side: u8) -> bool { false }
    /// Power strong enough to go through a solid cube.
    fn strong_power(&self, world: &World, p: BlockPos, id: u8, side: u8) -> bool { false }
    /// Note block or piston action (packet 54).
    fn on_block_action(&self, world: &mut World, p: BlockPos, id: u8, a: i32, b: i32) {}
    /// Replaces the usual drops (used by moving pistons). Return true when handled.
    fn drop_items(&self, world: &mut World, p: BlockPos, id: u8, meta: u8, chance: f32) -> bool { false }
    /// Collision box that depends on more than metadata. `None` falls back to [`shape`].
    fn collision_override(&self, world: &World, p: BlockPos, id: u8) -> Option<Vec<Aabb>> { None }
}


struct Plain;
impl Behavior for Plain {}

pub fn behavior(id: u8) -> &'static dyn Behavior {
    match id {
        8..=11 => fluids::BEHAVIOR,
        27 | 28 | 66 => rails::BEHAVIOR,
        29 | 33 | 34 | 36 => pistons::BEHAVIOR,
        55 | 69 | 70 | 72..=77 | 93 | 94 => redstone::BEHAVIOR,
        23 | 25 | 46 | 64 | 71 | 96 => &Reacts,
        50 => &Torch,
        51 => &Fire,
        _ => &Plain,
    }
}

/// Blocks of agent 3 as far as power moves them.
struct Reacts;
impl Behavior for Reacts {
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) { redstone::on_neighbor_change(w, p.x, p.y, p.z, id, from) }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { redstone::update_tick(w, p.x, p.y, p.z, id) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) {
        match id {
            46 => redstone::on_tnt_placed(w, p.x, p.y, p.z),
            25 => { w.tile_entities.insert((p.x, p.y, p.z), TileEntity::Note { note: 0, powered: false }); }
            23 => {
                let [n, s, west, e] = [(0, -1), (0, 1), (-1, 0), (1, 0)].map(|(dx, dz)| redstone::is_opaque_cube(w.block_id(p.x + dx, p.y, p.z + dz)));
                let meta = if e && !west { 4 } else if west && !e { 5 } else if s && !n { 2 } else { 3 };
                w.set_meta_notify(p.x, p.y, p.z, meta);
            }
            _ => {}
        }
    }
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) { w.tile_entities.remove(&(p.x, p.y, p.z)); }
    fn on_block_action(&self, w: &mut World, p: BlockPos, id: u8, a: i32, b: i32) {
        if id == 25 { redstone::on_note_action(w, p.x, p.y, p.z, a, b); }
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) -> bool {
        match id {
            64 | 71 => redstone::use_door(w, p.x, p.y, p.z, id),
            96 => { redstone::swing_trapdoor(w, p.x, p.y, p.z); true }
            25 => { redstone::tune_note(w, p.x, p.y, p.z); true }
            _ => false,
        }
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, id: u8, _: &mut Entity) {
        match id {
            25 => redstone::play_note(w, p.x, p.y, p.z),
            64 => { redstone::use_door(w, p.x, p.y, p.z, id); }
            96 => redstone::swing_trapdoor(w, p.x, p.y, p.z),
            _ => {}
        }
    }
}

struct Torch;
impl Behavior for Torch {
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool { redstone::can_place_at(w, p.x, p.y, p.z, id) }
    fn on_placed_on_face(&self, w: &mut World, p: BlockPos, _: u8, face: u8) { redstone::place_torch(w, p.x, p.y, p.z, face) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { redstone::attach_torch(w, p.x, p.y, p.z, id) }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) { redstone::check_torch(w, p.x, p.y, p.z, id) }
}

struct Fire;
impl Behavior for Fire {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) {
        let fuel = |dx: i32, dy: i32, dz: i32| matches!(w.block_id(p.x + dx, p.y + dy, p.z + dz), 5 | 17 | 18 | 31 | 35 | 46 | 47 | 53 | 85);
        let burns = [(1, 0, 0), (-1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)].iter().any(|d| fuel(d.0, d.1, d.2));
        if burns || redstone::normal_at(w, p.x, p.y - 1, p.z) { w.schedule_tick(p.x, p.y, p.z, id, 40); }
        else { redstone::clear(w, p.x, p.y, p.z); }
    }
}

// --- the calls the rest of the game makes ---

macro_rules! dispatch {
    ($($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => { $(
        $(#[$doc])*
        pub fn $name(world: &mut World, x: i32, y: i32, z: i32, id: u8 $(, $arg: $ty)*) $(-> $ret)? {
            behavior(id).$name(world, BlockPos::new(x, y, z), id $(, $arg)*)
        }
    )* };
}
macro_rules! dispatch_read {
    ($($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*);)*) => { $(
        $(#[$doc])*
        pub fn $name(world: &World, x: i32, y: i32, z: i32, id: u8 $(, $arg: $ty)*) -> bool {
            behavior(id).$name(world, BlockPos::new(x, y, z), id $(, $arg)*)
        }
    )* };
}

dispatch! {
    /// A neighbour of block `id` at (x,y,z) changed; `from` is the ID now there.
    on_neighbor_change(from: u8);
    /// Scheduled or random tick. Random draws come from `world.rand`.
    update_tick();
    /// Block `id` was just stored at (x,y,z).
    on_placed();
    /// A player put the block here by clicking `face` of the neighbour.
    on_placed_on_face(face: u8);
    on_placed_by(placer: &Entity);
    /// Block `id` was just replaced at (x,y,z); its metadata must still be readable there.
    on_removed();
    /// A player broke the block, which is already gone. Drops are separate: see [`harvest`].
    on_broken(meta: u8);
    on_exploded();
    /// Right click. True means the click was used.
    on_activated(player: &mut Entity) -> bool;
    /// Left click.
    on_clicked(player: &mut Entity);
    on_entity_collide(entity: &mut Entity);
    on_entity_walk(entity: &mut Entity);
    /// Particles and ambient sounds. Draws from `world.rand`: a caller that must not disturb the game's
    /// random numbers swaps in its own generator first.
    random_display_tick();
    /// Note block or piston action (packet 54).
    on_block_action(a: i32, b: i32);
}

dispatch_read! {
    /// May block `id` be put at (x,y,z)? Entities in the way are the caller's concern: see [`can_player_place`].
    can_place_at();
    can_place_on_face(face: u8);
    can_stay();
    weak_power(side: u8);
    strong_power(side: u8);
}


pub fn ticks_randomly(_id: u8) -> bool { false }

pub mod shape {
    use super::*;

    /// The one box a block collides with when asked for a single box, in world space.
    pub fn single_collision_box(world: &World, p: BlockPos, id: u8) -> Option<Aabb> {
        let (lo, hi) = match id {
            0 | 8..=11 | 27 | 28 | 50 | 51 | 55 | 66 | 69 | 70 | 72 | 75..=77 | 93 | 94 => return None,
            44 => ([0.0; 3], [1.0, 0.5, 1.0]),
            85 => ([0.0; 3], [1.0, 1.5, 1.0]),
            88 => ([0.0; 3], [1.0, 0.875, 1.0]),
            96 => match world.block_meta(p.x, p.y, p.z) {
                m if m & 4 == 0 => ([0.0; 3], [1.0, 0.1875, 1.0]),
                m if m & 3 == 0 => ([0.0, 0.0, 0.8125], [1.0; 3]),
                m if m & 3 == 1 => ([0.0; 3], [1.0, 1.0, 0.1875]),
                m if m & 3 == 2 => ([0.8125, 0.0, 0.0], [1.0; 3]),
                _ => ([0.0; 3], [0.1875, 1.0, 1.0]),
            },
            _ => ([0.0; 3], [1.0; 3]),
        };
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        Some(Aabb::new(x + lo[0], y + lo[1], z + lo[2], x + hi[0], y + hi[1], z + hi[2]))
    }
}

/// Is there nothing here, or something a new block simply overwrites?
pub fn is_replaceable(world: &World, p: BlockPos) -> bool { redstone::is_replaceable(world.block_id(p.x, p.y, p.z)) }

/// Append the world-space collision boxes of the block at (x,y,z) that touch `area`.
pub fn collision_boxes(world: &World, x: i32, y: i32, z: i32, area: &Aabb, out: &mut Vec<Aabb>) {
    let (p, id) = (BlockPos::new(x, y, z), world.block_id(x, y, z));
    let boxes = behavior(id).collision_override(world, p, id)
        .unwrap_or_else(|| shape::single_collision_box(world, p, id).into_iter().collect());
    out.extend(boxes.into_iter().filter(|b| b.intersects(area)));
}

/// World-space outline box used by the crosshair and by ray tracing.
pub fn selection_box(_world: &World, x: i32, y: i32, z: i32) -> Aabb {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    Aabb::new(x, y, z, x + 1.0, y + 1.0, z + 1.0)
}

/// Drop what breaking the block gives, each item with the given chance.
pub fn drop_items(world: &mut World, x: i32, y: i32, z: i32, id: u8, meta: u8, chance: f32) {
    if behavior(id).drop_items(world, BlockPos::new(x, y, z), id, meta, chance) { return; }
    let (item, damage) = match id {
        8..=11 | 20 | 46 | 51 | 78 => return,
        1 => (4, 0),
        6 => (6, meta as i16 & 3),
        30 => (287, 0),
        32 => (-1, 0),
        55 => (331, 0),
        64 | 71 if meta & 8 != 0 => (0, 0),
        64 => (324, 0),
        71 => (330, 0),
        75 => (76, 0),
        93 | 94 => (356, 0),
        35 | 17 => (id as i16, meta as i16),
        _ => (id as i16, 0),
    };
    if world.rand.next_f32() > chance || item <= 0 { return; }
    let mut at = |v: i32| v as f64 + ((world.rand.next_f32() * 0.7) as f64 + (1.0f32 - 0.7) as f64 * 0.5);
    let (px, py, pz) = (at(x), at(y), at(z));
    let mut e = Entity { width: 0.25, height: 0.25, y_offset: 0.125, kind: EntityKind::Item { id: item, count: 1, damage }, ..Entity::default() };
    e.set_position(px, py, pz);
    world.spawn_entity(e);
}

/// A dispenser fires. Empty ones only click.
pub fn dispense(world: &mut World, x: i32, y: i32, z: i32) { world.play_aux(1001, x, y, z, 0); }

/// TNT turns into its burning entity. The caller removes the block.
pub fn prime_tnt(world: &mut World, x: i32, y: i32, z: i32) {
    let mut e = Entity { width: 0.98, height: 0.98, y_offset: 0.49, kind: EntityKind::PrimedTnt { fuse: 80 }, ..Entity::default() };
    let (px, py, pz) = ((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
    e.set_position(px, py, pz);
    world.spawn_entity(e);
    world.play_sound(px, py - 0.49f32 as f64, pz, "random.fuse", 1.0, 1.0);
}
