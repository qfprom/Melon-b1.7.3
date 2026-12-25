//! Blocks with something inside: chest, furnace, dispenser, jukebox, note block, workbench, spawner.
use super::glue::{self, items, ItemDrop, Screen, Spawn};
use super::ids::*;
use super::pos::{EAST, NORTH, SIDES, SOUTH, WEST};
use super::{info, is_powered, Behavior, Material};
use crate::entity::Entity;
use crate::events::Event;
use crate::world::World;
use crate::BlockPos;

macro_rules! holds_tile_entity {
    () => {
        fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { glue::add_tile_entity(w, p, id) }
        fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) { glue::remove_tile_entity(w, p) }
    };
}

/// Direction the front of a block faces when placed by someone looking along `yaw`.
pub(super) fn facing_player(yaw: f32) -> u8 { [NORTH, EAST, SOUTH, WEST][yaw_quarter(yaw, 0.5)] }

/// Yaw in quarter turns, rounded with the given offset.
pub(super) fn yaw_quarter(yaw: f32, offset: f64) -> usize {
    (((yaw * 4.0 / 360.0) as f64 + offset).floor() as i32 & 3) as usize
}

/// Front of a machine nobody placed by hand: away from a wall behind it, else south.
pub(super) fn facing_away_from_walls(w: &World, p: BlockPos) -> u8 {
    let wall = |f| info(w.id_at(p.side(f))).opaque;
    let (north, south, west, east) = (wall(NORTH), wall(SOUTH), wall(WEST), wall(EAST));
    let mut front = SOUTH;
    if south && !north { front = NORTH; }
    if west && !east { front = EAST; }
    if east && !west { front = WEST; }
    front
}

/// Throw everything inside the container onto the ground in small stacks.
fn spill(w: &mut World, p: BlockPos) {
    for mut stack in glue::take_contents(w, p) {
        glue::with_block_rand(|rand| {
            let at = [0; 3].map(|_| rand.next_f32() * 0.8 + 0.1);
            while stack.count > 0 {
                let count = (rand.next_i32_bound(21) + 10).min(stack.count as i32) as i8;
                stack.count -= count;
                let mut push = |lift: f32| (rand.next_gaussian() as f32 * 0.05 + lift) as f64;
                let motion = (push(0.0), push(0.2), push(0.0));
                glue::spawn(w, Spawn::Item {
                    item: ItemDrop { count, ..stack },
                    x: (p.x as f32 + at[0]) as f64, y: (p.y as f32 + at[1]) as f64, z: (p.z as f32 + at[2]) as f64,
                    pickup_delay: 0, motion: Some(motion),
                });
            }
        });
    }
}

pub struct Chest;

/// The other half of a large chest.
fn partner(w: &World, p: BlockPos) -> Option<u8> { SIDES.into_iter().find(|&s| w.id_at(p.side(s)) == CHEST) }

impl Behavior for Chest {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { glue::add_tile_entity(w, p, id) }
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) {
        spill(w, p);
        glue::remove_tile_entity(w, p);
    }
    /// At most one chest beside it, and that one must still be single.
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool {
        let beside: Vec<u8> = SIDES.into_iter().filter(|&s| w.id_at(p.side(s)) == CHEST).collect();
        beside.len() <= 1 && beside.iter().all(|&s| partner(w, p.side(s)).is_none())
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        w.want_tile_entity(p.x, p.y, p.z);
        let (half, shut) = w.look(|w| {
            // Beta looks beside the chest only when nothing lies on it.
            if w.solid_cube_at(p.up()) { return (None, true); }
            let half = partner(w, p);
            (half, half.is_some_and(|s| w.solid_cube_at(p.side(s).up())))
        });
        if shut || w.remote { return true; }
        let screen = match half {
            None => Screen::Chest(p),
            Some(s @ (WEST | NORTH)) => Screen::LargeChest(p.side(s), p),
            Some(s) => Screen::LargeChest(p, p.side(s)),
        };
        if let Screen::LargeChest(a, b) = screen { for p in [a, b] { w.want_tile_entity(p.x, p.y, p.z); } }
        glue::open_screen(w, player, screen);
        true
    }
}

