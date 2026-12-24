//! The one place where block rules touch entities, tile entities, trees, weather and screens, which other
//! modules own. Everything a block needs from them goes through a function here.
// SWARM-STUB: bodies marked STUB wait for agents 1, 2, 5, 7 and 9. Signatures are what the block code needs.
use super::ids::*;
use crate::big_tree;
use crate::entity::{env, living, player, Entity, EntityKind, FallingSandData, PrimedTntData};
use crate::item::ItemStack;
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::populate::{GenWorld, TreeKind};
use crate::tile_entity::TileEntity;
use crate::world::{BlockCall, BlockHook, World};
use crate::BlockPos;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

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
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
}

/// Screens that right clicks opened since the last call. Whoever drives the player shows them.
pub fn take_screens() -> Vec<Screen> { SCREENS.take() }

// --- entities ---

/// Turn `what` into an entity and add it to the world.
pub fn spawn(world: &mut World, what: Spawn) {
    let e = match what {
        Spawn::Item { item, x, y, z, pickup_delay, motion } => {
            let mut e = Entity::new_item(x, y, z, ItemStack::new(item.id, item.count, item.damage));
            if let EntityKind::Item(i) = &mut e.kind { i.pickup_delay = pickup_delay; }
            if let Some(m) = motion { (e.motion_x, e.motion_y, e.motion_z) = m; }
            e
        }
        // SWARM-STUB (agent 7): the plain constructor until the object module is merged.
        Spawn::FallingBlock { id, x, y, z } => at(EntityKind::FallingSand(FallingSandData { block_id: id, fall_time: 0 }), x, y, z),
        Spawn::Tnt { x, y, z, fuse } => at(EntityKind::PrimedTnt(PrimedTntData { fuse }), x, y, z),
        Spawn::Projectile { item, x, y, z, .. } => at(match item {
            items::ARROW => EntityKind::Arrow(Default::default()),
            items::EGG => EntityKind::Egg(Default::default()),
            _ => EntityKind::Snowball(Default::default()),
        }, x, y, z),
    };
    world.spawn_entity(e);
}
fn at(kind: EntityKind, x: f64, y: f64, z: f64) -> Entity {
    let mut e = Entity::new(kind);
    e.set_position(x, y, z);
    e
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
pub fn open_screen(_world: &mut World, _player: &mut Entity, screen: Screen) { SCREENS.with_borrow_mut(|s| s.push(screen)); }
/// Right click on a bed. The player module owns sleeping.
pub fn use_bed(world: &mut World, user: &mut Entity, bed: BlockPos) {
    if let player::BedUse::Explodes(at) = player::use_bed(user, world, (bed.x, bed.y, bed.z)) {
        explode(world, at.x, at.y, at.z, 5.0, true);
    }
}
pub fn explode(_world: &mut World, _x: f64, _y: f64, _z: f64, _power: f32, _fire: bool) {} // SWARM-STUB (agent 7)

// --- weather (agent 2) ---

pub fn is_raining(world: &World) -> bool { world.weather.is_raining() }
/// Does rain fall on this very block?
pub fn rains_at(world: &World, p: BlockPos) -> bool { world.is_rained_on(p.x, p.y, p.z) }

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

/// The live world as the feature generators see it: trees grown from saplings and chunk population.
pub struct LiveWorld<'a>(pub &'a mut World);

impl GenWorld for LiveWorld<'_> {
    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 { self.0.block_id(x, y, z) }
    fn block_meta(&self, x: i32, y: i32, z: i32) -> u8 { self.0.block_meta(x, y, z) }
    fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_raw(x, y, z, id, meta) }
    fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.0.set_block_notify(x, y, z, id, meta) }
    fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 { self.0.sky_light(x, y, z) }
    fn full_light(&self, x: i32, y: i32, z: i32) -> u8 { self.0.get_light(x, y.clamp(0, 127), z) }
    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool { self.0.can_see_sky(x, y, z) }
    fn height(&self, x: i32, z: i32) -> i32 { self.0.height(x, z) }
    // Beta's flag only matters while springs run their ticks at once, and `immediate_ticks` covers that.
    fn set_instant_fall(&mut self, _: bool) {}
    fn tick_immediately(&mut self, id: u8, x: i32, y: i32, z: i32, rand: &mut JavaRandom) {
        let w = &mut *self.0;
        // The first tick draws from `rand`, the ticks it sets off draw from the world. A hook sees them start.
        let own = Arc::new(Mutex::new(std::mem::replace(&mut w.rand, rand.clone())));
        let shared = own.clone();
        let nested: BlockHook = Arc::new(move |w, call, x, y, z, id| match call {
            BlockCall::Placed => super::on_placed(w, x, y, z, id),
            BlockCall::Removed => super::on_removed(w, x, y, z, id),
            BlockCall::Neighbor(from) => super::on_neighbor_change(w, x, y, z, id, from),
            BlockCall::Tick => {
                let hook = w.block_hook.take();
                std::mem::swap(&mut w.rand, &mut shared.lock().unwrap());
                super::update_tick(w, x, y, z, id);
                std::mem::swap(&mut w.rand, &mut shared.lock().unwrap());
                w.block_hook = hook;
            }
        });
        let outer = w.block_hook.replace(nested);
        w.immediate_ticks = true;
        super::update_tick(w, x, y, z, id);
        w.immediate_ticks = false;
        w.block_hook = outer;
        std::mem::swap(&mut w.rand, &mut own.lock().unwrap());
        *rand = own.lock().unwrap().clone();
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
