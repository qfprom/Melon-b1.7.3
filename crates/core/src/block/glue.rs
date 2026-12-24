//! The one place where block rules touch entities, tile entities, trees, weather and screens, which other
//! modules own. Everything a block needs from them goes through a function here.
// SWARM-STUB: bodies marked STUB wait for agents 1, 2, 5, 7 and 9. Signatures are what the block code needs.
use super::ids::*;
use crate::big_tree;
use crate::entity::{Entity, EntityKind};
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

/// A screen a right click opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Workbench(BlockPos),
    Furnace(BlockPos),
    Dispenser(BlockPos),
    Chest(BlockPos),
    /// Two chests side by side, upper half first.
    LargeChest(BlockPos, BlockPos),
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

thread_local! {
    static SPAWNED: RefCell<Vec<Spawn>> = const { RefCell::new(Vec::new()) };
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
    static MESSAGES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static HEALTH: RefCell<i32> = const { RefCell::new(20) };
    static IN_WEB: RefCell<bool> = const { RefCell::new(false) };
    static HELD: RefCell<i16> = const { RefCell::new(0) };
}

// STUB: what blocks asked for since the last call, readable by the parity probe and by the game until the
// player and object modules take these over.
pub fn take_spawned() -> Vec<Spawn> { SPAWNED.take() }
pub fn take_screens() -> Vec<Screen> { SCREENS.take() }
pub fn take_messages() -> Vec<&'static str> { MESSAGES.take() }
pub fn take_in_web() -> bool { IN_WEB.replace(false) }
pub fn set_held_item(id: i16) { HELD.set(id) }

// --- entities (agents 5 and 7) ---

/// STUB: items and TNT become entities; the other kinds do not exist yet and are only recorded.
pub fn spawn(world: &mut World, what: Spawn) {
    let (kind, size, motion) = match what {
        Spawn::Item { item, motion, .. } => (EntityKind::Item { id: item.id, count: item.count, damage: item.damage }, 0.25, motion),
        Spawn::Tnt { fuse, .. } => (EntityKind::PrimedTnt { fuse }, 0.98, None),
        _ => { SPAWNED.with_borrow_mut(|s| s.push(what)); return; }
    };
    let (Spawn::Item { x, y, z, .. } | Spawn::Tnt { x, y, z, .. }) = what else { return };
    let mut e = Entity { width: size, height: size, y_offset: size / 2.0, kind, ..Entity::default() };
    e.set_position(x, y, z);
    if let Some((mx, my, mz)) = motion { (e.motion_x, e.motion_y, e.motion_z) = (mx, my, mz); }
    world.spawn_entity(e);
    SPAWNED.with_borrow_mut(|s| s.push(what));
}
/// Is an entity that blocks building inside `area`?
pub fn entity_blocks(world: &World, area: &Aabb) -> bool { // STUB: ask the entity itself (Beta: dropped items never block)
    world.entities_in_aabb(area).into_iter().filter_map(|id| world.entity(id))
        .any(|e| !e.dead && !matches!(e.kind, EntityKind::Item { .. } | EntityKind::Lightning | EntityKind::None))
}
pub fn hurt(_world: &mut World, _entity: &mut Entity, amount: i32) { HEALTH.with_borrow_mut(|h| *h -= amount); } // STUB
pub fn health(_entity: &Entity) -> i32 { HEALTH.with_borrow(|h| *h) } // STUB
pub fn set_health(_entity: &mut Entity, value: i32) { HEALTH.set(value); } // STUB
pub fn heal(entity: &mut Entity, amount: i32) { let h = health(entity); set_health(entity, (h + amount).min(20)); } // STUB
/// Slow the entity down in a cobweb for this tick.
pub fn catch_in_web(_entity: &mut Entity) { IN_WEB.set(true); } // STUB
/// The entity stands in a portal.
pub fn enter_portal(_entity: &mut Entity) {} // STUB
/// Item ID in the entity's hand, 0 for none.
pub fn held_item(_entity: &Entity) -> i16 { HELD.with_borrow(|h| *h) } // STUB
pub fn say(_player: &mut Entity, key: &'static str) { MESSAGES.with_borrow_mut(|m| m.push(key)); } // STUB
pub fn open_screen(_world: &mut World, _player: &mut Entity, screen: Screen) { SCREENS.with_borrow_mut(|s| s.push(screen)); } // STUB

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepResult { Ok, NotNight, Other }
pub fn try_sleep(_world: &mut World, _player: &mut Entity, _bed: BlockPos) -> SleepResult { SleepResult::Other } // STUB
/// Is some player asleep in the bed whose head is at `bed`?
pub fn someone_sleeps_in(_world: &World, _bed: BlockPos) -> bool { false } // STUB
pub fn beds_work_here(_world: &World) -> bool { true } // STUB
pub fn explode(_world: &mut World, _x: f64, _y: f64, _z: f64, _power: f32, _fire: bool) {} // STUB

// --- weather (agent 2) ---

pub fn is_raining(_world: &World) -> bool { false } // STUB
/// Does rain fall on this very block?
pub fn rains_at(_world: &World, _p: BlockPos) -> bool { false } // STUB

// --- tile entities ---

const fn key(p: BlockPos) -> (i32, i32, i32) { (p.x, p.y, p.z) }

/// Create the tile entity that belongs to block `id`.
pub fn add_tile_entity(world: &mut World, p: BlockPos, id: u8) {
    if let Some(t) = TileEntity::for_block(id) { world.tile_entities.insert(key(p), t); }
}
pub fn remove_tile_entity(world: &mut World, p: BlockPos) { world.tile_entities.remove(&key(p)); }

/// Take every stack out of the container at `p`, in slot order.
pub fn take_contents(world: &mut World, p: BlockPos) -> Vec<ItemDrop> {
    let Some(store) = world.tile_entities.get_mut(&key(p)).and_then(|t| t.storage_mut()) else { return Vec::new() };
    (0..store.len()).filter_map(|slot| {
        let stack = store.get(slot)?;
        store.set(slot, None);
        Some(ItemDrop { id: stack.id, count: stack.count, damage: stack.damage })
    }).collect()
}
/// Take one item from a random used slot of the dispenser. Beta gives each dispenser its own unseeded generator.
pub fn take_random_item(world: &mut World, p: BlockPos) -> Option<ItemDrop> {
    let Some(TileEntity::Dispenser(d)) = world.tile_entities.get_mut(&key(p)) else { return None };
    let stack = with_block_rand(|rand| d.take_random(rand))?;
    Some(ItemDrop { id: stack.id, count: stack.count, damage: stack.damage })
}
/// Pitch of a note block, 0..=24, and whether it was powered when last checked.
pub fn note(world: &World, p: BlockPos) -> (u8, bool) {
    match world.tile_entities.get(&key(p)) { Some(&TileEntity::Note { note, powered }) => (note, powered), _ => (0, false) }
}
pub fn set_note(world: &mut World, p: BlockPos, note: u8, powered: bool) {
    world.tile_entities.insert(key(p), TileEntity::Note { note, powered });
}
/// Record in the jukebox, 0 for none.
pub fn record(world: &World, p: BlockPos) -> i32 {
    match world.tile_entities.get(&key(p)) { Some(&TileEntity::Jukebox { record }) => record, _ => 0 }
}
pub fn set_record(world: &mut World, p: BlockPos, record: i32) { world.tile_entities.insert(key(p), TileEntity::Jukebox { record }); }

/// Run `swap` while holding the tile entity at `p`, so it survives a block change (furnace lighting up).
pub fn keep_tile_entity<R>(world: &mut World, p: BlockPos, swap: impl FnOnce(&mut World) -> R) -> R {
    let kept = world.tile_entities.remove(&key(p));
    let r = swap(world);
    if let Some(t) = kept { world.tile_entities.insert(key(p), t); }
    r
}

// --- trees (agent 1) ---

/// The live world as the tree generators see it.
struct Grove<'a>(&'a mut World);

