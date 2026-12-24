//! Right clicks and windows: what a player does with blocks, items and containers.
//!
//! Functions that change the world around the player take the player's ID, because blocks may not be placed
//! into whoever places them. The others get the player lifted out of the world.
use super::player::{swing_arm, throw_item, Stat, Target};
use super::*;
use crate::block::{self, Screen};
use crate::BlockPos;
use crate::container::{Container, ContainerHost, ContainerKind, DoubleChest, NoStorage, Storage};
use crate::item::usage::{use_on_air, use_on_block, ItemUser};
use crate::item::{def, ItemKind, MapHolder, WorldHands};
use crate::stats::{self, StatId};
use crate::tile_entity::TileEntity;

const WORKBENCH: u8 = 58;

/// The window a player has open.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub at: Screen,
    pub slots: Container,
}

// --- right click ---

/// One right click at whatever is under the crosshair.
pub fn right_click(world: &mut World, player: i32, target: Option<Target>) {
    match target {
        None => {}
        Some(Target::Entity(id)) => { world.with_entity(player, |e, w| super::player::interact(e, w, id)); }
        Some(Target::Block(hit)) => {
            let before = held(world, player);
            let used = use_block(world, player, (hit.x, hit.y, hit.z), hit.face);
            if used { if let Some(e) = world.entity_mut(player) { swing_arm(e); } }
            let Some(before) = before else { return };
            // Used on a block, the hand dips only while some of the stack is left.
            if held(world, player).is_some_and(|now| now.count != before.count) { dip_hand(world, player); }
            if used { return; }
        }
    }
    if use_item(world, player) { dip_hand(world, player); }
}

fn dip_hand(world: &mut World, player: i32) {
    if let Some(e) = world.entity_mut(player) { let dips = &mut e.player_mut().hand_dips; *dips = dips.wrapping_add(1); }
}

fn held(world: &World, player: i32) -> Option<ItemStack> { world.entity(player).and_then(|e| e.player().held()) }

/// Right click on a block: the block answers first, then the item in hand. True when either did.
pub fn use_block(world: &mut World, player: i32, (x, y, z): (i32, i32, i32), face: u8) -> bool {
    let id = world.block_id(x, y, z);
    let stack = held(world, player);
    if id > 0 && world.with_entity(player, |e, w| block::on_activated(w, x, y, z, id, e)) == Some(true) { return true; }
    let (Some(mut stack), Some(user)) = (stack, world.entity(player).map(user_of)) else { return false };
    let used = use_on_block(&mut WorldHands { world, player }, &user, &mut stack, x, y, z, face);
    if let Some(e) = world.entity_mut(player) { e.player_mut().inventory.set_selected(Some(stack)); }
    used
}

/// Use the item in hand by itself. True when that visibly did something.
pub fn use_item(world: &mut World, player: i32) -> bool {
    let Some(e) = world.entity_mut(player) else { return false };
    let user = user_of(e);
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    let used = use_on_air(&mut WorldHands { world, player }, &user, &mut inventory);
    if let Some(e) = world.entity_mut(player) { e.player_mut().inventory = inventory; }
    used
}

fn user_of(e: &Entity) -> ItemUser {
    ItemUser {
        x: e.x, y: e.y, z: e.z, prev_x: e.prev_x, prev_y: e.prev_y, prev_z: e.prev_z,
        yaw: e.yaw, pitch: e.pitch, prev_yaw: e.prev_yaw, prev_pitch: e.prev_pitch, y_offset: e.y_offset,
    }
}

// --- windows ---

/// Open a window. One that is still open closes first.
pub fn open_window(world: &mut World, e: &mut Entity, at: Screen) {
    close_window(world, e);
    let kind = match at {
        Screen::Inventory => ContainerKind::Player,
        Screen::Workbench(_) => ContainerKind::Workbench,
        Screen::Furnace(_) => ContainerKind::Furnace,
        Screen::Dispenser(_) => ContainerKind::Dispenser,
        Screen::Chest(_) | Screen::Cart(_) => ContainerKind::Chest { rows: 3 },
        Screen::LargeChest(..) => ContainerKind::Chest { rows: 6 },
    };
    let p = e.player_mut();
    if at == Screen::Inventory { p.stats.count(stats::OPEN_INVENTORY, 1); }
    p.window = Some(Window { at, slots: Container::new(kind) });
}

