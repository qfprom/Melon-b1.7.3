//! Everything that grows from the ground.
use super::glue;
use super::ids::*;
use super::pos::SIDES;
use super::{drop_items, info, is_replaceable, Behavior, Material};
use crate::entity::Entity;
use crate::world::World;
use crate::BlockPos;

/// Drop the block as an item and remove it.
pub(super) fn uproot(w: &mut World, p: BlockPos, id: u8) {
    let meta = w.meta_at(p);
    drop_items(w, p.x, p.y, p.z, id, meta, 1.0);
    w.clear(p);
}

/// Light a plant sees: not dimmed at night.
fn raw_light(w: &World, p: BlockPos) -> u8 {
    if p.y < 0 { return 0; }
    w.get_light(p.x, p.y.min(127), p.z)
}

/// A plant that needs enough light or open sky, on the right ground.
trait Rooted: Behavior {
    fn soil(&self, below: u8) -> bool { matches!(below, GRASS | DIRT | FARMLAND) }
    fn fits(&self, w: &World, p: BlockPos) -> bool { is_replaceable(w, p) && self.soil(w.id_at(p.down())) }
    fn thrives(&self, w: &World, p: BlockPos) -> bool {
        (raw_light(w, p) >= 8 || w.can_see_sky(p.x, p.y, p.z)) && self.soil(w.id_at(p.down()))
    }
    fn check(&self, w: &mut World, p: BlockPos, id: u8) {
        if !w.look(|w| self.thrives(w, p)) { uproot(w, p, id); }
    }
}

macro_rules! rooted {
    () => {
        fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { self.fits(w, p) }
        fn can_stay(&self, w: &World, p: BlockPos, _: u8) -> bool { self.thrives(w, p) }
        fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) { self.check(w, p, id) }
    };
}

/// Dandelion, rose and tall grass.
pub struct Flower;
impl Rooted for Flower {}
impl Behavior for Flower {
    rooted!();
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { self.check(w, p, id) }
}

pub struct DeadBush;
impl Rooted for DeadBush {
    fn soil(&self, below: u8) -> bool { below == SAND }
}
impl Behavior for DeadBush {
    rooted!();
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { self.check(w, p, id) }
}

pub struct Sapling;
impl Rooted for Sapling {}
impl Behavior for Sapling {
    rooted!();
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.remote { return; }
        self.check(w, p, id);
        let above = p.up();
        if w.look(|w| w.light_value(above.x, above.y, above.z)) >= 9 && w.rand.next_i32_bound(30) == 0 {
            let meta = w.meta_at(p);
            // The first success only marks the sapling as ready.
            if meta & 8 == 0 { w.put_meta(p, meta | 8) } else { grow_sapling(w, p) }
        }
    }
}

/// Turn the sapling into a tree, or put it back if there is no room. Also used by bone meal.
pub fn grow_sapling(w: &mut World, p: BlockPos) {
    let kind = w.meta_at(p) & 3;
    w.set_block_id(p.x, p.y, p.z, AIR);
    let big = !matches!(kind, 1 | 2) && w.rand.next_i32_bound(10) == 0;
    if !glue::grow_tree(w, p, kind, big) { w.set_block_raw(p.x, p.y, p.z, SAPLING, kind); }
}

pub struct Mushroom;
impl Behavior for Mushroom {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool { is_replaceable(w, p) && info(w.id_at(p.down())).opaque }
    fn can_stay(&self, w: &World, p: BlockPos, _: u8) -> bool {
        (0..128).contains(&p.y) && raw_light(w, p) < 13 && info(w.id_at(p.down())).opaque
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !w.look(|w| self.can_stay(w, p, id)) { uproot(w, p, id); }
    }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.rand.next_i32_bound(100) != 0 { return; }
        let dx = w.rand.next_i32_bound(3) - 1;
        let dy = w.rand.next_i32_bound(2) - w.rand.next_i32_bound(2);
        let dz = w.rand.next_i32_bound(3) - 1;
        let to = p.offset(dx, dy, dz);
        if w.look(|w| w.id_at(to) == AIR && self.can_stay(w, to, id)) {
            // Two more draws whose result Beta never uses.
            w.rand.next_i32_bound(3);
            w.rand.next_i32_bound(3);
            w.put_id(to, id);
        }
    }
}