pub struct Furnace;

impl Behavior for Furnace {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) {
        glue::add_tile_entity(w, p, id);
        if !w.remote { let front = w.look(|w| facing_away_from_walls(w, p)); w.put_meta(p, front); }
    }
    fn on_placed_by(&self, w: &mut World, p: BlockPos, _: u8, placer: &Entity) { w.put_meta(p, facing_player(placer.yaw)) }
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) {
        spill(w, p);
        glue::remove_tile_entity(w, p);
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        if w.remote { return true; }
        w.want_tile_entity(p.x, p.y, p.z);
        glue::open_screen(w, player, Screen::Furnace(p));
        true
    }
    fn random_display_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if id != FURNACE_LIT { return; }
        let x = p.x as f32 + 0.5;
        let y = p.y as f32 + w.rand.next_f32() * 6.0 / 16.0;
        let z = p.z as f32 + 0.5;
        let along = w.rand.next_f32() * 0.6 - 0.3;
        let (x, z) = match w.meta_at(p) {
            WEST => (x - 0.52, z + along),
            EAST => (x + 0.52, z + along),
            NORTH => (x + along, z - 0.52),
            SOUTH => (x + along, z + 0.52),
            _ => return,
        };
        w.spawn_particle("smoke", x as f64, y as f64, z as f64, 0.0, 0.0, 0.0);
        w.spawn_particle("flame", x as f64, y as f64, z as f64, 0.0, 0.0, 0.0);
    }
}

pub struct Dispenser;

/// Fire the dispenser once; an empty one only clicks.
pub fn dispense(w: &mut World, x: i32, y: i32, z: i32) {
    let p = BlockPos::new(x, y, z);
    let (dx, dz) = match w.meta_at(p) { SOUTH => (0, 1), NORTH => (0, -1), EAST => (1, 0), _ => (-1, 0) };
    w.want_tile_entity(x, y, z);
    let Some(item) = glue::take_random_item(w, p) else {
        w.play_aux(1001, p.x, p.y, p.z, 0);
        return;
    };
    let x = p.x as f64 + dx as f64 * 0.6 + 0.5;
    let y = p.y as f64 + 0.5;
    let z = p.z as f64 + dz as f64 * 0.6 + 0.5;
    if matches!(item.id, items::ARROW | items::EGG | items::SNOWBALL) {
        glue::spawn(w, Spawn::Projectile { item: item.id, x, y, z, dx, dz });
        w.play_aux(1002, p.x, p.y, p.z, 0);
    } else {
        let speed = w.rand.next_f64() * 0.1 + 0.2;
        let mut wobble = || w.rand.next_gaussian() * 0.007499999832361937 * 6.0;
        let motion = (dx as f64 * speed + wobble(), 0.2f32 as f64 + wobble(), dz as f64 * speed + wobble());
        glue::spawn(w, Spawn::Item { item, x, y: y - 0.3, z, pickup_delay: 0, motion: Some(motion) });
        w.play_aux(1000, p.x, p.y, p.z, 0);
    }
    w.play_aux(crate::world::effects::SMOKE, p.x, p.y, p.z, dx + 1 + (dz + 1) * 3);
}

fn dispenser_powered(w: &World, p: BlockPos) -> bool { is_powered(w, p) || is_powered(w, p.up()) }

impl Behavior for Dispenser {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { Furnace.on_placed(w, p, id) }
    fn on_placed_by(&self, w: &mut World, p: BlockPos, id: u8, placer: &Entity) { Furnace.on_placed_by(w, p, id, placer) }
    fn on_removed(&self, w: &mut World, p: BlockPos, id: u8) { Furnace.on_removed(w, p, id) }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        if w.remote { return true; }
        w.want_tile_entity(p.x, p.y, p.z);
        glue::open_screen(w, player, Screen::Dispenser(p));
        true
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) {
        if info(from).provides_power && w.look(|w| dispenser_powered(w, p)) { w.tick_later(p, id, info(id).tick_rate as i32); }
    }
    fn update_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        if w.look(|w| dispenser_powered(w, p)) { dispense(w, p.x, p.y, p.z); }
    }
}

