//! Mobs to and from their save records.

use super::super::{Entity, EntityKind};
use super::{new_by_name, slime};
use crate::save::{EntityBase, EntityData, EntityRecord, LivingRecord, PLAIN_MOBS};

/// The record of a mob. `None` for anything that is not one.
pub fn to_record(e: &Entity) -> Option<EntityRecord> {
    if !e.kind.is_mob() { return None; }
    let l = &e.living;
    let living = LivingRecord {
        health: l.health as i16, hurt_time: l.hurt_time as i16, death_time: l.death_time as i16, attack_time: l.attack_time as i16,
    };
    let data = match &e.kind {
        EntityKind::Creeper(c) => EntityData::Creeper { living, powered: c.powered },
        EntityKind::Slime(s) => EntityData::Slime { living, size: s.size as i8 },
        EntityKind::PigZombie(p) => EntityData::PigZombie { living, anger: p.anger as i16 },
        EntityKind::Pig(p) => EntityData::Pig { living, saddle: p.saddled },
        EntityKind::Sheep(s) => EntityData::Sheep { living, sheared: s.sheared, color: s.color },
        EntityKind::Wolf(w) => EntityData::Wolf { living, angry: w.angry, sitting: w.sitting, owner: w.owner.clone() },
        kind => {
            let name = kind.save_name()?;
            EntityData::Mob { name: PLAIN_MOBS.into_iter().find(|n| *n == name)?, living }
        }
    };
    let base = EntityBase {
        pos: [e.x, e.y + e.y_slide as f64, e.z],
        motion: [e.motion_x, e.motion_y, e.motion_z],
        yaw: e.yaw, pitch: e.pitch, fall_distance: e.fall_distance,
        fire: e.fire as i16, air: e.air as i16, on_ground: e.on_ground,
    };
    Some(EntityRecord { base, data })
}

/// The mob a record describes, not yet in a world. What is not saved, such as the time to the next egg, is rolled
/// anew. `None` for records of other things.
pub fn from_record(record: &EntityRecord) -> Option<Entity> {
    use EntityData as Data;
    let living = match &record.data {
        Data::Mob { living, .. } | Data::Creeper { living, .. } | Data::Slime { living, .. } | Data::PigZombie { living, .. }
        | Data::Pig { living, .. } | Data::Sheep { living, .. } | Data::Wolf { living, .. } => living,
        _ => return None,
    };
    let mut e = new_by_name(record.data.id())?;
    let b = &record.base;
    e.place_exactly(b.pos[0], b.pos[1], b.pos[2], b.yaw, b.pitch);
    [e.motion_x, e.motion_y, e.motion_z] = b.motion;
    (e.fall_distance, e.fire, e.air, e.on_ground) = (b.fall_distance, b.fire as i32, b.air as i32, b.on_ground);
    let l = &mut e.living;
    (l.health, l.hurt_time) = (living.health as i32, living.hurt_time as i32);
    (l.death_time, l.attack_time) = (living.death_time as i32, living.attack_time as i32);
    match (&mut e.kind, &record.data) {
        (EntityKind::Creeper(c), Data::Creeper { powered, .. }) => c.powered = *powered,
        // Growing to its size also gives a slime its full health back.
        (EntityKind::Slime(_), Data::Slime { size, .. }) => slime::set_size(&mut e, *size as i32),
        (EntityKind::PigZombie(p), Data::PigZombie { anger, .. }) => p.anger = *anger as i32,
        (EntityKind::Pig(p), Data::Pig { saddle, .. }) => p.saddled = *saddle,
        (EntityKind::Sheep(s), Data::Sheep { sheared, color, .. }) => (s.sheared, s.color) = (*sheared, *color),
        (EntityKind::Wolf(w), Data::Wolf { angry, sitting, owner, .. }) => {
            (w.angry, w.sitting, w.tamed) = (*angry, *sitting, !owner.is_empty());
            w.owner = owner.clone();
        }
        _ => {}
    }
    Some(e)
}
