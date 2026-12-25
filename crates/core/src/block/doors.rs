//! Doors and the trapdoor.
use super::ids::*;
use super::pos::{opposite, EAST, NORTH};
use super::{drop_items, info, is_powered, is_replaceable, Behavior};
use crate::entity::Entity;
use crate::events::Event;
use crate::world::effects::DOOR;
use crate::world::World;
use crate::BlockPos;

/// Metadata bit for open, on doors and trapdoors.
pub const OPEN: u8 = 4;
/// Metadata bit for the upper half of a door.
pub const UPPER: u8 = 8;

/// Which edge of the block the closed or open door stands on: 0 north, 1 east, 2 south, 3 west.
pub fn door_edge(meta: u8) -> u8 { if meta & OPEN == 0 { meta.wrapping_sub(1) & 3 } else { meta & 3 } }

fn click_sound(w: &mut World, p: BlockPos, who: Option<i32>) {
    match who {
        Some(who) => w.play_aux_except(who, DOOR, p.x, p.y, p.z, 0),
        None => w.play_aux(DOOR, p.x, p.y, p.z, 0),
    }
}

pub struct Door;

/// Flip a door, given its lower half.
fn toggle(w: &mut World, p: BlockPos, id: u8, who: Option<i32>) {
    let meta = w.meta_at(p);
    if w.id_at(p.up()) == id { w.put_meta(p.up(), (meta ^ OPEN) + UPPER); }
    w.put_meta(p, meta ^ OPEN);
    w.events.push(Event::AreaDirty { x0: p.x, y0: p.y - 1, z0: p.z, x1: p.x, y1: p.y, z1: p.z });
    click_sound(w, p, who);
}

/// The lower half of the door at `p`, if it is there.
fn lower_half(w: &World, p: BlockPos, id: u8) -> Option<BlockPos> {
    if w.meta_at(p) & UPPER == 0 { return Some(p); }
    (w.id_at(p.down()) == id).then(|| p.down())
}

/// Open or close a door by redstone. Either half may be given.
pub fn set_door_open(w: &mut World, p: BlockPos, id: u8, open: bool) {
    let Some(p) = lower_half(w, p, id) else { return };
    if (w.meta_at(p) & OPEN != 0) != open { toggle(w, p, id, None); }
}

impl Behavior for Door {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool {
        p.y < 127 && w.solid_cube_at(p.down()) && is_replaceable(w, p) && is_replaceable(w, p.up())
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, id: u8, player: &mut Entity) -> bool {
        if id != IRON_DOOR {
            if let Some(p) = lower_half(w, p, id) { toggle(w, p, id, Some(player.id)); }
        }
        true
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, id: u8, player: &mut Entity) { self.on_activated(w, p, id, player); }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) {
        let meta = w.meta_at(p);
        if meta & UPPER != 0 {
            if w.id_at(p.down()) != id { w.clear(p); }
            if info(from).provides_power { self.on_neighbor_change(w, p.down(), id, from); }
            return;
        }
        let mut broken = false;
        if w.id_at(p.up()) != id {
            w.clear(p);
            broken = true;
        }
        if !w.solid_cube_at(p.down()) {
            w.clear(p);
            broken = true;
            if w.id_at(p.up()) == id { w.clear(p.up()); }
        }
        if broken {
            drop_items(w, p.x, p.y, p.z, id, meta, 1.0);
        } else if info(from).provides_power {
            let open = w.look(|w| is_powered(w, p) || is_powered(w, p.up()));
            set_door_open(w, p, id, open);
        }
    }
}

/// Trapdoor metadata 0..=3 is the wall it hangs on: south, north, east, west.
pub struct Trapdoor;

/// Face of the trapdoor that touches its wall.
fn hinge(meta: u8) -> u8 { opposite(NORTH + (meta & 3)) }

impl Behavior for Trapdoor {
    fn can_place_on_face(&self, w: &World, p: BlockPos, _: u8, face: u8) -> bool {
        (NORTH..=EAST).contains(&face) && w.solid_cube_at(p.side(opposite(face)))
    }
    fn on_placed_on_face(&self, w: &mut World, p: BlockPos, _: u8, face: u8) { w.put_meta(p, face.saturating_sub(NORTH)) }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        w.put_meta(p, w.meta_at(p) ^ OPEN);
        click_sound(w, p, Some(player.id));
        true
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, id: u8, player: &mut Entity) { self.on_activated(w, p, id, player); }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, from: u8) {
        if w.remote { return; }
        let meta = w.meta_at(p);
        if !w.look(|w| w.solid_cube_at(p.side(hinge(meta)))) {
            w.clear(p);
            drop_items(w, p.x, p.y, p.z, id, meta, 1.0);
        }
        if info(from).provides_power {
            let open = w.look(|w| is_powered(w, p));
            let meta = w.meta_at(p);
            if (meta & OPEN != 0) != open {
                w.put_meta(p, meta ^ OPEN);
                click_sound(w, p, None);
            }
        }
    }
}
