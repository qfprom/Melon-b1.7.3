//! What using an item does: on air, on a block, on an entity, and as a weapon or tool.
//!
//! The rules talk to the world through [`ItemWorld`], in the order the game does, because sounds, block
//! updates and random draws depend on that order. `tools/test_item_use_parity.py` compares the call logs.

use super::registry::{def, placed_meta, ItemKind};
use super::stack::ItemStack;
use super::Inventory;
use crate::dimension::{evaporate_pitch, EVAPORATE_VOLUME};
use crate::java_random::JavaRandom;
use crate::math_helper::{cos, sin};
use crate::stats::{self, StatId};
use std::f32::consts::PI;

/// The player as the item rules see them. `prev_*` are last tick's values.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ItemUser {
    pub x: f64, pub y: f64, pub z: f64,
    pub prev_x: f64, pub prev_y: f64, pub prev_z: f64,
    pub yaw: f32, pub pitch: f32,
    pub prev_yaw: f32, pub prev_pitch: f32,
    pub y_offset: f32,
}

/// Something an item puts into the world. The user is the thrower or shooter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemSpawn {
    Arrow, Snowball, Egg, FishHook,
    Boat { x: f64, y: f64, z: f64 },
    /// `kind` 0 empty, 1 chest, 2 furnace.
    Minecart { x: f64, y: f64, z: f64, kind: u8 },
}

/// Block hit by a look ray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayTarget { pub x: i32, pub y: i32, pub z: i32, pub side: u8 }

/// Everything items do to the world and to their user.
pub trait ItemWorld {
    fn remote(&self) -> bool;
    /// Water boils away here (the Nether).
    fn water_boils(&self) -> bool;
    fn block(&self, x: i32, y: i32, z: i32) -> u8;
    fn meta(&self, x: i32, y: i32, z: i32) -> u8;
    /// Material that stops movement.
    fn solid_material(&self, id: u8) -> bool;
    /// Opaque full cube.
    fn normal_cube(&self, x: i32, y: i32, z: i32) -> bool;
    /// The block's own placement rule at this cell.
    fn can_place_at(&self, id: u8, x: i32, y: i32, z: i32) -> bool;
    /// The full check: the cell is replaceable, no entity is in the way and the block accepts this side.
    fn can_build(&self, id: u8, x: i32, y: i32, z: i32, side: u8) -> bool;
    fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool;
    /// Beta's other setter, for blocks without metadata: nothing happens where this ID already is, and a joined
    /// client does not tell the new block until the server has answered.
    fn set_block_id(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// Placement callbacks: first the clicked side, then the builder's direction.
    fn placed(&mut self, x: i32, y: i32, z: i32, id: u8, side: u8);
    /// While paused, block changes do not notify neighbours.
    fn pause_updates(&mut self, paused: bool);
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8);
    /// Nearest block on the line. Water and lava sources count when `liquids` is set.
    fn ray(&self, from: [f64; 3], to: [f64; 3], liquids: bool) -> Option<RayTarget>;

