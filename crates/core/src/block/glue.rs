//! The one place where block rules touch entities, tile entities, trees, weather and screens, which other
//! modules own. Everything a block needs from them goes through a function here.
use super::ids::*;
use crate::big_tree;
use crate::entity::{env, living, objects, player, using, Entity, EntityKind};
use crate::item::ItemStack;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::populate::{GenWorld, TreeKind};
use crate::tile_entity::TileEntity;
use crate::world::World;
use crate::BlockPos;
use std::cell::RefCell;

/// Items leaving a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemDrop { pub id: i16, pub count: i8, pub damage: i16 }

/// What a window belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The player's own inventory.
    Inventory,
    Workbench(BlockPos),
    Furnace(BlockPos),
    Dispenser(BlockPos),
    Chest(BlockPos),
    /// Two chests side by side, upper half first.
    LargeChest(BlockPos, BlockPos),
    /// The chest minecart with this entity ID.
    Cart(i32),
}

/// Something a block put into the world as an entity.
#[derive(Debug, Clone, PartialEq)]
pub enum Spawn {
    Item { item: ItemDrop, x: f64, y: f64, z: f64, pickup_delay: i32, motion: Option<(f64, f64, f64)> },
    FallingBlock { id: u8, x: f64, y: f64, z: f64 },
    Tnt { x: f64, y: f64, z: f64, fuse: i32 },
    /// Arrow, egg or snowball shot by a dispenser in direction (dx, dz).
    Projectile { item: i16, x: f64, y: f64, z: f64, dx: i32, dz: i32 },
}

// --- entities ---

/// Turn `what` into an entity and add it to the world.
pub fn spawn(world: &mut World, what: Spawn) {
    let e = match what {
        Spawn::Item { item, x, y, z, pickup_delay, motion } => {
            let mut e = objects::dropped_item(x, y, z, ItemStack::new(item.id, item.count, item.damage));
            if let EntityKind::Item(i) = &mut e.kind { i.pickup_delay = pickup_delay; }
            if let Some(m) = motion { (e.motion_x, e.motion_y, e.motion_z) = m; }
            e
        }
        Spawn::FallingBlock { id, x, y, z } => objects::falling_block(x, y, z, id),
        Spawn::Tnt { x, y, z, fuse } => {
            let mut e = objects::primed_tnt(x, y, z);
            if let EntityKind::PrimedTnt(t) = &mut e.kind { t.fuse = fuse; }
            e
        }
        Spawn::Projectile { item, x, y, z, dx, dz } => objects::dispensed(item, x, y, z, dx, dz),
    };
    world.spawn_entity(e);
}
/// Is an entity that blocks building inside `area`?
pub fn entity_blocks(world: &World, area: &Aabb) -> bool { env::is_occupied(world, area) }
/// Hurt an entity that touches a block; nobody is to blame.
pub fn hurt(world: &mut World, entity: &mut Entity, amount: i32) { entity.hurt(world, None, amount); }
pub fn health(entity: &Entity) -> i32 { entity.living.health }
pub fn heal(entity: &mut Entity, amount: i32) { living::heal(entity, amount); }
/// Slow the entity down in a cobweb for this tick.
pub fn catch_in_web(entity: &mut Entity) { entity.in_web = true; }
/// The entity stands in a portal.
pub fn enter_portal(entity: &mut Entity) { entity.behavior().in_portal(entity); }
/// Item ID in the entity's hand, 0 for none.
pub fn held_item(entity: &Entity) -> i16 { entity.behavior().held_item(entity).map_or(0, |s| s.id) }
pub fn open_screen(world: &mut World, player: &mut Entity, screen: Screen) { using::open_window(world, player, screen); }
/// Right click on a bed. The player module owns sleeping.
pub fn use_bed(world: &mut World, user: &mut Entity, bed: BlockPos) {
    if let player::BedUse::Explodes(at) = player::use_bed(user, world, (bed.x, bed.y, bed.z)) {
        explode(world, at.x, at.y, at.z, 5.0, true);
    }
}
/// Blow up. The one who touched the block gets hurt like everyone else, so he must be back in the world first.
pub fn explode(world: &mut World, x: f64, y: f64, z: f64, power: f32, fire: bool) {
    world.once_all_are_back(move |world| { crate::explosion::explode(world, None, x, y, z, power, fire); });
}

