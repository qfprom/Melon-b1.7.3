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
use crate::tile_entity::{Chest, TileEntity};

const WORKBENCH: u8 = 58;

/// The window a player has open.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub at: Screen,
    pub slots: Container,
    /// Stores that left the world while the window was open: the block at `at` or its first half, and the second
    /// half. Until the window closes at the player's next turn, clicks still work on them.
    lost: Lost,
}

impl Window {
    pub fn new(at: Screen, slots: Container) -> Self { Self { at, slots, lost: Default::default() } }

    /// Look at the slots together with what is behind them in the world.
    pub fn with_storage<R>(&mut self, world: &mut World, f: impl FnOnce(&mut Container, &mut dyn Storage) -> R) -> R {
        let Self { at, slots, lost } = self;
        with_storage(world, *at, lost, |_, storage| f(slots, storage))
    }
}

type Lost = [Option<TileEntity>; 2];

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
    stack.is_some_and(|stack| use_stack_on(world, player, stack, (x, y, z), face))
}

/// Use this item from the player's hand on a block that has already refused the click.
pub fn use_stack_on(world: &mut World, player: i32, mut stack: ItemStack, (x, y, z): (i32, i32, i32), face: u8) -> bool {
    let before = Some(stack);
    let Some(user) = world.entity(player).map(user_of) else { return false };
    let used = use_on_block(&mut WorldHands { world, player }, &user, &mut stack, x, y, z, face);
    if let Some(e) = world.entity_mut(player) {
        let p = e.player_mut();
        p.inventory.set_selected(Some(stack));
        p.note_wear(before);
    }
    used
}

/// Use the item in hand by itself. True when that visibly did something.
pub fn use_item(world: &mut World, player: i32) -> bool {
    let Some(e) = world.entity_mut(player) else { return false };
    let user = user_of(e);
    let before = e.player().held();
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    let used = use_on_air(&mut WorldHands { world, player }, &user, &mut inventory);
    if let Some(e) = world.entity_mut(player) {
        let p = e.player_mut();
        p.inventory = inventory;
        p.note_wear(before);
    }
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
    p.window = Some(Window { at, slots: Container::new(kind), lost: Lost::default() });
}

/// Close the window, if any. What lies in the crafting grid or on the cursor falls out.
pub fn close_window(world: &mut World, e: &mut Entity) {
    let Some(mut window) = e.player_mut().window.take() else { return };
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    window.slots.close(&mut inventory, &mut Pockets { world, e });
    e.player_mut().inventory = inventory;
}

/// A portal takes the window away from the local player. Beta empties the grid of a workbench twice then, onto two
/// items that share each stack: what is picked up from one is gone from the other. Saving them makes two real ones.
pub(super) fn portal_shuts_window(world: &mut World, e: &mut Entity) {
    let Some(mut window) = e.player_mut().window.take_if(|w| matches!(w.at, Screen::Workbench(_))) else { return close_window(world, e) };
    if let Some(held) = e.player_mut().inventory.held.take() { throw_item(e, world, held, false); }
    let grid: Vec<ItemStack> = window.slots.grid.iter_mut().filter_map(Option::take).collect();
    let [first, second] = [(); 2].map(|()| grid.iter().map(|&stack| throw_item(e, world, stack, false)).collect::<Vec<_>>());
    for (a, b) in first.into_iter().zip(second) {
        for (id, other) in [(a, b), (b, a)] {
            if let Some(EntityKind::Item(item)) = world.entity_mut(id).map(|e| &mut e.kind) { item.twin = Some(other); }
        }
    }
}

/// Click a slot of the open window. Returns what the slot held before, which a client reports to its server.
pub fn click_window(world: &mut World, e: &mut Entity, slot: i32, button: u8, shift: bool) -> Option<ItemStack> {
    let mut window = e.player_mut().window.take()?;
    let mut inventory = std::mem::take(&mut e.player_mut().inventory);
    let before = with_storage(world, window.at, &mut window.lost, |world, storage| {
        window.slots.click(slot, button, shift, &mut inventory, storage, &mut Pockets { world, e })
    });
    let p = e.player_mut();
    (p.inventory, p.window) = (inventory, Some(window));
    before
}

/// What the open window shows, in slot order: the furnace, the dispenser, the chest or the two halves of a large
/// one. The cargo of a minecart comes as a chest. Includes what has left the world while the window was open, and
/// is empty for the player's own inventory and the workbench.
pub fn window_stores(world: &World, window: &Window) -> Vec<TileEntity> {
    if let Screen::Cart(id) = window.at {
        let cargo = match world.entity(id).map(|e| &e.kind) { Some(EntityKind::Minecart(c)) => &c.cargo[..], _ => &[] };
        return vec![window.lost[0].clone().unwrap_or_else(|| TileEntity::Chest(chest_of(cargo)))];
    }
    places(window.at).iter().zip(&window.lost)
        .filter_map(|(p, lost)| lost.as_ref().or_else(|| world.tile_entities.get(&(p.x, p.y, p.z))).cloned()).collect()
}

/// The blocks whose stores a window shows, in slot order.
fn places(at: Screen) -> Vec<BlockPos> {
    match at {
        Screen::Furnace(p) | Screen::Dispenser(p) | Screen::Chest(p) => vec![p],
        Screen::LargeChest(a, b) => vec![a, b],
        Screen::Inventory | Screen::Workbench(_) | Screen::Cart(_) => vec![],
    }
}