impl GenWorld for Grove<'_> {
    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 { self.0.block_id(x, y, z) }
    fn block_meta(&self, x: i32, y: i32, z: i32) -> u8 { self.0.block_meta(x, y, z) }
    fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_raw(x, y, z, id, meta) }
    fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_notify(x, y, z, id, meta) }
    fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 { self.0.sky_light(x, y, z) }
    fn full_light(&self, x: i32, y: i32, z: i32) -> u8 { self.0.get_light(x, y.clamp(0, 127), z) }
    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool { self.0.can_see_sky(x, y, z) }
    fn height(&self, x: i32, z: i32) -> i32 { self.0.height(x, z) }
    // Trees never fall, flow or hold anything.
    fn set_instant_fall(&mut self, _: bool) {}
    fn tick_immediately(&mut self, _: u8, _: i32, _: i32, _: i32, _: &mut JavaRandom) {}
    fn set_chest_slot(&mut self, _: i32, _: i32, _: i32, _: i32, _: i16, _: i8, _: i16) {}
    fn set_spawner_mob(&mut self, _: i32, _: i32, _: i32, _: &'static str) {}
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
    let mut grove = Grove(world);
    let grown = match tree {
        TreeKind::BigOak => big_tree::generate_with(&mut grove, &mut rand, p.x, p.y, p.z, big_tree::SAPLING_BALL_HEIGHT),
        _ => tree.grow(&mut grove, &mut rand, p.x, p.y, p.z),
    };
    world.rand = rand;
    grown
}

/// Random numbers Beta takes from a block's own unseeded generator (chest and furnace spills).
pub fn with_block_rand<R>(f: impl FnOnce(&mut JavaRandom) -> R) -> R {
    thread_local! { static RAND: RefCell<JavaRandom> = RefCell::new(JavaRandom::new(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64))); }
    RAND.with_borrow_mut(f)
}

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
