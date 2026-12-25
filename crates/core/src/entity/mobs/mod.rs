//! Every creature of Beta 1.7.3 that is not a player.
//!
//! Each mob is a unit struct implementing [`Behavior`] with only its differences from the shared rules. State that
//! belongs to one kind sits in its [`EntityKind`] variant.

use super::{Behavior, Entity, EntityKind};

pub mod ai;
mod animals;
mod ghast;
mod hands;
mod hostile;
pub mod saved;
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
        EntityKind::Monster => &hostile::Monster,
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

/// Beta counts zombie pigmen among the zombies, and everything built on the monster class among the monsters.
pub fn counts_as(kind: &EntityKind, what: &EntityKind) -> bool {
    match what {
        EntityKind::Zombie => matches!(kind, EntityKind::PigZombie(_)),
        EntityKind::Monster => kind.is_monster(),
        _ => false,
    }
}

/// A new mob with everything a fresh one rolls for. Not yet placed or in the world.
pub fn new_mob(kind: EntityKind) -> Entity {
    let mut e = Entity::new(kind);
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

/// A new mob by the number it has in packets.
pub fn new_by_network_id(id: u8) -> Option<Entity> {
    const NAMES: [&str; 15] = [
        "Creeper", "Skeleton", "Spider", "Giant", "Zombie", "Slime", "Ghast", "PigZombie", "Pig", "Sheep", "Cow", "Chicken",
        "Squid", "Wolf", "Monster",
    ];
    NAMES.into_iter().filter_map(EntityKind::from_save_name).find(|k| k.type_id() == id).map(new_mob)
}

/// A new mob by its save name, such as "Zombie". "Mob" names a class that is only a base for others: nothing comes of it.
pub fn new_by_name(name: &str) -> Option<Entity> {
    EntityKind::from_save_name(name).filter(|k| k.is_mob() && *k != EntityKind::Mob).map(new_mob)
}
