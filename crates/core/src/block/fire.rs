//! Fire, the Nether portal it lights, and TNT.
use super::glue::{self, ItemDrop, Spawn};
use super::ids::*;
use super::pos::{DOWN, EAST, NORTH, SIDES, SOUTH, UP, WEST};
use super::{info, is_powered, Behavior};
use crate::entity::Entity;
use crate::world::World;
use crate::BlockPos;

pub struct Fire;

/// Can a flame live next to this block?
pub fn catches_fire(id: u8) -> bool { info(id).catches_fire > 0 }

/// The order in which a flame looks around, which is the order missing chunks are made in.
const AROUND: [u8; 6] = [EAST, WEST, DOWN, UP, NORTH, SOUTH];

fn fuel_beside(w: &World, p: BlockPos) -> bool { AROUND.iter().any(|&f| catches_fire(w.id_at(p.side(f)))) }

/// Fire can burn here: on a solid floor or against something that burns.
fn fire_fits(w: &World, p: BlockPos) -> bool { w.solid_cube_at(p.down()) || fuel_beside(w, p) }

/// Age of a flame that jumped from one of age `age`.
fn spread_age(w: &mut World, age: i32) -> u8 { (age + w.rand.next_i32_bound(5) / 4).min(15) as u8 }

/// The flame at age `age` tries to burn away the block at `p`; it succeeds more often for small `odds`.
fn burn(w: &mut World, p: BlockPos, odds: i32, age: i32) {
    let id = w.look(|w| w.id_at(p));
    if w.rand.next_i32_bound(odds) >= info(id).burns_away as i32 { return; }
    if w.rand.next_i32_bound(age + 10) < 5 && !glue::rains_at(w, p) {
        let age = spread_age(w, age);
        w.put(p, FIRE, age);
    } else {
        w.clear(p);
    }
    if id == TNT { Tnt.on_broken(w, p, TNT, 1); }
}

impl Behavior for Fire {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { fire_fits(w, p) }
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.id_at(p.down()) == OBSIDIAN && light_portal(w, p) { return; }
        if w.look(|w| fire_fits(w, p)) { w.tick_later(p, id, info(id).tick_rate as i32); } else { w.clear(p); }
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, _: u8, _: u8) {
        if !w.look(|w| fire_fits(w, p)) { w.clear(p); }
    }

    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        let eternal = w.id_at(p.down()) == NETHERRACK;
        if !w.look(|w| fire_fits(w, p)) { w.clear(p); }
        if !eternal && glue::is_raining(w)
            && w.look(|w| glue::rains_at(w, p) || SIDES.iter().any(|&s| glue::rains_at(w, p.side(s))))
        {
            w.clear(p);
            return;
        }
        let age = w.meta_at(p) as i32;
        if age < 15 {
            let older = age + w.rand.next_i32_bound(3) / 2;
            w.set_meta_raw(p.x, p.y, p.z, older as u8);
        }
        w.tick_later(p, id, info(id).tick_rate as i32);
        if !eternal {
            if !w.look(|w| fuel_beside(w, p)) {
                if !w.solid_cube_at(p.down()) || age > 3 { w.clear(p); }
                return;
            }
            if !catches_fire(w.id_at(p.down())) && age == 15 && w.rand.next_i32_bound(4) == 0 {
                w.clear(p);
                return;
            }
        }
        for (face, odds) in [(EAST, 300), (WEST, 300), (DOWN, 250), (UP, 250), (NORTH, 300), (SOUTH, 300)] {
            burn(w, p.side(face), odds, age);
        }
        for dx in -1..=1 { for dz in -1..=1 { for dy in -1..=4 {
            if (dx, dy, dz) == (0, 0, 0) { continue; }
            let q = p.offset(dx, dy, dz);
            let fuel = w.look(|w| {
                if w.id_at(q) != AIR { return 0; }
                AROUND.iter().map(|&f| info(w.id_at(q.side(f))).catches_fire as i32).max().unwrap_or(0)
            });
            if fuel == 0 { continue; }
            // Flames climb easily for one block, then ever less.
            let odds = if dy > 1 { 100 * dy } else { 100 };
            let chance = (fuel + 40) / (age + 30);
            if chance <= 0 || w.rand.next_i32_bound(odds) > chance { continue; }
            // Beta mixes up two coordinates in the western rain check, so it looks beside the original flame.
            let wet = w.look(|w| glue::rains_at(w, q) || glue::rains_at(w, BlockPos::new(q.x - 1, q.y, p.z))
                || glue::rains_at(w, q.side(EAST)) || glue::rains_at(w, q.side(NORTH)) || glue::rains_at(w, q.side(SOUTH)));
            if wet { continue; }
            let age = spread_age(w, age);
            w.put(q, id, age);
        } } }
    }

    fn random_display_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        if w.rand.next_i32_bound(24) == 0 {
            let mid = |v: i32| (v as f32 + 0.5f32) as f64;
            let volume = 1.0 + w.rand.next_f32();
            let pitch = w.rand.next_f32() * 0.7 + 0.3;
            w.play_sound(mid(p.x), mid(p.y), mid(p.z), "fire.fire", volume, pitch);
        }
        // Smoke rises from the middle of a flame on a floor, and hugs each burning side otherwise.
        let smoke = |w: &mut World, count: i32, at: fn([f32; 3]) -> [f32; 3], corner: BlockPos, minus: [bool; 3]| {
            for _ in 0..count {
                let r = at([w.rand.next_f32(), w.rand.next_f32(), w.rand.next_f32()]);
                let c = [corner.x as f32, corner.y as f32, corner.z as f32];
                let v = |i: usize| (if minus[i] { c[i] - r[i] } else { c[i] + r[i] }) as f64;
                w.spawn_particle("largesmoke", v(0), v(1), v(2), 0.0, 0.0, 0.0);
            }
        };
        if w.solid_cube_at(p.down()) || catches_fire(w.id_at(p.down())) {
            for _ in 0..3 {
                let x = p.x as f32 + w.rand.next_f32();
                let y = p.y as f32 + w.rand.next_f32() * 0.5 + 0.5;
                let z = p.z as f32 + w.rand.next_f32();
                w.spawn_particle("largesmoke", x as f64, y as f64, z as f64, 0.0, 0.0, 0.0);
            }
            return;
        }
        let no = [false; 3];
        let burning = |w: &mut World, face| w.look(|w| catches_fire(w.id_at(p.side(face))));
        if burning(w, WEST) { smoke(w, 2, |r| [r[0] * 0.1, r[1], r[2]], p, no); }
        if burning(w, EAST) { smoke(w, 2, |r| [r[0] * 0.1, r[1], r[2]], p.side(EAST), [true, false, false]); }
        if burning(w, NORTH) { smoke(w, 2, |r| [r[0], r[1], r[2] * 0.1], p, no); }
        if burning(w, SOUTH) { smoke(w, 2, |r| [r[0], r[1], r[2] * 0.1], p.side(SOUTH), [false, false, true]); }
        if burning(w, UP) { smoke(w, 2, |r| [r[0], r[1] * 0.1, r[2]], p.up(), [false, true, false]); }
    }
}