// --- weather (agent 2) ---

pub fn is_raining(world: &World) -> bool { world.weather.is_raining() }
/// Does rain fall on this very block?
pub fn rains_at(world: &World, p: BlockPos) -> bool { world.is_rained_on(p.x, p.y, p.z) }

// --- tile entities ---

const fn key(p: BlockPos) -> (i32, i32, i32) { (p.x, p.y, p.z) }

/// Create the tile entity that belongs to block `id`. On a joined client the block that was here before has not
/// taken its own away. That one leaves the map but goes on ticking, as in Beta.
pub fn add_tile_entity(world: &mut World, p: BlockPos, id: u8) {
    if let Some(t) = TileEntity::for_block(id) { world.tile_entities.add(key(p), t, true); }
}
pub fn remove_tile_entity(world: &mut World, p: BlockPos) {
    let Some(gone) = world.tile_entities.remove(&key(p)) else { return };
    if gone.storage().is_some() { using::store_gone(world, p, &gone); }
}

/// Take every stack out of the container at `p`, in slot order. Stacks of count 0 stay behind, as in Beta, where
/// a window that is open on a breaking container still shows them.
pub fn take_contents(world: &mut World, p: BlockPos) -> Vec<ItemDrop> {
    let Some(store) = world.tile_entities.get_mut(&key(p)).and_then(|t| t.storage_mut()) else { return Vec::new() };
    (0..store.len()).filter_map(|slot| {
        let stack = store.get(slot)?;
        store.set(slot, Some(ItemStack { count: 0, ..stack }));
        Some(ItemDrop { id: stack.id, count: stack.count, damage: stack.damage })
    }).collect()
}
/// Take one item from a random used slot of the dispenser.
pub fn take_random_item(world: &mut World, p: BlockPos) -> Option<ItemDrop> {
    let Some(TileEntity::Dispenser(d)) = world.tile_entities.get_mut(&key(p)) else { return None };
    let mut rand = d.rand.clone();
    let taken = d.take_random(&mut rand);
    d.rand = rand;
    let stack = taken?;
    world.touch_tile_entity(p.x, p.y, p.z);
    Some(ItemDrop { id: stack.id, count: stack.count, damage: stack.damage })
}
/// Pitch of a note block, 0..=24, and whether it was powered when last checked.
pub fn note(world: &World, p: BlockPos) -> (u8, bool) {
    match world.tile_entities.get(&key(p)) { Some(&TileEntity::Note { note, powered }) => (note, powered), _ => (0, false) }
}
/// Beta does not save a chunk because a note block gained or lost power, so this alone does not mark it.
pub fn set_note(world: &mut World, p: BlockPos, note: u8, powered: bool) {
    world.tile_entities.insert(key(p), TileEntity::Note { note, powered });
}
/// Record in the jukebox, 0 for none.
pub fn record(world: &World, p: BlockPos) -> i32 {
    match world.tile_entities.get(&key(p)) { Some(&TileEntity::Jukebox { record }) => record, _ => 0 }
}
pub fn set_record(world: &mut World, p: BlockPos, record: i32) {
    world.tile_entities.insert(key(p), TileEntity::Jukebox { record });
    world.touch_tile_entity(p.x, p.y, p.z);
}

/// Run `swap` while holding the tile entity at `p`, so it survives a block change (furnace lighting up).
pub fn keep_tile_entity<R>(world: &mut World, p: BlockPos, swap: impl FnOnce(&mut World) -> R) -> R {
    let kept = world.tile_entities.remove(&key(p));
    let r = swap(world);
    if let Some(t) = kept { world.tile_entities.insert(key(p), t); }
    r
}

// --- trees (agent 1) ---

/// The live world as the feature generators see it: trees grown from saplings and chunk population.
pub struct LiveWorld<'a>(pub &'a mut World);