/// Close the window, if any. What lies in the crafting grid or on the cursor falls out.
pub fn close_window(world: &mut World, e: &mut Entity) {
    let Some(mut window) = e.player_mut().window.take() else { return };
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    window.slots.close(&mut inventory, &mut Pockets { world, e });
    e.player_mut().inventory = inventory;
}

/// Click a slot of the open window. Returns what the slot held before, which a client reports to its server.
pub fn click_window(world: &mut World, e: &mut Entity, slot: i32, button: u8, shift: bool) -> Option<ItemStack> {
    let mut window = e.player_mut().window.take()?;
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    let before = with_storage(world, window.at, |world, storage| {
        window.slots.click(slot, button, shift, &mut inventory, storage, &mut Pockets { world, e })
    });
    let p = e.player_mut();
    (p.inventory, p.window) = (inventory, Some(window));
    before
}

/// Run `f` with the storage behind a window. It is out of the world for that long.
pub fn with_storage<R>(world: &mut World, at: Screen, f: impl FnOnce(&mut World, &mut dyn Storage) -> R) -> R {
    let places: Vec<_> = match at {
        Screen::Furnace(p) | Screen::Dispenser(p) | Screen::Chest(p) => vec![(p.x, p.y, p.z)],
        Screen::LargeChest(a, b) => vec![(a.x, a.y, a.z), (b.x, b.y, b.z)],
        Screen::Cart(id) => return with_cargo(world, id, f),
        Screen::Inventory | Screen::Workbench(_) => vec![],
    };
    let mut tiles: Vec<Option<TileEntity>> = places.iter().map(|at| world.tile_entities.remove(at)).collect();
    let mut stores = tiles.iter_mut().filter_map(|t| t.as_mut().and_then(TileEntity::storage_mut));
    let out = match (stores.next(), stores.next()) {
        (Some(first), Some(second)) => f(world, &mut DoubleChest(first, second)),
        (Some(only), None) => f(world, only),
        _ => f(world, &mut NoStorage),
    };
    for (at, tile) in places.into_iter().zip(tiles) {
        if let Some(tile) = tile { world.tile_entities.insert(at, tile); }
        if let Some(c) = world.chunks.get_mut(&(at.0 >> 4, at.2 >> 4)) { c.modified = true; }
    }
    out
}

/// The 27 slots of a chest minecart.
struct Cargo(Vec<Option<ItemStack>>);

impl Storage for Cargo {
    fn len(&self) -> usize { 27 }
    fn get(&self, slot: usize) -> Option<ItemStack> { self.0.get(slot).copied().flatten() }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) { if let Some(s) = self.0.get_mut(slot) { *s = stack; } }
}

fn with_cargo<R>(world: &mut World, cart: i32, f: impl FnOnce(&mut World, &mut dyn Storage) -> R) -> R {
    fn cargo(world: &mut World, cart: i32) -> Option<&mut Vec<Option<ItemStack>>> {
        match world.entity_mut(cart).map(|e| &mut e.kind) { Some(EntityKind::Minecart(c)) => Some(&mut c.cargo), _ => None }
    }
    let Some(taken) = cargo(world, cart).map(std::mem::take) else { return f(world, &mut NoStorage) };
    let mut store = Cargo(taken);
    let out = f(world, &mut store);
    if let Some(slots) = cargo(world, cart) { *slots = store.0; }
    out
}