/// Run `f` with the storage behind a window. It works on a copy, which goes back to where it came from.
fn with_storage<R>(world: &mut World, at: Screen, lost: &mut Lost, f: impl FnOnce(&mut World, &mut dyn Storage) -> R) -> R {
    if let Screen::Cart(id) = at { return with_cargo(world, id, &mut lost[0], f); }
    // Made only when needed: an empty dispenser draws a seed.
    let empty = || match at {
        Screen::Furnace(_) => TileEntity::Furnace(Default::default()),
        Screen::Dispenser(_) => TileEntity::Dispenser(Default::default()),
        _ => TileEntity::Chest(Default::default()),
    };
    let same_kind = |t: &&TileEntity| matches!((at, *t),
        (Screen::Furnace(_), TileEntity::Furnace(_)) | (Screen::Dispenser(_), TileEntity::Dispenser(_))
        | (Screen::Chest(_) | Screen::LargeChest(..), TileEntity::Chest(_)));
    let places = places(at);
    // A store that is neither here nor remembered counts as lost and empty, so that no slot is ever missing.
    let mut stores: Vec<TileEntity> = places.iter().zip(lost.iter_mut()).map(|(p, lost)| match lost {
        Some(tile) => tile.clone(),
        None => match world.tile_entities.get(&(p.x, p.y, p.z)).filter(same_kind) {
            Some(tile) => tile.clone(),
            None => lost.insert(empty()).clone(),
        },
    }).collect();
    let mut halves = stores.iter_mut().filter_map(TileEntity::storage_mut);
    let out = match (halves.next(), halves.next()) {
        (Some(first), Some(second)) => f(world, &mut DoubleChest(first, second)),
        (Some(only), None) => f(world, only),
        _ => f(world, &mut NoStorage),
    };
    for ((p, tile), lost) in places.into_iter().zip(stores).zip(lost) {
        if lost.is_some() { *lost = Some(tile); continue; }
        world.tile_entities.insert((p.x, p.y, p.z), tile);
        world.touch_tile_entity(p.x, p.y, p.z);
    }
    out
}

fn with_cargo<R>(world: &mut World, cart: i32, lost: &mut Option<TileEntity>, f: impl FnOnce(&mut World, &mut dyn Storage) -> R) -> R {
    fn cargo(world: &mut World, cart: i32) -> Option<&mut Vec<Option<ItemStack>>> {
        match world.entity_mut(cart).map(|e| &mut e.kind) { Some(EntityKind::Minecart(c)) => Some(&mut c.cargo), _ => None }
    }
    let mut chest = match lost {
        Some(TileEntity::Chest(chest)) => chest.clone(),
        _ => match cargo(world, cart) {
            Some(slots) => chest_of(slots),
            None => { *lost = Some(TileEntity::Chest(Chest::default())); Chest::default() }
        },
    };
    let out = f(world, &mut chest);
    if lost.is_some() { *lost = Some(TileEntity::Chest(chest)); } else if let Some(slots) = cargo(world, cart) { *slots = chest.slots.to_vec(); }
    out
}

/// A chest with the cargo of a minecart, which may have been saved with fewer slots.
fn chest_of(cargo: &[Option<ItemStack>]) -> Chest {
    Chest { slots: std::array::from_fn(|slot| cargo.get(slot).copied().flatten()) }
}

/// A block's store leaves the world, with contents that were just thrown out (Beta leaves their stacks behind, at
/// count 0). Windows open on it keep it.
pub fn store_gone(world: &mut World, p: BlockPos, store: &TileEntity) {
    keep_for_windows(world, store, |at| places(at).iter().position(|&q| q == p));
}
/// The same for a chest minecart.
pub(super) fn cart_gone(world: &mut World, cart: i32, cargo: &[Option<ItemStack>]) {
    keep_for_windows(world, &TileEntity::Chest(chest_of(cargo)), |at| (at == Screen::Cart(cart)).then_some(0));
}

fn keep_for_windows(world: &mut World, store: &TileEntity, half: impl Fn(Screen) -> Option<usize>) {
    for e in &mut world.entities {
        let EntityKind::Player(p) = &mut e.kind else { continue };
        let Some(window) = &mut p.window else { continue };
        if let Some(half) = half(window.at) { window.lost[half].get_or_insert_with(|| store.clone()); }
    }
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

/// Once per tick: a window closes when what it belongs to is gone or too far away. The dead keep theirs until the
/// next tick begins, see `input::run`.
pub(super) fn check_window(e: &mut Entity, world: &mut World) {
    if world.remote { return; }
    let Some((at, lost)) = e.player().window.as_ref().map(|w| (w.at, w.lost.iter().any(Option::is_some))) else { return };
    if lost || !in_reach(e, world, at) { close_window(world, e); }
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
        // A map without data gets its number before anyone asks who carries it.
        maps.of(&mut stack, (world.spawn.0, world.spawn.2), world.dimension);
        e.player_mut().inventory.slots[slot] = Some(stack);
        let player = &*e;
        maps.tick(&mut stack, &me, (world.spawn.0, world.spawn.2), world.dimension, |id, map| {
            let who = if id == player.id { Some(player) } else { world.entity(id) };
            who.filter(|w| w.is_player() && !w.dead && w.player().inventory.contains(map)).map(holder)
        });
        if slot == selected { maps.explore(stack.damage, world, &me); }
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