    /// Step sound of a block: name, volume, pitch.
    fn block_sound(&self, id: u8) -> (&'static str, f32, f32);
    fn sound(&mut self, x: f64, y: f64, z: f64, name: &'static str, volume: f32, pitch: f32);
    fn aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32);
    fn particle(&mut self, name: &'static str, x: f64, y: f64, z: f64);

    /// The `Random` shared by all items.
    fn item_rand(&mut self) -> &mut JavaRandom;
    fn world_rand(&mut self) -> &mut JavaRandom;
    /// `Math.random()`.
    fn loose_random(&mut self) -> f64;

    fn spawn(&mut self, what: ItemSpawn);
    /// Hang a painting on the wall behind this cell; false when none fits. On a client it only checks.
    fn hang_painting(&mut self, x: i32, y: i32, z: i32, direction: u8) -> bool;
    /// Pull in the user's fishing line: the wear for the rod, or `None` when no line is out.
    fn reel_in(&mut self) -> Option<i16>;
    fn edit_sign(&mut self, x: i32, y: i32, z: i32);
    fn insert_record(&mut self, x: i32, y: i32, z: i32, item: i16);
    /// Bone meal on a sapling.
    fn grow_sapling(&mut self, x: i32, y: i32, z: i32);
    /// Bone meal on wheat.
    fn ripen_crops(&mut self, x: i32, y: i32, z: i32);

    fn swing(&mut self);
    fn heal(&mut self, amount: i32);
    fn add_stat(&mut self, stat: StatId, amount: i32);
}

const GRASS: u8 = 2;
const DIRT: u8 = 3;
const SAPLING: u8 = 6;
const WATER: [u8; 2] = [8, 9];
const LAVA: [u8; 2] = [10, 11];
const BED: u8 = 26;
const TALL_GRASS: u8 = 31;
const DANDELION: u8 = 37;
const ROSE: u8 = 38;
const FIRE: u8 = 51;
const REDSTONE_WIRE: u8 = 55;
const CROPS: u8 = 59;
const FARMLAND: u8 = 60;
const SIGN_POST: u8 = 63;
const WALL_SIGN: u8 = 68;
const SNOW_LAYER: u8 = 78;
const JUKEBOX: u8 = 84;
const RAILS: [u8; 3] = [27, 28, 66];

const TOP: u8 = 1;
const REACH: f64 = 5.0;
const ARROW: i16 = 262;
const BONE_MEAL: i16 = 15;
const RECORD_AUX: i32 = 1005;

fn beside(x: i32, y: i32, z: i32, side: u8) -> (i32, i32, i32) {
    match side {
        0 => (x, y - 1, z),
        1 => (x, y + 1, z),
        2 => (x, y, z - 1),
        3 => (x, y, z + 1),
        4 => (x - 1, y, z),
        _ => (x + 1, y, z),
    }
}

/// Step along the ground for a quarter turn: 0 south, 1 west, 2 north, 3 east.
fn ahead(quarter: i32) -> (i32, i32) { [(0, 1), (-1, 0), (0, -1), (1, 0)][quarter as usize] }

fn floor(v: f64) -> i32 { v.floor() as i32 }

/// Use the item in hand on a block. True means the click is used up.
/// The caller tries the block's own activation first.
pub fn use_on_block(w: &mut dyn ItemWorld, user: &ItemUser, stack: &mut ItemStack, x: i32, y: i32, z: i32, side: u8) -> bool {
    let id = stack.id;
    let done = apply_to_block(w, user, stack, (x, y, z), side);
    if done { if let Some(stat) = stats::used(id) { w.add_stat(stat, 1); } }
    done
}

fn apply_to_block(w: &mut dyn ItemWorld, user: &ItemUser, stack: &mut ItemStack, at: (i32, i32, i32), side: u8) -> bool {
    let Some(item) = def(stack.id) else { return false };
    let (x, y, z) = at;
    let clicked = w.block(x, y, z);
    match item.kind {
        ItemKind::Block => place_block(w, stack, item.id as u8, at, side, true),
        ItemKind::PlaceBlock { block } => place_block(w, stack, block, at, side, false),
        ItemKind::Redstone => {
            let (x, y, z) = if clicked == SNOW_LAYER { at } else {
                let next = beside(x, y, z, side);
                if w.block(next.0, next.1, next.2) != 0 { return false; }
                next
            };
            if w.can_place_at(REDSTONE_WIRE, x, y, z) {
                stack.use_one();
                w.set_block_id(x, y, z, REDSTONE_WIRE);
            }
            true
        }
        ItemKind::Seeds { crop } => {
            if side != TOP || clicked != FARMLAND || w.block(x, y + 1, z) != 0 { return false; }
            w.set_block_id(x, y + 1, z, crop);
            stack.use_one();
            true
        }
        ItemKind::Hoe(_) => {
            let bare_grass = clicked == GRASS && side != 0 && w.block(x, y + 1, z) == 0;
            if !bare_grass && clicked != DIRT { return false; }
            block_sound(w, x, y, z, FARMLAND);
            if w.remote() { return true; }
            w.set_block_id(x, y, z, FARMLAND);
            wear_in(w, stack, 1);
            true
        }
        ItemKind::FlintAndSteel => {
            let (x, y, z) = beside(x, y, z, side);
            if w.block(x, y, z) == 0 {
                let pitch = w.item_rand().next_f32() * 0.4 + 0.8;
                w.sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "fire.ignite", 1.0, pitch);
                w.set_block_id(x, y, z, FIRE);
            }
            wear_in(w, stack, 1);
            true
        }
        ItemKind::Sign => {
            if side == 0 || !w.solid_material(clicked) { return false; }
            let (x, y, z) = beside(x, y, z, side);
            if !w.can_place_at(SIGN_POST, x, y, z) { return false; }
            if side == TOP {
                let turn = floor(((user.yaw + 180.0) * 16.0 / 360.0) as f64 + 0.5) & 15;
                w.set_block(x, y, z, SIGN_POST, turn as u8);
            } else {
                w.set_block(x, y, z, WALL_SIGN, side);
            }
            stack.use_one();
            w.edit_sign(x, y, z);
            true
        }
        ItemKind::Door { block } => side == TOP && place_door(w, user, stack, block, (x, y + 1, z)),
        ItemKind::Bed => side == TOP && place_bed(w, user, stack, (x, y + 1, z)),
        ItemKind::Painting => {
            let direction = match side { 2 => 0, 3 => 2, 4 => 1, 5 => 3, _ => return false };
            if w.hang_painting(x, y, z, direction) { stack.use_one(); }
            true
        }
        ItemKind::Minecart { kind } => {
            if !RAILS.contains(&clicked) { return false; }
            if !w.remote() {
                let middle = |v: i32| (v as f32 + 0.5) as f64;
                w.spawn(ItemSpawn::Minecart { x: middle(x), y: middle(y), z: middle(z), kind });
            }
            stack.use_one();
            true
        }
        ItemKind::Record(_) => {
            if clicked != JUKEBOX || w.meta(x, y, z) != 0 { return false; }
            if w.remote() { return true; }
            w.insert_record(x, y, z, stack.id);
            w.aux(RECORD_AUX, x, y, z, stack.id as i32);
            stack.use_one();
            true
        }
        ItemKind::Dye if stack.damage == BONE_MEAL => {
            if !matches!(clicked, SAPLING | CROPS | GRASS) { return false; }
            if w.remote() { return true; }
            stack.use_one();
            match clicked {
                SAPLING => w.grow_sapling(x, y, z),
                CROPS => w.ripen_crops(x, y, z),
                _ => scatter_plants(w, x, y + 1, z),
            }
            true
        }
        _ => false,
    }
}

fn block_sound(w: &mut dyn ItemWorld, x: i32, y: i32, z: i32, id: u8) {
    let (name, volume, pitch) = w.block_sound(id);
    let middle = |v: i32| (v as f32 + 0.5) as f64;
    w.sound(middle(x), middle(y), middle(z), name, (volume + 1.0) / 2.0, pitch * 0.8);
}

/// Block items (`own_item`) report failure to the client; reeds, cake and repeaters always count as used.
fn place_block(w: &mut dyn ItemWorld, stack: &mut ItemStack, block: u8, at: (i32, i32, i32), side: u8, own_item: bool) -> bool {
    // A snow layer is replaced, not built on.
    let ((x, y, z), side) = if w.block(at.0, at.1, at.2) == SNOW_LAYER { (at, 0) } else { (beside(at.0, at.1, at.2, side), side) };
    if stack.count == 0 { return false; }
    if own_item && y == 127 && w.solid_material(block) { return false; }
    if !w.can_build(block, x, y, z, side) { return !own_item; }
    let set = if own_item { w.set_block(x, y, z, block, placed_meta(stack.id, stack.damage) as u8) } else { w.set_block_id(x, y, z, block) };
    if set {
        w.placed(x, y, z, block, side);
        block_sound(w, x, y, z, block);
        stack.use_one();
    }
    true
}

fn place_door(w: &mut dyn ItemWorld, user: &ItemUser, stack: &mut ItemStack, block: u8, (x, y, z): (i32, i32, i32)) -> bool {
    if !w.can_place_at(block, x, y, z) { return false; }
    let facing = floor(((user.yaw + 180.0) * 4.0 / 360.0) as f64 - 0.5) & 3;
    let (dx, dz) = ahead(facing);
    let solids = |w: &dyn ItemWorld, s: i32| (0..2).filter(|h| w.normal_cube(x + dx * s, y + h, z + dz * s)).count();
    let door = |w: &dyn ItemWorld, s: i32| (0..2).any(|h| w.block(x + dx * s, y + h, z + dz * s) == block);
    // The hinge goes to the side with more wall, or away from a neighbouring door to form a pair.
    let mirrored = (door(w, -1) && !door(w, 1)) || solids(w, 1) > solids(w, -1);
    let meta = if mirrored { ((facing - 1) & 3) + 4 } else { facing } as u8;
    w.pause_updates(true);
    w.set_block(x, y, z, block, meta);
    w.set_block(x, y + 1, z, block, meta + 8);
    w.pause_updates(false);
    w.notify_neighbors(x, y, z, block);
    w.notify_neighbors(x, y + 1, z, block);
    stack.use_one();
    true
}

fn place_bed(w: &mut dyn ItemWorld, user: &ItemUser, stack: &mut ItemStack, (x, y, z): (i32, i32, i32)) -> bool {
    let facing = floor((user.yaw * 4.0 / 360.0) as f64 + 0.5) & 3;
    let (dx, dz) = ahead(facing);
    let ends = [(x, z), (x + dx, z + dz)];
    if !ends.iter().all(|&(x, z)| w.block(x, y, z) == 0 && w.normal_cube(x, y - 1, z)) { return false; }
    w.set_block(x, y, z, BED, facing as u8);
    w.set_block(x + dx, y, z + dz, BED, facing as u8 + 8);
    stack.use_one();
    true
}

/// Bone meal on grass: 128 short random walks, each leaving tall grass or a flower where it ends.
fn scatter_plants(w: &mut dyn ItemWorld, x: i32, y: i32, z: i32) {
    'walks: for walk in 0..128 {
        let (mut px, mut py, mut pz) = (x, y, z);
        for _ in 0..walk / 16 {
            let mut step = |sides| w.item_rand().next_i32_bound(sides);
            px += step(3) - 1;
            py += (step(3) - 1) * step(3) / 2;
            pz += step(3) - 1;
            if w.block(px, py - 1, pz) != GRASS || w.normal_cube(px, py, pz) { continue 'walks; }
        }
        if w.block(px, py, pz) != 0 { continue; }
        if w.item_rand().next_i32_bound(10) != 0 { w.set_block(px, py, pz, TALL_GRASS, 1); }
        else if w.item_rand().next_i32_bound(3) != 0 { w.set_block_id(px, py, pz, DANDELION); }
        else { w.set_block_id(px, py, pz, ROSE); }
    }
}

/// Wear a tool. `count` hears of it when the tool breaks; the caller clears a stack of count 0.
pub fn wear(count: &mut dyn FnMut(StatId), stack: &mut ItemStack, amount: i16) {
    if stack.wear(amount) { if let Some(stat) = stats::broken(stack.id) { count(stat); } }
}

fn wear_in(w: &mut dyn ItemWorld, stack: &mut ItemStack, amount: i16) { wear(&mut |stat| w.add_stat(stat, 1), stack, amount); }

/// Right-click without a block taking the click. Changes the selected slot and returns true when the item did
/// something visible, which makes the hand dip.
pub fn use_on_air(w: &mut dyn ItemWorld, user: &ItemUser, inv: &mut Inventory) -> bool {
    let Some(before) = inv.selected_stack() else { return false };
    let mut stack = before;
    // `replaced`: a different object came back, even if it looks the same.
    let replaced = apply_to_air(w, user, &mut stack, inv);
    // Shooting takes the arrow straight out of the inventory, so only write back a real change.
    if replaced || stack.count != before.count {
        inv.set_selected(Some(stack));
        return true;
    }
    if stack != before { inv.set_selected(Some(stack)); }
    false
}

fn apply_to_air(w: &mut dyn ItemWorld, user: &ItemUser, stack: &mut ItemStack, inv: &mut Inventory) -> bool {
    let Some(item) = def(stack.id) else { return false };
    match item.kind {
        ItemKind::Food { heal, .. } => {
            stack.use_one();
            w.heal(heal);
        }
        ItemKind::Soup(heal) => {
            w.heal(heal);
            *stack = ItemStack::one(281);
            return true;
        }
        ItemKind::Bow => if inv.consume(ARROW) {
            let pitch = 1.0 / (w.item_rand().next_f32() * 0.4 + 0.8);
            launch(w, user, 1.0, pitch, ItemSpawn::Arrow);
        },
        ItemKind::Snowball | ItemKind::Egg => {
            stack.use_one();
            throw(w, user, if item.kind == ItemKind::Egg { ItemSpawn::Egg } else { ItemSpawn::Snowball });
        }
        ItemKind::FishingRod => {
            match w.reel_in() {
                Some(amount) => wear_in(w, stack, amount),
                None => throw(w, user, ItemSpawn::FishHook),
            }
            w.swing();
        }
        ItemKind::Bucket { fluid } => if let Some(id) = use_bucket(w, user, fluid) {
            *stack = ItemStack::one(id);
            return true;
        },
        ItemKind::Boat => if let Some(hit) = look(w, user, true) {
            if !w.remote() {
                let y = if w.block(hit.x, hit.y, hit.z) == SNOW_LAYER { hit.y - 1 } else { hit.y };
                w.spawn(ItemSpawn::Boat { x: (hit.x as f32 + 0.5) as f64, y: (y as f32 + 1.0) as f64, z: (hit.z as f32 + 0.5) as f64 });
            }
            stack.use_one();
        },
        _ => {}
    }
    false
}

fn throw(w: &mut dyn ItemWorld, user: &ItemUser, what: ItemSpawn) {
    let pitch = 0.4 / (w.item_rand().next_f32() * 0.4 + 0.8);
    launch(w, user, 0.5, pitch, what);
}

fn launch(w: &mut dyn ItemWorld, user: &ItemUser, volume: f32, pitch: f32, what: ItemSpawn) {
    w.sound(user.x, user.y - user.y_offset as f64, user.z, "random.bow", volume, pitch);
    if !w.remote() { w.spawn(what); }
}

impl ItemUser {
    fn eye(&self) -> [f64; 3] {
        // Written as an interpolation at its end point, which rounds differently from the plain value.
        let y = self.prev_y + (self.y - self.prev_y) + 1.62 - self.y_offset as f64;
        [self.prev_x + (self.x - self.prev_x), y, self.prev_z + (self.z - self.prev_z)]
    }

