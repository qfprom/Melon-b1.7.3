//! Objects to and from their save records.

use super::item::still_item;
use super::{arrow, boat, falling_block, minecart, painting_with, primed_tnt, thrown_snowball};
use super::{CHEST_CART, FURNACE_CART};
use crate::entity::{Entity, EntityKind, ProjectileData};
use crate::item::ItemStack;
use crate::save::{EntityBase, EntityData, EntityRecord, ItemRecord, MinecartRecord, StuckRecord, MINECART_SLOTS};

fn stuck(p: &ProjectileData) -> StuckRecord {
    let (x, y, z) = p.tile;
    StuckRecord { tile: [x as i16, y as i16, z as i16], in_tile: p.in_tile as u8, shake: p.shake as u8, in_ground: p.in_ground }
}

fn unstuck(r: &StuckRecord) -> ProjectileData {
    let [x, y, z] = r.tile.map(i32::from);
    ProjectileData { tile: (x, y, z), in_tile: r.in_tile as i32, shake: r.shake as i32, in_ground: r.in_ground, ..Default::default() }
}

/// The record of an object. `None` for mobs, players and objects Beta never saves.
pub fn to_record(e: &Entity) -> Option<EntityRecord> {
    let data = match &e.kind {
        EntityKind::Item(i) => EntityData::Item {
            health: i.health as u8, age: i.age as i16, stack: ItemRecord::new(i.stack.id, i.stack.count, i.stack.damage),
        },
        EntityKind::Painting(p) => EntityData::Painting { dir: p.direction as i8, motive: p.art, tile: [p.x, p.y, p.z] },
        EntityKind::Arrow(p) => EntityData::Arrow { stuck: stuck(p), in_data: p.in_data as u8, from_player: p.from_player },
        EntityKind::Snowball(p) => EntityData::Snowball(stuck(p)),
        EntityKind::PrimedTnt(t) => EntityData::PrimedTnt { fuse: t.fuse as i8 },
        EntityKind::FallingSand(f) => EntityData::FallingSand { tile: f.block_id },
        EntityKind::Minecart(c) => EntityData::Minecart(match c.cart_type {
            0 => MinecartRecord::Empty,
            CHEST_CART => MinecartRecord::Chest(c.cargo.iter().take(MINECART_SLOTS)
                .map(|s| s.map(|s| ItemRecord::new(s.id, s.count, s.damage))).collect()),
            FURNACE_CART => MinecartRecord::Furnace { push_x: c.push_x, push_z: c.push_z, fuel: c.fuel as i16 },
            other => MinecartRecord::Unknown(other),
        }),
        EntityKind::Boat(_) => EntityData::Boat,
        _ => return None,
    };
    let base = EntityBase {
        pos: [e.x, e.y + e.y_slide as f64, e.z],
        motion: [e.motion_x, e.motion_y, e.motion_z],
        yaw: e.yaw, pitch: e.pitch, fall_distance: e.fall_distance,
        fire: e.fire as i16, air: e.air as i16, on_ground: e.on_ground,
    };
    Some(EntityRecord { base, data })
}

/// The object a record describes, not yet in a world. `None` for records of other things.
pub fn from_record(record: &EntityRecord) -> Option<Entity> {
    let b = &record.base;
    let [x, y, z] = b.pos;
    let stack = |r: &ItemRecord| ItemStack::new(r.id, r.count, r.damage);
    let mut e = match &record.data {
        EntityData::Item { health, age, stack: item } => {
            let mut e = still_item(x, y, z, stack(item));
            if let EntityKind::Item(i) = &mut e.kind { (i.health, i.age) = (*health as i32, *age as i32); }
            e
        }
        EntityData::Painting { dir, motive, tile: [x, y, z] } => painting_with(*motive, *x, *y, *z, *dir as i32),
        EntityData::Arrow { stuck, in_data, from_player } => {
            let mut e = arrow(x, y, z);
            e.kind = EntityKind::Arrow(ProjectileData { in_data: *in_data as i32, from_player: *from_player, ..unstuck(stuck) });
            e
        }
        EntityData::Snowball(stuck) => {
            let mut e = thrown_snowball(x, y, z);
            e.kind = EntityKind::Snowball(unstuck(stuck));
            e
        }
        EntityData::PrimedTnt { fuse } => {
            let mut e = primed_tnt(x, y, z);
            if let EntityKind::PrimedTnt(t) = &mut e.kind { t.fuse = *fuse as i32; }
            e
        }
        EntityData::FallingSand { tile } => {
            // Beta sizes a falling block only when it leaves the grid. One from a save has the size of any
            // new entity, stands on its position and does not keep others from building.
            let mut e = falling_block(x, y, z, *tile);
            e.set_size(0.6, 1.8);
            (e.y_offset, e.prevents_spawning) = (0.0, false);
            e
        }
        EntityData::Minecart(cart) => {
            let mut e = minecart(x, y, z, match cart {
                MinecartRecord::Empty => 0,
                MinecartRecord::Chest(_) => CHEST_CART,
                MinecartRecord::Furnace { .. } => FURNACE_CART,
                MinecartRecord::Unknown(other) => *other,
            });
            if let EntityKind::Minecart(c) = &mut e.kind {
                match cart {
                    MinecartRecord::Chest(items) => for (slot, item) in c.cargo.iter_mut().zip(items) { *slot = item.as_ref().map(stack); },
                    MinecartRecord::Furnace { push_x, push_z, fuel } => (c.push_x, c.push_z, c.fuel) = (*push_x, *push_z, *fuel as i32),
                    _ => {}
                }
            }
            e
        }
        EntityData::Boat => boat(x, y, z),
        _ => return None,
    };
    // A painting stays where its wall block puts it.
    if !matches!(e.kind, EntityKind::Painting(_)) { e.place_exactly(x, y, z, b.yaw, b.pitch); }
    [e.motion_x, e.motion_y, e.motion_z] = b.motion;
    (e.fall_distance, e.fire, e.air, e.on_ground) = (b.fall_distance, b.fire as i32, b.air as i32, b.on_ground);
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falling_sand_from_a_save_is_not_the_size_of_a_block() {
        let live = falling_block(0.5, 80.5, 0.5, 12);
        assert_eq!((live.width, live.height, live.y_offset), (0.98, 0.98, 0.49));
        let mut record = to_record(&live).unwrap();
        record.base.motion = [0.0, -0.4, 0.0];
        let e = from_record(&record).unwrap();
        assert_eq!((e.width, e.height, e.y_offset, e.prevents_spawning), (0.6, 1.8, 0.0, false));
        assert_eq!((e.aabb.min_y, e.motion_y), (80.5, -0.4));
    }
}