// --- portal ---

/// Inside of a portal frame, and what surrounds it: columns -1..=2 along the frame, rows -1..=3.
fn frame_cells() -> impl Iterator<Item = (i32, i32, bool)> {
    (-1..=2).flat_map(|along| (-1..=3).map(move |up| (along, up)))
        .filter(|&(along, up)| !((along == -1 || along == 2) && (up == -1 || up == 3)))
        .map(|(along, up)| (along, up, along == -1 || along == 2 || up == -1 || up == 3))
}

/// Fill an obsidian frame with portal blocks. `p` is the cell just above the bottom of the frame.
pub fn light_portal(w: &mut World, p: BlockPos) -> bool {
    let obsidian = |w: &World, f| w.id_at(p.side(f)) == OBSIDIAN;
    let along_x = obsidian(w, WEST) || obsidian(w, EAST);
    let along_z = obsidian(w, NORTH) || obsidian(w, SOUTH);
    if along_x == along_z { return false; }
    let (dx, dz) = (along_x as i32, along_z as i32);
    let origin = if w.id_at(p.offset(-dx, 0, -dz)) == AIR { p.offset(-dx, 0, -dz) } else { p };
    for (along, up, frame) in frame_cells() {
        let id = w.id_at(origin.offset(dx * along, up, dz * along));
        if if frame { id != OBSIDIAN } else { id != AIR && id != FIRE } { return false; }
    }
    w.editing_blocks = true;
    for along in 0..2 { for up in 0..3 { w.put_id(origin.offset(dx * along, up, dz * along), PORTAL); } }
    w.editing_blocks = false;
    true
}

pub struct Portal;

fn portal_beside(w: &World, p: BlockPos, faces: [u8; 2]) -> bool { faces.iter().any(|&f| w.id_at(p.side(f)) == PORTAL) }
/// Does the portal sheet run along the x axis?
pub fn portal_along_x(w: &World, p: BlockPos) -> bool { portal_beside(w, p, [WEST, EAST]) }