/// Can the player still use what the window belongs to?
fn in_reach(e: &Entity, world: &World, at: Screen) -> bool {
    let near = |p: BlockPos| {
        let [dx, dy, dz] = [e.x - (p.x as f64 + 0.5), e.y - (p.y as f64 + 0.5), e.z - (p.z as f64 + 0.5)];
        dx * dx + dy * dy + dz * dz <= 64.0
    };
    let holds = |p: BlockPos| near(p) && world.tile_entities.get(&(p.x, p.y, p.z)).is_some_and(|t| t.storage().is_some());
    match at {
        Screen::Inventory => true,
        Screen::Workbench(p) => near(p) && world.block_id(p.x, p.y, p.z) == WORKBENCH,
        Screen::Furnace(p) | Screen::Dispenser(p) | Screen::Chest(p) => holds(p),
        Screen::LargeChest(a, b) => holds(a) && holds(b),
        Screen::Cart(id) => world.entity(id).is_some_and(|c| {
            let [dx, dy, dz] = [e.x - c.x, e.y - c.y, e.z - c.z];
            !c.dead && dx * dx + dy * dy + dz * dz <= 64.0
        }),
    }
}

/// Once per tick: a window closes when its owner is gone or too far away.
pub(super) fn check_window(e: &mut Entity, world: &mut World) {
    if world.remote { return; }
    let Some(at) = e.player().window.as_ref().map(|w| w.at) else { return };
    if !e.is_alive() || !in_reach(e, world, at) { close_window(world, e); }
}

/// Where clicks put what leaves the window.
struct Pockets<'a> { world: &'a mut World, e: &'a mut Entity }

impl ContainerHost for Pockets<'_> {
    fn drop_stack(&mut self, stack: ItemStack) { throw_item(self.e, self.world, stack, false); }
    fn add_stat(&mut self, stat: StatId, amount: i32) { self.e.player_mut().stats.count(stat, amount); }
    fn new_map(&mut self) -> i16 { self.world.craft_map(self.e.x, self.e.z) }
}

// --- maps ---

/// Every map in the inventory notes who carries it. The one in hand also draws the land around.
pub(super) fn update_maps(e: &mut Entity, world: &mut World) {
    if world.remote { return; }
    let is_map = |s: &ItemStack| def(s.id).is_some_and(|d| d.kind == ItemKind::Map);
    if !e.player().inventory.slots.iter().flatten().any(is_map) { return; }
    let holder = |e: &Entity| MapHolder { id: e.id, x: e.x, z: e.z, yaw: e.yaw, dimension: e.player().dimension };
    let me = holder(e);
    for stack in e.player().inventory.slots.iter().flatten().filter(|s| is_map(s)) { world.read_map(stack.damage); }
    let numbered = world.maps.last_id;
    let mut maps = std::mem::take(&mut world.maps);
    let selected = e.player().inventory.selected;
    for slot in 0..e.player().inventory.slots.len() {
        let Some(mut stack) = e.player().inventory.slots[slot].filter(is_map) else { continue };
        let player = &*e;
        maps.tick(&mut stack, &me, slot == selected, (world.spawn.0, world.spawn.2), &*world, |id, map| {
            let who = if id == player.id { Some(player) } else { world.entity(id) };
            who.filter(|w| w.is_player() && !w.dead && w.player().inventory.contains(map)).map(holder)
        });
        e.player_mut().inventory.slots[slot] = Some(stack);
    }
    world.maps = maps;
    if world.maps.last_id != numbered { world.keep_map_number(); }
}

// --- picking up ---

/// Achievements for picking an item off the ground.
pub(super) fn picked_up(e: &mut Entity, item: i16) {
    match item {
        17 => e.player_mut().stats.count(stats::MINE_WOOD, 1),
        334 => e.player_mut().stats.count(stats::KILL_COW, 1),
        _ => {}
    }
}

/// A pig with a player on its back fell far.
pub(super) fn pig_fell(pig: &Entity, world: &mut World, distance: f32) {
    if distance <= 5.0 { return; }
    if let Some(r) = pig.rider.and_then(|r| world.entity_mut(r)).filter(|r| r.is_player()) { r.player_mut().stats.add(Stat::FlyPig, 1); }
}
