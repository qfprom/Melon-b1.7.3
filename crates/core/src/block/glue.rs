//! The one place where block rules touch entities, tile entities, trees, weather and screens, which other
//! modules own. Everything a block needs from them goes through a function here.
// SWARM-STUB: bodies marked STUB wait for agents 1, 2, 5, 7 and 9. Signatures are what the block code needs.
use super::ids::*;
use crate::entity::Entity;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::World;
use crate::BlockPos;
use std::cell::RefCell;
use std::collections::HashMap;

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
    static NOTES: RefCell<HashMap<BlockPos, (u8, bool)>> = RefCell::new(HashMap::new());
    static RECORDS: RefCell<HashMap<BlockPos, i32>> = RefCell::new(HashMap::new());
}

/// STUB: replaced by reading `world.entities` once the entity modules exist.
pub fn take_spawned() -> Vec<Spawn> { SPAWNED.take() }
pub fn take_screens() -> Vec<Screen> { SCREENS.take() }
pub fn take_messages() -> Vec<&'static str> { MESSAGES.take() }

// --- entities (agents 5 and 7) ---

pub fn spawn(world: &mut World, what: Spawn) {
    use crate::entity::{objects, EntityKind};
    let e = match what {
        Spawn::Item { item, x, y, z, pickup_delay, motion } => {
            let mut e = objects::dropped_item(x, y, z, crate::item::ItemStack::new(item.id, item.count, item.damage));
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
pub fn entity_blocks(world: &World, area: &Aabb) -> bool { !world.entities_in_aabb(area).is_empty() } // STUB
pub fn hurt(world: &mut World, entity: &mut Entity, amount: i32) { entity.attack(world, None, amount); }
pub fn health(_entity: &Entity) -> i32 { HEALTH.with_borrow(|h| *h) } // STUB
pub fn set_health(_entity: &mut Entity, value: i32) { HEALTH.set(value); } // STUB
pub fn heal(entity: &mut Entity, amount: i32) { let h = health(entity); set_health(entity, (h + amount).min(20)); } // STUB
/// Slow the entity down in a cobweb for this tick.
pub fn catch_in_web(entity: &mut Entity) { entity.in_web = true; }
pub fn take_in_web() -> bool { IN_WEB.replace(false) }
/// The entity stands in a portal. Beta ignores entities that ride or carry another.
pub fn enter_portal(_entity: &mut Entity) {} // STUB
/// Item ID in the entity's hand, 0 for none.
pub fn held_item(_entity: &Entity) -> i16 { 0 } // STUB
pub fn say(_player: &mut Entity, key: &'static str) { MESSAGES.with_borrow_mut(|m| m.push(key)); } // STUB
pub fn open_screen(_world: &mut World, _player: &mut Entity, screen: Screen) { SCREENS.with_borrow_mut(|s| s.push(screen)); } // STUB

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepResult { Ok, NotNight, Other }
pub fn try_sleep(_world: &mut World, _player: &mut Entity, _bed: BlockPos) -> SleepResult { SleepResult::Other } // STUB
/// Is some player asleep in the bed whose head is at `bed`?
pub fn someone_sleeps_in(_world: &World, _bed: BlockPos) -> bool { false } // STUB
pub fn beds_work_here(_world: &World) -> bool { true } // STUB
pub fn explode(world: &mut World, x: f64, y: f64, z: f64, power: f32, fire: bool) { crate::explosion::explode(world, None, x, y, z, power, fire); }

// --- weather (agent 2) ---

pub fn is_raining(world: &World) -> bool { world.weather.is_raining() }
/// Does rain fall on this very block?
pub fn rains_at(world: &World, p: BlockPos) -> bool { world.is_rained_on(p.x, p.y, p.z) }

// --- tile entities (agent 9) ---

/// Create the tile entity that belongs to block `id`.
pub fn add_tile_entity(_world: &mut World, _p: BlockPos, _id: u8) {} // STUB
pub fn remove_tile_entity(world: &mut World, p: BlockPos) { // STUB
    world.tile_entities.remove(&(p.x, p.y, p.z));
    NOTES.with_borrow_mut(|n| n.remove(&p));
    RECORDS.with_borrow_mut(|r| r.remove(&p));
}
/// Take every stack out of the container at `p`.
pub fn take_contents(_world: &mut World, _p: BlockPos) -> Vec<ItemDrop> { Vec::new() } // STUB
/// Take one item from a random used slot of the dispenser, with the dispenser's own random numbers.
pub fn take_random_item(_world: &mut World, _p: BlockPos) -> Option<ItemDrop> { None } // STUB
/// Pitch of a note block, 0..=24, and whether it was powered when last checked.
pub fn note(_world: &World, p: BlockPos) -> (u8, bool) { NOTES.with_borrow(|n| n.get(&p).copied().unwrap_or((0, false))) } // STUB
pub fn set_note(_world: &mut World, p: BlockPos, pitch: u8, powered: bool) { NOTES.with_borrow_mut(|n| n.insert(p, (pitch, powered))); } // STUB
/// Record in the jukebox, 0 for none.
pub fn record(_world: &World, p: BlockPos) -> i32 { RECORDS.with_borrow(|n| n.get(&p).copied().unwrap_or(0)) } // STUB
pub fn set_record(_world: &mut World, p: BlockPos, item: i32) { RECORDS.with_borrow_mut(|n| n.insert(p, item)); } // STUB
/// Run `swap` while holding the tile entity at `p`, so it survives a block change (furnace lighting up).
pub fn keep_tile_entity<R>(world: &mut World, p: BlockPos, swap: impl FnOnce(&mut World) -> R) -> R {
    let kept = world.tile_entities.remove(&(p.x, p.y, p.z));
    let r = swap(world);
    if let Some(t) = kept { world.tile_entities.insert((p.x, p.y, p.z), t); }
    r
}

// --- trees (agent 1) ---

/// Grow a tree for a sapling of `kind` (1 spruce, 2 birch, else oak; `big` for the large oak).
pub fn grow_tree(world: &mut World, rand: &mut JavaRandom, p: BlockPos, kind: u8, big: bool) -> bool { // STUB
    let _ = (world, rand, p, kind, big);
    false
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
