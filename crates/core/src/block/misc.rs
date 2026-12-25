//! Bed, cake, web, fence, slabs, stairs, pumpkins and the April Fools locked chest.
use super::containers::yaw_quarter;
use super::glue;
use super::ids::*;
use super::plants::uproot;
use super::{drop_items, is_replaceable, Behavior};
use crate::entity::Entity;
use crate::world::World;
use crate::BlockPos;

pub struct Bed;
/// Bed metadata: 0..=3 direction, bit 4 occupied, bit 8 head half.
pub const BED_HEAD: u8 = 8;
/// From foot to head, by direction.
pub const BED_DIRECTIONS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// The other half of the bed at `p`, given its metadata.
fn bed_partner(p: BlockPos, meta: u8) -> BlockPos {
    let (dx, dz) = BED_DIRECTIONS[(meta & 3) as usize];
    if meta & BED_HEAD != 0 { p.offset(-dx, 0, -dz) } else { p.offset(dx, 0, dz) }
}

impl Behavior for Bed {
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        glue::use_bed(w, player, p);
        true
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        let meta = w.meta_at(p);
        if w.look(|w| w.id_at(bed_partner(p, meta))) == id { return; }
        w.clear(p);
        if meta & BED_HEAD == 0 && !w.remote { drop_items(w, p.x, p.y, p.z, id, meta, 1.0); }
    }
}

pub struct Cake;

fn eat(w: &mut World, p: BlockPos, player: &mut Entity) {
    if glue::health(player) >= 20 { return; }
    glue::heal(player, 3);
    let eaten = w.meta_at(p) + 1;
    if eaten >= 6 { w.clear(p); } else { w.put_meta(p, eaten); }
}

impl Behavior for Cake {
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool { is_replaceable(w, p) && self.can_stay(w, p, id) }
    fn can_stay(&self, w: &World, p: BlockPos, _: u8) -> bool { w.material_at(p.down()).is_solid() }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !self.can_stay(w, p, id) { uproot(w, p, id); }
    }
    fn on_activated(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) -> bool {
        eat(w, p, player);
        true
    }
    fn on_clicked(&self, w: &mut World, p: BlockPos, _: u8, player: &mut Entity) { eat(w, p, player) }
}

pub struct Web;
impl Behavior for Web {
    fn on_entity_collide(&self, _: &mut World, _: BlockPos, _: u8, e: &mut Entity) { glue::catch_in_web(e) }
}

pub struct Fence;
impl Behavior for Fence {
    /// Stacks on fences anywhere, and otherwise needs solid ground.
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool {
        w.id_at(p.down()) == id || (w.material_at(p.down()).is_solid() && is_replaceable(w, p))
    }
}

pub struct Slab;
impl Behavior for Slab {
    /// A slab put on a single slab of the same kind joins it into a double slab.
    fn on_placed(&self, w: &mut World, p: BlockPos, _: u8) {
        let kind = w.meta_at(p);
        if w.id_at(p.down()) == SLAB && w.meta_at(p.down()) == kind {
            w.clear(p);
            w.put(p.down(), DOUBLE_SLAB, kind);
        }
    }
}

pub struct Stairs;
impl Behavior for Stairs {
    fn on_placed_by(&self, w: &mut World, p: BlockPos, _: u8, placer: &Entity) {
        w.put_meta(p, [2, 1, 3, 0][yaw_quarter(placer.yaw, 0.5)]);
    }
}

pub struct Pumpkin;
impl Behavior for Pumpkin {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { is_replaceable(w, p) && w.solid_cube_at(p.down()) }
    fn on_placed_by(&self, w: &mut World, p: BlockPos, _: u8, placer: &Entity) {
        w.put_meta(p, yaw_quarter(placer.yaw, 2.5) as u8);
    }
}

/// Vanishes at its first random tick.
pub struct LockedChest;
impl Behavior for LockedChest {
    fn can_place_at(&self, _: &World, _: BlockPos, _: u8) -> bool { true }
    fn update_tick(&self, w: &mut World, p: BlockPos, _: u8) { w.clear(p); }
}