/// Are the frame and the sheet around this portal block whole?
fn portal_is_whole(w: &World, p: BlockPos) -> bool {
    let along_x = portal_along_x(w, p);
    let (a, b) = if along_x { (WEST, EAST) } else { (NORTH, SOUTH) };
    let mut bottom = p;
    while w.id_at(bottom.down()) == PORTAL { bottom = bottom.down(); }
    let height = 1 + (1..4).take_while(|&up| w.id_at(bottom.offset(0, up, 0)) == PORTAL).count() as i32;
    let is = |w: &World, f, id| w.id_at(p.side(f)) == id;
    w.id_at(bottom.down()) == OBSIDIAN
        && height == 3
        && w.id_at(bottom.offset(0, height, 0)) == OBSIDIAN
        // Looked at in any case, because looking makes missing chunks.
        && !(portal_beside(w, p, [NORTH, SOUTH]) && along_x)
        && ((is(w, a, OBSIDIAN) && is(w, b, PORTAL)) || (is(w, b, OBSIDIAN) && is(w, a, PORTAL)))
}

impl Behavior for Portal {
    /// Vanish when the frame or the sheet around this block is no longer whole.
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, _: u8, _: u8) {
        let whole = w.look(|w| portal_is_whole(w, p));
        if !whole { w.clear(p); }
    }
    fn on_entity_collide(&self, _: &mut World, _: BlockPos, _: u8, e: &mut Entity) {
        if e.vehicle.is_none() && e.rider.is_none() { glue::enter_portal(e); }
    }
    fn random_display_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        if w.rand.next_i32_bound(100) == 0 {
            let pitch = w.rand.next_f32() * 0.4 + 0.8;
            w.play_sound(p.x as f64 + 0.5, p.y as f64 + 0.5, p.z as f64 + 0.5, "portal.portal", 1.0, pitch);
        }
        for _ in 0..4 {
            let mut at = [p.x, p.y, p.z].map(|v| (v as f32 + w.rand.next_f32()) as f64);
            let side = w.rand.next_i32_bound(2) * 2 - 1;
            let mut speed = [0; 3].map(|_| (w.rand.next_f32() as f64 - 0.5) * 0.5);
            // Particles start on one face of the sheet and fly away from it.
            let (axis, middle) = if w.look(|w| portal_along_x(w, p)) { (2, p.z) } else { (0, p.x) };
            at[axis] = middle as f64 + 0.5 + 0.25 * side as f64;
            speed[axis] = (w.rand.next_f32() * 2.0 * side as f32) as f64;
            w.spawn_particle("portal", at[0], at[1], at[2], speed[0], speed[1], speed[2]);
        }
    }
}

// --- TNT ---

pub struct Tnt;
/// Metadata bit that makes a broken TNT block go off instead of dropping.
const LIT: u8 = 1;
/// Ticks until lit TNT explodes.
const FUSE: i32 = 80;

fn prime(w: &mut World, p: BlockPos, fuse: i32) -> (f64, f64, f64) {
    let mid = |v: i32| (v as f32 + 0.5f32) as f64;
    let (x, y, z) = (mid(p.x), mid(p.y), mid(p.z));
    glue::spawn(w, Spawn::Tnt { x, y, z, fuse });
    (x, y, z)
}

fn ignite_if_powered(w: &mut World, p: BlockPos) {
    if w.look(|w| is_powered(w, p)) {
        Tnt.on_broken(w, p, TNT, LIT);
        w.clear(p);
    }
}

/// Turn TNT into its burning entity, with the hiss. The caller removes the block.
pub fn prime_tnt(w: &mut World, x: i32, y: i32, z: i32) { Tnt.on_broken(w, BlockPos::new(x, y, z), TNT, LIT) }

impl Behavior for Tnt {
    fn on_placed(&self, w: &mut World, p: BlockPos, _: u8) { ignite_if_powered(w, p) }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, _: u8, from: u8) {
        if info(from).provides_power { ignite_if_powered(w, p); }
    }
    fn on_exploded(&self, w: &mut World, p: BlockPos, _: u8) {
        let fuse = w.rand.next_i32_bound(FUSE / 4) + FUSE / 8;
        prime(w, p, fuse);
    }
    fn on_broken(&self, w: &mut World, p: BlockPos, _: u8, meta: u8) {
        if w.remote { return; }
        if meta & LIT == 0 {
            super::spawn_drop(w, p, ItemDrop { id: TNT as i16, count: 1, damage: 0 });
        } else {
            let (x, y, z) = prime(w, p, FUSE);
            // Heard from the feet of the burning block, half its height down.
            w.play_sound(x, y - 0.49f32 as f64, z, "random.fuse", 1.0, 1.0);
        }
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) {
        if glue::held_item(player) == glue::items::FLINT_AND_STEEL { w.set_meta_raw(p.x, p.y, p.z, LIT); }
    }
}

