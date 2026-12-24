//! Every creature of Beta 1.7.3 that is not a player.
//!
//! Each mob is a unit struct implementing [`Behavior`] with only its differences from the shared rules. State that
//! belongs to one kind sits in its [`EntityKind`] variant.

use super::{living, Behavior, Entity, EntityKind};
use crate::nbt::NbtTag;
use std::collections::BTreeMap;

pub mod ai;
mod animals;
mod ghast;
mod hands;
mod hostile;
mod slime;
mod squid;
mod wolf;

pub use animals::sheep_color;
pub use slime::set_size as set_slime_size;
pub use wolf::rally as rally_wolves;

/// The data inside a kind the caller has already established.
macro_rules! data {
    ($e:expr, $kind:ident) => { match &mut $e.kind { super::EntityKind::$kind(d) => d, k => unreachable!("not this mob: {k:?}") } };
}
macro_rules! peek {
    ($e:expr, $kind:ident) => { match &$e.kind { super::EntityKind::$kind(d) => d, k => unreachable!("not this mob: {k:?}") } };
}
pub(self) use {data, peek};

pub fn behavior(kind: &EntityKind) -> &'static dyn Behavior {
    match kind {
        EntityKind::Creeper(_) => &hostile::Creeper,
        EntityKind::Skeleton => &hostile::Skeleton,
        EntityKind::Spider => &hostile::Spider,
        EntityKind::Giant => &hostile::Giant,
        EntityKind::Zombie => &hostile::Zombie,
        EntityKind::PigZombie(_) => &hostile::PigZombie,
        EntityKind::Slime(_) => &slime::Slime,
        EntityKind::Ghast(_) => &ghast::Ghast,
        EntityKind::Pig(_) => &animals::Pig,
        EntityKind::Sheep(_) => &animals::Sheep,
        EntityKind::Cow => &animals::Cow,
        EntityKind::Chicken(_) => &animals::Chicken,
        EntityKind::Squid(_) => &squid::Squid,
        EntityKind::Wolf(_) => &wolf::Wolf,
        k => unreachable!("not a mob: {k:?}"),
    }
}

/// Is this a member of the hostile half of the mob cap?
pub fn is_enemy(kind: &EntityKind) -> bool { kind.is_monster() || matches!(kind, EntityKind::Slime(_) | EntityKind::Ghast(_)) }
pub fn is_animal(kind: &EntityKind) -> bool {
    matches!(kind, EntityKind::Pig(_) | EntityKind::Sheep(_) | EntityKind::Cow | EntityKind::Chicken(_) | EntityKind::Wolf(_))
}

/// Beta counts zombie pigmen among the zombies.
pub fn counts_as(kind: &EntityKind, what: &EntityKind) -> bool { matches!((kind, what), (EntityKind::PigZombie(_), EntityKind::Zombie)) }

/// A new mob with everything a fresh one rolls for. Not yet placed or in the world.
pub fn new_mob(kind: EntityKind) -> Entity {
    let mut e = living::new_living(kind);
    let size = e.kind.dimensions();
    e.set_size(size.width, size.height);
    e.set_position(0.0, 0.0, 0.0);
    e.living.health = e.kind.start_health();
    e.living.speed = e.kind.move_speed();
    e.fire_immune = e.kind.immune_to_fire();
    match &mut e.kind {
        EntityKind::Slime(_) => slime::roll(&mut e),
        EntityKind::Squid(_) => squid::roll(&mut e),
        EntityKind::Chicken(c) => {
            c.wing_speed = 1.0;
            c.egg_timer = e.rand.next_i32_bound(6000) + 6000;
        }
        _ => {}
    }
    e
}

/// A new mob by its save name, such as "Zombie".
pub fn new_by_name(name: &str) -> Option<Entity> { EntityKind::from_save_name(name).filter(|k| k.is_mob()).map(new_mob) }

/// Save fields only this kind of mob has, added to those of every living entity.
pub fn write_extra(e: &Entity, out: &mut BTreeMap<String, NbtTag>) {
    let flag = |b: bool| NbtTag::Byte(b as i8);
    let mut put = |name: &str, tag| { out.insert(name.into(), tag); };
    match &e.kind {
        EntityKind::Creeper(c) if c.powered => put("powered", flag(true)),
        EntityKind::Slime(s) => put("Size", NbtTag::Int(s.size - 1)),
        EntityKind::PigZombie(p) => put("Anger", NbtTag::Short(p.anger as i16)),
        EntityKind::Pig(p) => put("Saddle", flag(p.saddled)),
        EntityKind::Sheep(s) => {
            put("Sheared", flag(s.sheared));
            put("Color", NbtTag::Byte(s.color as i8));
        }
        EntityKind::Wolf(w) => {
            put("Angry", flag(w.angry));
            put("Sitting", flag(w.sitting));
            put("Owner", NbtTag::String(w.owner.clone()));
        }
        _ => {}
    }
}

/// Read back what [`write_extra`] stored. Missing fields read as zero. Call after placing the entity.
pub fn read_extra(e: &mut Entity, tag: &BTreeMap<String, NbtTag>) {
    let number = |name: &str| match tag.get(name) {
        Some(NbtTag::Byte(v)) => *v as i32,
        Some(NbtTag::Short(v)) => *v as i32,
        Some(NbtTag::Int(v)) => *v,
        _ => 0,
    };
    match &mut e.kind {
        EntityKind::Creeper(c) => c.powered = number("powered") != 0,
        EntityKind::Slime(_) => slime::set_size(e, number("Size") + 1),
        EntityKind::PigZombie(p) => p.anger = number("Anger"),
        EntityKind::Pig(p) => p.saddled = number("Saddle") != 0,
        EntityKind::Sheep(s) => {
            s.sheared = number("Sheared") != 0;
            s.color = number("Color") as u8 & 15;
        }
        EntityKind::Wolf(w) => {
            w.angry = number("Angry") != 0;
            w.sitting = number("Sitting") != 0;
            if let Some(NbtTag::String(owner)) = tag.get("Owner").filter(|t| !matches!(t, NbtTag::String(s) if s.is_empty())) {
                w.owner = owner.clone();
                w.tamed = true;
            }
        }
        _ => {}
    }
}
