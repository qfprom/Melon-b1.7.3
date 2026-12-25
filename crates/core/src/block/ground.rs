//! Ground blocks: grass, farmland, falling sand and gravel, snow, ice, soul sand, sponge.
use super::glue::{self, Spawn};
use super::ids::*;
use super::plants::uproot;
use super::{drop_items, info, is_opaque_cube, Behavior, Material};
use crate::entity::Entity;
use crate::world::World;
use crate::BlockPos;

pub struct Grass;
impl Behavior for Grass {
    /// Dies in the dark under something thick, spreads to nearby dirt in good light.
    fn update_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        if w.remote { return; }
        let above = p.up();
        let light = w.look(|w| w.light_value(above.x, above.y, above.z));
        if light < 4 && info(w.id_at(above)).opacity > 2 {
            if w.rand.next_i32_bound(4) == 0 { w.put_id(p, DIRT); }
        } else if light >= 9 {
            let dx = w.rand.next_i32_bound(3) - 1;
            let dy = w.rand.next_i32_bound(5) - 3;
            let dz = w.rand.next_i32_bound(3) - 1;
            let to = p.offset(dx, dy, dz);
            let over = to.up();
            if w.look(|w| w.id_at(to) == DIRT && w.light_value(over.x, over.y, over.z) >= 4 && info(w.id_at(over)).opacity <= 2) {
                w.put_id(to, GRASS);
            }
        }
    }
}

pub struct Farmland;

fn water_near(w: &World, p: BlockPos) -> bool {
    (-4..=4).any(|dx| (0..=1).any(|dy| (-4..=4).any(|dz| w.material_at(p.offset(dx, dy, dz)) == Material::Water)))
}

impl Behavior for Farmland {
    fn update_tick(&self, w: &mut World, p: BlockPos, _: u8) {
        if w.rand.next_i32_bound(5) != 0 { return; }
        if w.look(|w| water_near(w, p)) || glue::rains_at(w, p.up()) {
            w.put_meta(p, 7);
            return;
        }
        let wetness = w.meta_at(p);
        if wetness > 0 {
            w.put_meta(p, wetness - 1);
        } else if w.id_at(p.up()) != WHEAT {
            w.put_id(p, DIRT);
        }
    }
    /// Trampling.
    fn on_entity_walk(&self, w: &mut World, p: BlockPos, _: u8, _: &mut Entity) {
        if w.rand.next_i32_bound(4) == 0 { w.put_id(p, DIRT); }
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, _: u8, _: u8) {
        if w.material_at(p.up()).is_solid() { w.put_id(p, DIRT); }
    }
}

/// Sand and gravel.
pub struct Falling;

/// Can a falling block pass through what is here?
pub fn can_fall_into(w: &World, p: BlockPos) -> bool {
    let id = w.id_at(p);
    id == AIR || id == FIRE || info(id).material.is_liquid()
}

impl Behavior for Falling {
    fn on_placed(&self, w: &mut World, p: BlockPos, id: u8) { w.tick_later(p, id, info(id).tick_rate as i32); }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) { self.on_placed(w, p, id); }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if p.y < 0 || !can_fall_into(w, p.down()) { return; }
        if !w.immediate_ticks && w.loaded_around(p, 32) {
            let mid = |v: i32| (v as f32 + 0.5f32) as f64;
            glue::spawn(w, Spawn::FallingBlock { id, x: mid(p.x), y: mid(p.y), z: mid(p.z) });
            return;
        }
        w.clear(p);
        let mut to = p;
        while can_fall_into(w, to.down()) && to.y > 0 { to = to.down(); }
        if to.y > 0 { w.put_id(to, id); }
    }
}

/// Beta's sponge soaks nothing up. Removing one only wakes the blocks around it.
pub struct Sponge;
impl Behavior for Sponge {
    fn on_removed(&self, w: &mut World, p: BlockPos, _: u8) {
        for dx in -2..=2 { for dy in -2..=2 { for dz in -2..=2 {
            let q = p.offset(dx, dy, dz);
            let id = w.look(|w| w.id_at(q));
            w.notify_neighbors(q.x, q.y, q.z, id);
        } } }
    }
}

pub struct SnowLayer;
impl Behavior for SnowLayer {
    fn can_place_at(&self, w: &World, p: BlockPos, _: u8) -> bool {
        let below = w.id_at(p.down());
        below != AIR && is_opaque_cube(below) && info(below).material.blocks_movement()
    }
    fn on_neighbor_change(&self, w: &mut World, p: BlockPos, id: u8, _: u8) {
        if !self.can_place_at(w, p, id) { uproot(w, p, id); }
    }
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.block_light(p.x, p.y, p.z) > 11 { uproot(w, p, id); }
    }
}

pub struct SnowBlock;
impl Behavior for SnowBlock {
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) { SnowLayer.update_tick(w, p, id) }
}

pub struct Ice;
impl Behavior for Ice {
    fn update_tick(&self, w: &mut World, p: BlockPos, id: u8) {
        if w.block_light(p.x, p.y, p.z) > 11 - info(id).opacity {
            let meta = w.meta_at(p);
            drop_items(w, p.x, p.y, p.z, id, meta, 1.0);
            w.put_id(p, WATER);
        }
    }
}

pub struct SoulSand;
impl Behavior for SoulSand {
    fn on_entity_collide(&self, _: &mut World, _: BlockPos, _: u8, e: &mut Entity) {
        e.motion_x *= 0.4;
        e.motion_z *= 0.4;
    }
}