impl GenWorld for LiveWorld<'_> {
    fn block_id(&mut self, x: i32, y: i32, z: i32) -> u8 {
        if (0..128).contains(&y) { self.0.reach(x, z); }
        self.0.block_id(x, y, z)
    }
    fn block_meta(&mut self, x: i32, y: i32, z: i32) -> u8 {
        if (0..128).contains(&y) { self.0.reach(x, z); }
        self.0.block_meta(x, y, z)
    }
    fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_raw(x, y, z, id, meta) }
    fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_notify(x, y, z, id, meta) }
    fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 { self.0.sky_light(x, y, z) }
    fn full_light(&mut self, x: i32, y: i32, z: i32) -> u8 {
        if y >= 0 { self.0.reach(x, z); }
        self.0.stored_light(x, y, z)
    }
    fn can_see_sky(&mut self, x: i32, y: i32, z: i32) -> bool {
        self.0.reach(x, z);
        self.0.can_see_sky(x, y, z)
    }
    fn height(&self, x: i32, z: i32) -> i32 { self.0.height(x, z) }
    // Beta's flag only matters while springs run their ticks at once, and `immediate_ticks` covers that.
    fn set_instant_fall(&mut self, _: bool) {}
    /// Beta hands the populating random to this first tick, but only thinning lava would draw from it and a
    /// spring starts as a source. Everything the tick sets off draws from the world.
    fn tick_immediately(&mut self, id: u8, x: i32, y: i32, z: i32, _: &mut JavaRandom) {
        self.0.immediate_ticks = true;
        super::update_tick(self.0, x, y, z, id);
        self.0.immediate_ticks = false;
    }
    fn set_chest_slot(&mut self, x: i32, y: i32, z: i32, slot: i32, item: i16, count: i8, damage: i16) {
        if let Some(store) = self.0.tile_entities.get_mut(&(x, y, z)).and_then(|t| t.storage_mut()) {
            store.set(slot as usize, Some(ItemStack::new(item, count, damage)));
        }
    }
    fn set_spawner_mob(&mut self, x: i32, y: i32, z: i32, mob: &'static str) {
        if let Some(TileEntity::MobSpawner(s)) = self.0.tile_entities.get_mut(&(x, y, z)) { s.mob = mob.into(); }
    }
}

/// Grow a tree for a sapling of `kind` (1 spruce, 2 birch, else oak; `big` for the large oak).
/// Draws come from the world's own generator.
pub fn grow_tree(world: &mut World, p: BlockPos, kind: u8, big: bool) -> bool {
    let tree = match (kind, big) {
        (1, _) => TreeKind::Spruce,
        (2, _) => TreeKind::Birch,
        (_, true) => TreeKind::BigOak,
        _ => TreeKind::Oak,
    };
    // Setting tree blocks draws nothing, so the generator can be out of the world meanwhile.
    let mut rand = world.rand.clone();
    let mut grove = LiveWorld(world);
    let grown = match tree {
        TreeKind::BigOak => big_tree::generate_with(&mut grove, &mut rand, p.x, p.y, p.z, big_tree::SAPLING_BALL_HEIGHT),
        _ => tree.grow(&mut grove, &mut rand, p.x, p.y, p.z),
    };
    world.rand = rand;
    grown
}

/// Random numbers Beta takes from a block's own unseeded generator (chest and furnace spills).
pub fn with_block_rand<R>(f: impl FnOnce(&mut JavaRandom) -> R) -> R { BLOCK_RAND.with_borrow_mut(f) }
/// Restart that generator, so a harness can replay a run.
pub fn seed_block_rand(seed: i64) { BLOCK_RAND.set(JavaRandom::new(seed)); }
thread_local! { static BLOCK_RAND: RefCell<JavaRandom> = RefCell::new(crate::entity::unseeded::new_random()); }

/// Does a torch or lever-like block accept the block at `p` as a floor?
pub fn is_torch_floor(world: &World, p: BlockPos) -> bool { world.solid_cube_at(p) || world.id_at(p) == FENCE }

/// Item IDs the block rules mention.
pub mod items {
    pub const FLINT_AND_STEEL: i16 = 259;
    pub const ARROW: i16 = 262;
    pub const SEEDS: i16 = 295;
    pub const SNOWBALL: i16 = 332;
    pub const EGG: i16 = 344;
    pub const SHEARS: i16 = 359;
}