pub struct Wheat;
impl Rooted for Wheat {
    fn soil(&self, below: u8) -> bool { below == FARMLAND }
}

/// Growth speed from the farmland around the plant, halved when rows are planted side by side.
fn wheat_growth(w: &World, p: BlockPos) -> f32 {
    // All eight are looked at, in this order, because looking makes missing chunks.
    let [north, south, west, east, corners @ ..] =
        [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(dx, dz)| w.id_at(p.offset(dx, 0, dz)) == WHEAT);
    let (along_x, along_z, diagonal) = (west || east, north || south, corners.contains(&true));
    let mut speed = 1.0f32;
    for dx in -1..=1 { for dz in -1..=1 {
        let ground = p.offset(dx, -1, dz);
        let mut share = 0.0f32;
        if w.id_at(ground) == FARMLAND { share = if w.meta_at(ground) > 0 { 3.0 } else { 1.0 }; }
        if dx != 0 || dz != 0 { share /= 4.0; }
        speed += share;
    } }
    if diagonal || (along_x && along_z) { speed / 2.0 } else { speed }
}

impl Behavior for Wheat {
    rooted!();
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        self.check(w, p, id);
        let above = p.up();
        if w.look(|w| w.light_value(above.x, above.y, above.z)) < 9 { return; }
        let stage = w.meta_at(p);
        if stage < 7 {
            let odds = (100.0f32 / w.look(|w| wheat_growth(w, p))) as i32;
            if w.rand.next_i32_bound(odds) == 0 { w.put_meta(p, stage + 1); }
        }
    }
}

/// Bone meal on wheat.
pub fn ripen_wheat(w: &mut World, p: BlockPos) { w.put_meta(p, 7) }

/// Cactus and reeds: one block taller every sixteenth tick, up to three high.
fn grow_column(w: &mut World, p: BlockPos, id: u8) {
    if w.id_at(p.up()) != AIR { return; }
    let height = 1 + (1..).take_while(|&d| w.id_at(p.offset(0, -d, 0)) == id).count();
    if height >= 3 { return; }
    let age = w.meta_at(p);
    if age == 15 {
        w.put_id(p.up(), id);
        w.put_meta(p, 0);
    } else {
        w.put_meta(p, age + 1);
    }
}

pub struct Cactus;
impl Behavior for Cactus {
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { grow_column(w, p, id) }
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool { is_replaceable(w, p) && self.can_stay(w, p, id) }
    fn can_stay(&self, w: &World, p: BlockPos, _: u8) -> bool {
        SIDES.iter().all(|&s| !w.material_at(p.side(s)).is_solid()) && matches!(w.id_at(p.down()), CACTUS | SAND)
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !w.look(|w| self.can_stay(w, p, id)) { uproot(w, p, id); }
    }
    fn on_entity_collide(&self, w: &mut World, _: BlockPos, _: u8, e: &mut Entity) { glue::hurt(w, e, 1) }
}

pub struct Reeds;
impl Behavior for Reeds {
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { grow_column(w, p, id) }
    /// On other reeds, or on grass or dirt that touches water. Unlike most blocks, the cell itself is not checked.
    fn can_place_at(&self, w: &World, p: BlockPos, id: u8) -> bool {
        let ground = p.down();
        match w.id_at(ground) {
            below if below == id => true,
            GRASS | DIRT => SIDES.iter().any(|&s| w.material_at(ground.side(s)) == Material::Water),
            _ => false,
        }
    }
    fn can_stay(&self, w: &World, p: BlockPos, id: u8) -> bool { self.can_place_at(w, p, id) }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !w.look(|w| self.can_stay(w, p, id)) { uproot(w, p, id); }
    }
}
