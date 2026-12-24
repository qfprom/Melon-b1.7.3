//! Every block of Beta 1.7.3: fixed properties, shapes, textures, drops and rules.
//!
//! [`info`] gives the fixed properties of an ID. What a block *does* is a [`Behavior`]; the free
//! functions here look up the behaviour by ID and call it, and are what the rest of the game uses.
//! Faces are numbered 0 down, 1 up, 2 north, 3 south, 4 west, 5 east.
//!
//! The circuit blocks (fluids, redstone, pistons, rails) implement [`Behavior`] in their own files.
//! Their shapes, textures, drops and properties are here with everyone else's.
use crate::entity::Entity;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::World;
use crate::BlockPos;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod attached;
pub mod containers;
pub mod doors;
pub mod drops;
pub mod fire;
pub mod fluids;
pub mod glue;
pub mod ground;
pub mod ids;
mod last_bounds;
pub mod leaves;
pub mod material;
pub mod misc;
pub mod pistons;
pub mod plants;
pub mod pos;
pub mod rails;
pub mod redstone;
pub mod registry;
pub mod shape;
pub mod texture;

pub use containers::dispense;
pub use drops::{pop_off, drop_items, drops, harvest, spawn_drop};
pub use fire::prime_tnt;
pub use glue::{ItemDrop, Screen};
pub use material::{Material, Push};
pub use registry::{info, BlockInfo, StepSound};
pub use shape::{item_box, ray_hit, render_bounds, selection_box};
pub use texture::{color_map_index, item_tint, should_draw_face, texture, texture_at, tint, Tint};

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
    /// Bounds relative to the block that depend on more than metadata (moving pistons).
    fn bounds_override(&self, world: &World, p: BlockPos, id: u8) -> Option<Aabb> { None }
}

struct Plain;
impl Behavior for Plain {}