    fn look_vector(&self) -> [f32; 3] {
        let to_radians = PI / 180.0;
        let pitch = self.prev_pitch + (self.pitch - self.prev_pitch);
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw);
        let (turn, level) = (-yaw * to_radians - PI, -cos(-pitch * to_radians));
        [sin(turn) * level, sin(-pitch * to_radians), cos(turn) * level]
    }
}

fn look(w: &dyn ItemWorld, user: &ItemUser, liquids: bool) -> Option<RayTarget> {
    let from = user.eye();
    let direction = user.look_vector();
    w.ray(from, std::array::from_fn(|i| from[i] + direction[i] as f64 * REACH), liquids)
}

/// Returns the item the bucket turns into. Milking happens through the cow, not here.
fn use_bucket(w: &mut dyn ItemWorld, user: &ItemUser, fluid: i16) -> Option<i16> {
    const EMPTY: i16 = 325;
    let hit = look(w, user, fluid == 0)?;
    if fluid == 0 {
        let id = w.block(hit.x, hit.y, hit.z);
        let filled = if WATER.contains(&id) { 326 } else if LAVA.contains(&id) { 327 } else { return None };
        if w.meta(hit.x, hit.y, hit.z) != 0 { return None; }
        w.set_block_id(hit.x, hit.y, hit.z, 0);
        return Some(filled);
    }
    if fluid < 0 { return Some(EMPTY); }
    let (x, y, z) = beside(hit.x, hit.y, hit.z, hit.side);
    if w.solid_material(w.block(x, y, z)) { return None; }
    if w.water_boils() && fluid as u8 == WATER[0] {
        let [ex, ey, ez] = user.eye();
        let pitch = evaporate_pitch(w.world_rand());
        w.sound(ex + 0.5, ey + 0.5, ez + 0.5, "random.fizz", EVAPORATE_VOLUME, pitch);
        for _ in 0..8 {
            let at = [x, y, z].map(|v| v as f64 + w.loose_random());
            w.particle("largesmoke", at[0], at[1], at[2]);
        }
    } else {
        w.set_block(x, y, z, fluid as u8, 0);
    }
    Some(EMPTY)
}