pub struct Spawner;
impl Behavior for Spawner { holds_tile_entity!(); }

pub struct Workbench;
impl Behavior for Workbench {
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        if !w.remote { glue::open_screen(w, player, Screen::Workbench(p)); }
        true
    }
}

pub struct Jukebox;

/// Put a record in. The caller plays it and takes the item away.
pub fn insert_record(w: &mut World, p: BlockPos, item: i32) {
    if w.remote { return; }
    w.want_tile_entity(p.x, p.y, p.z);
    glue::set_record(w, p, item);
    w.put_meta(p, 1);
}

fn eject_record(w: &mut World, p: BlockPos) {
    if w.remote { return; }
    w.want_tile_entity(p.x, p.y, p.z);
    let item = glue::record(w, p);
    if item == 0 { return; }
    w.play_aux(1005, p.x, p.y, p.z, 0);
    w.events.push(Event::Record { name: None, x: p.x, y: p.y, z: p.z });
    glue::set_record(w, p, 0);
    w.put_meta(p, 0);
    super::drops::spawn_scattered(w, p, ItemDrop { id: item as i16, count: 1, damage: 0 }, 0.6, 0.2);
}

impl Behavior for Jukebox {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { glue::add_tile_entity(w, p, id) }
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) {
        eject_record(w, p);
        glue::remove_tile_entity(w, p);
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, _: &mut Entity) -> bool {
        if w.meta_at(p) == 0 { return false; }
        eject_record(w, p);
        true
    }
}

pub struct NoteBlock;

/// Play the note if there is air above. The block below picks the instrument.
fn play_note(w: &mut World, p: BlockPos) {
    if w.material_at(p.up()) != Material::Air { return; }
    let instrument = match w.material_at(p.down()) {
        Material::Stone => 1,
        Material::Sand => 2,
        Material::Glass => 3,
        Material::Wood => 4,
        _ => 0,
    };
    let (pitch, _) = glue::note(w, p);
    w.events.push(Event::BlockAction { x: p.x, y: p.y, z: p.z, a: instrument, b: pitch as i32 });
    let id = w.id_at(p);
    super::on_block_action(w, p.x, p.y, p.z, id, instrument, pitch as i32);
}

impl Behavior for NoteBlock {
    holds_tile_entity!();
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, _: u8, from: u8) {
        if !info(from).provides_power { return; }
        let powered = w.look(|w| super::is_strongly_powered(w, p));
        w.want_tile_entity(p.x, p.y, p.z);
        let (pitch, was) = glue::note(w, p);
        if powered == was { return; }
        if powered { play_note(w, p); }
        glue::set_note(w, p, pitch, powered);
    }
    /// Right click tunes the note up by one and plays it.
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, _: &mut Entity) -> bool {
        if w.remote { return true; }
        w.want_tile_entity(p.x, p.y, p.z);
        let (pitch, powered) = glue::note(w, p);
        glue::set_note(w, p, (pitch + 1) % 25, powered);
        w.touch_tile_entity(p.x, p.y, p.z);
        play_note(w, p);
        true
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, _: u8, _: &mut Entity) {
        if w.remote { return; }
        w.want_tile_entity(p.x, p.y, p.z);
        play_note(w, p);
    }
    fn on_block_action(&self, w: &mut World, p: BlockPos, _: u8, instrument: i32, pitch: i32) {
        let name = match instrument { 1 => "note.bd", 2 => "note.snare", 3 => "note.hat", 4 => "note.bassattack", _ => "note.harp" };
        let speed = 2f64.powf((pitch - 12) as f64 / 12.0) as f32;
        let (x, z) = (p.x as f64 + 0.5, p.z as f64 + 0.5);
        w.play_sound(x, p.y as f64 + 0.5, z, name, 3.0, speed);
        w.spawn_particle("note", x, p.y as f64 + 1.2, z, pitch as f64 / 24.0, 0.0, 0.0);
    }
}