/// The behaviour of a block ID. Unknown IDs and plain cubes do nothing.
pub fn behavior(id: u8) -> &'static dyn Behavior {
    use ids::*;
    match id {
        WATER_FLOWING..=LAVA => fluids::BEHAVIOR,
        POWERED_RAIL | DETECTOR_RAIL | RAIL => rails::BEHAVIOR,
        STICKY_PISTON | PISTON | PISTON_HEAD | PISTON_MOVING => pistons::BEHAVIOR,
        REDSTONE_WIRE | LEVER | STONE_PLATE | WOOD_PLATE | REDSTONE_ORE | REDSTONE_ORE_LIT | REDSTONE_TORCH_OFF
        | REDSTONE_TORCH | BUTTON | REPEATER_OFF | REPEATER_ON => redstone::BEHAVIOR,

        GRASS => &ground::Grass,
        FARMLAND => &ground::Farmland,
        SAND | GRAVEL => &ground::Falling,
        SPONGE => &ground::Sponge,
        SNOW_LAYER => &ground::SnowLayer,
        SNOW_BLOCK => &ground::SnowBlock,
        ICE => &ground::Ice,
        SOUL_SAND => &ground::SoulSand,

        SAPLING => &plants::Sapling,
        TALL_GRASS | DANDELION | ROSE => &plants::Flower,
        DEAD_BUSH => &plants::DeadBush,
        BROWN_MUSHROOM | RED_MUSHROOM => &plants::Mushroom,
        WHEAT => &plants::Wheat,
        CACTUS => &plants::Cactus,
        REEDS => &plants::Reeds,
        LOG => &leaves::Log,
        LEAVES => &leaves::Leaves,

        TORCH => &attached::Torch,
        LADDER => &attached::Ladder,
        SIGN_POST | WALL_SIGN => &attached::Sign,
        WOOD_DOOR | IRON_DOOR => &doors::Door,
        TRAPDOOR => &doors::Trapdoor,

        FIRE => &fire::Fire,
        PORTAL => &fire::Portal,
        TNT => &fire::Tnt,

        CHEST => &containers::Chest,
        FURNACE | FURNACE_LIT => &containers::Furnace,
        DISPENSER => &containers::Dispenser,
        SPAWNER => &containers::Spawner,
        JUKEBOX => &containers::Jukebox,
        NOTE_BLOCK => &containers::NoteBlock,
        WORKBENCH => &containers::Workbench,

        BED => &misc::Bed,
        CAKE => &misc::Cake,
        WEB => &misc::Web,
        FENCE => &misc::Fence,
        SLAB | DOUBLE_SLAB => &misc::Slab,
        WOOD_STAIRS | STONE_STAIRS => &misc::Stairs,
        PUMPKIN | JACK_O_LANTERN => &misc::Pumpkin,
        LOCKED_CHEST => &misc::LockedChest,
        _ => &Plain,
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

/// Does this block ask for random ticks?
pub fn ticks_randomly(id: u8) -> bool { info(id).ticks_randomly }
/// Beta render type of the block: 0 cube, 1 cross, 2 torch, 3 fire, 4 fluid, and so on; -1 for none.
pub fn render_type(id: u8) -> i32 { info(id).render_type as i32 }

/// Can the crosshair hit this block? Fluids only count for a bucket (`liquids`), and only their sources.
pub fn is_targetable(id: u8, meta: u8, liquids: bool) -> bool {
    match id { ids::WATER_FLOWING..=ids::LAVA => liquids && meta == 0, ids::AIR | ids::FIRE => false, _ => true }
}

/// Is there nothing here, or something a new block simply overwrites?
pub fn is_replaceable(world: &World, p: BlockPos) -> bool { world.material_at(p).is_replaceable() }

/// The full check for a player or falling block putting `id` at a position. `ignore_entities` skips the
/// test for entities standing in the way.
pub fn can_player_place(world: &World, x: i32, y: i32, z: i32, id: u8, face: u8, ignore_entities: bool) -> bool {
    use ids::*;
    let p = BlockPos::new(x, y, z);
    if id == 0 { return false; }
    // Beta asks for the box even when it will not look at entities, and a ladder remembers being asked.
    let space = shape::single_collision_box(world, p, id);
    if !ignore_entities && space.is_some_and(|b| glue::entity_blocks(world, &b)) {
        return false;
    }
    matches!(world.id_at(p), AIR | WATER_FLOWING..=LAVA | FIRE | SNOW_LAYER) && can_place_on_face(world, x, y, z, id, face)
}

/// Append the world-space collision boxes of the block at (x,y,z) that touch `area`.
pub fn collision_boxes(world: &World, x: i32, y: i32, z: i32, area: &Aabb, out: &mut Vec<Aabb>) {
    let p = BlockPos::new(x, y, z);
    let id = world.id_at(p);
    let boxes = behavior(id).collision_override(world, p, id).unwrap_or_else(|| shape::collision(world, p, id));
    out.extend(boxes.into_iter().filter(|b| b.intersects(area)));
}

// --- power ---

/// Does the block at `p` power the neighbour it touches with `side`, directly or through a solid cube?
pub fn power_from(world: &World, p: BlockPos, side: u8) -> bool {
    if world.solid_cube_at(p) { return is_strongly_powered(world, p); }
    let id = world.id_at(p);
    id != 0 && behavior(id).weak_power(world, p, id, side)
}

/// Is any neighbour powering `p` strongly (enough to pass through a solid cube at `p`)?
pub fn is_strongly_powered(world: &World, p: BlockPos) -> bool {
    (0..6).any(|side| {
        let n = p.side(side);
        let id = world.id_at(n);
        id != 0 && behavior(id).strong_power(world, n, id, side)
    })
}

/// Is `p` receiving power from any side, directly or through a solid cube?
pub fn is_powered(world: &World, p: BlockPos) -> bool { (0..6).any(|side| power_from(world, p.side(side), side)) }

// --- opacity ---

static FANCY_LEAVES: AtomicBool = AtomicBool::new(false);

/// Beta ties one rule to a graphics option: with fancy graphics leaves are see-through, so snow cannot lie
/// on them and their faces are drawn. The option reaches the leaves only once the first world is
/// shown, so the land around the spawn of the first world of a session is made as with fast graphics.
pub fn set_fancy_leaves(fancy: bool) { FANCY_LEAVES.store(fancy, Ordering::Relaxed); }
pub fn fancy_leaves() -> bool { FANCY_LEAVES.load(Ordering::Relaxed) }

/// Does the block fill its cell completely with something you cannot see through?
pub fn is_opaque_cube(id: u8) -> bool {
    match id {
        ids::LEAVES => !fancy_leaves(),
        ids::DOUBLE_SLAB => true,
        _ => info(id).opaque,
    }
}

/// Used by callers that need the number of items without a world, for example statistics.
pub fn drop_count(id: u8, meta: u8, rand: &mut JavaRandom) -> i32 { drops::count(id, meta, rand) }