/// The entity rules a held item can change by right-click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseTarget {
    Pig { saddled: bool },
    /// `color` is wool damage (0 white).
    Sheep { sheared: bool, color: u8 },
    Other,
}

/// Right-click on a living entity that did not take the click itself. Returns the entity's new state.
pub fn use_on_entity(stack: &mut ItemStack, target: UseTarget) -> Option<UseTarget> {
    let new = match (def(stack.id)?.kind, target) {
        (ItemKind::Saddle, UseTarget::Pig { saddled: false }) => UseTarget::Pig { saddled: true },
        (ItemKind::Dye, UseTarget::Sheep { sheared: false, color }) => {
            let dyed = 15 - (stack.damage & 15) as u8;
            if dyed == color { return None; }
            UseTarget::Sheep { sheared: false, color: dyed }
        }
        _ => return None,
    };
    stack.use_one();
    Some(new)
}

/// Hit a living entity with the item in hand: wear and statistics. A saddle also saddles a pig that is hit.
pub fn hit_entity(count: &mut dyn FnMut(StatId), stack: &mut ItemStack, target: UseTarget) -> Option<UseTarget> {
    let id = stack.id;
    let amount = match def(id)?.kind {
        ItemKind::Sword(_) => 1,
        ItemKind::Tool(..) => 2,
        ItemKind::Saddle => 0,
        _ => return None,
    };
    let new = if amount == 0 { use_on_entity(stack, target) } else { None };
    wear(count, stack, amount);
    if let Some(stat) = stats::used(id) { count(stat); }
    new
}

/// The item in hand finished digging `block`.
pub fn hit_block(count: &mut dyn FnMut(StatId), stack: &mut ItemStack, block: u8) {
    let id = stack.id;
    let amount = match def(id).map(|d| d.kind) {
        Some(ItemKind::Sword(_)) => 2,
        Some(ItemKind::Tool(..)) => 1,
        // Shears wear on leaves and webs, but the game does not count that as a use.
        Some(ItemKind::Shears) if matches!(block, 18 | 30) => return wear(count, stack, 1),
        _ => return,
    };
    wear(count, stack, amount);
    if let Some(stat) = stats::used(id) { count(stat); }
}
