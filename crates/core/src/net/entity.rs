//! What the network needs to know about an entity: how to spawn it, how far and how often to report it.

use super::wire::{MetaValue, Metadata, WireItem};
use crate::entity::objects::ARTS;
use crate::entity::{Entity, EntityKind as Live};
use crate::packets::Packet;

#[derive(Debug, Clone, PartialEq)]
pub enum EntityKind {
    Player { name: String },
    FishingHook,
    Arrow { owner: i32 },
    Fireball { owner: i32, acceleration: [f64; 3] },
    Snowball,
    Egg,
    Item(WireItem),
    /// 0 plain, 1 chest, 2 furnace.
    Minecart(u8),
    Boat,
    /// A mob by its network ID, 50 to 95.
    Mob(u8),
    PrimedTnt,
    /// 12 sand or 13 gravel.
    FallingBlock(u8),
    Painting { title: String, x: i32, y: i32, z: i32, direction: i32 },
}

/// Snapshot of one entity for the tracker.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityView {
    pub id: i32,
    pub kind: EntityKind,
    pub pos: [f64; 3],
    pub motion: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub metadata: Metadata,
    /// Held item, then boots to helmet.
    pub equipment: [Option<WireItem>; 5],
    /// Bed that a player lies in.
    pub bed: Option<(i32, i32, i32)>,
    /// A hit or an explosion changed the motion. The owner gets the new velocity as well.
    pub knocked: bool,
}

/// Reporting rules of one entity kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracking {
    /// Blocks along x and z, before the view distance limits it.
    pub range: i32,
    /// Ticks between position reports.
    pub interval: u32,
    pub velocity: bool,
}

const SQUID: u8 = 94;

impl EntityKind {
    pub fn tracking(&self) -> Tracking {
        let (range, interval, velocity) = match self {
            EntityKind::Player { .. } => (512, 2, false),
            EntityKind::FishingHook => (64, 5, true),
            EntityKind::Arrow { .. } => (64, 20, false),
            EntityKind::Fireball { .. } => (64, 10, false),
            EntityKind::Snowball | EntityKind::Egg => (64, 10, true),
            EntityKind::Item(_) => (64, 20, true),
            EntityKind::Minecart(_) | EntityKind::Boat => (160, 5, true),
            EntityKind::Mob(SQUID) => (160, 3, true),
            EntityKind::Mob(_) => (160, 3, false),
            EntityKind::PrimedTnt => (160, 10, true),
            EntityKind::FallingBlock(_) => (160, 20, true),
            EntityKind::Painting { .. } => (160, u32::MAX, false),
        };
        Tracking { range, interval, velocity }
    }
}

/// Position in 1/32 block.
pub fn fixed(v: f64) -> i32 {
    (v * 32.0).floor() as i32
}

/// Angle in 1/256 turn, wrapped into a byte.
pub fn angle(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0) as i32 as i8
}

/// Same, rounded down. Movement reports use this one.
pub fn angle_floor(degrees: f32) -> i32 {
    (degrees * 256.0 / 360.0).floor() as i32
}

/// Velocity in 1/8000 block per tick, limited to 3.9 blocks per tick.
pub fn velocity(motion: [f64; 3]) -> [i16; 3] {
    motion.map(|v| (v.clamp(-3.9, 3.9) * 8000.0) as i16)
}

fn kind_of(e: &Entity) -> Option<EntityKind> {
    let shooter = |s: Option<i32>| s.unwrap_or(0);
    Some(match &e.kind {
        Live::Player(p) => EntityKind::Player { name: p.name.clone() },
        Live::Item(i) => EntityKind::Item(i.stack.into()),
        Live::Painting(p) => EntityKind::Painting {
            title: ARTS.get(p.art)?.name.into(), x: p.x, y: p.y, z: p.z, direction: p.direction,
        },
        Live::Arrow(a) => EntityKind::Arrow { owner: shooter(a.shooter) },
        Live::Snowball(_) => EntityKind::Snowball,
        Live::Egg(_) => EntityKind::Egg,
        Live::Fireball(f) => EntityKind::Fireball {
            owner: shooter(f.projectile.shooter), acceleration: [f.accel_x, f.accel_y, f.accel_z],
        },
        Live::FishingHook(_) => EntityKind::FishingHook,
        Live::FallingSand(s) => EntityKind::FallingBlock(s.block_id),
        Live::PrimedTnt(_) => EntityKind::PrimedTnt,
        Live::Minecart(c) => EntityKind::Minecart(c.cart_type as u8),
        Live::Boat(_) => EntityKind::Boat,
        // A client knows the number 48 of this base class, but cannot make one.
        Live::None | Live::Lightning(_) | Live::Mob => return None,
        mob => EntityKind::Mob(mob.type_id()),
    })
}

/// The watched values: the common flags at 0, those of the kind from 16.
fn metadata_of(e: &Entity) -> Metadata {
    let bits = |all: &[bool]| all.iter().enumerate().fold(0i8, |b, (i, on)| b | (*on as i8) << i);
    let mut out = vec![(0, MetaValue::Byte(e.flags as i8))];
    let mut byte = |index: u8, value: i8| out.push((index, MetaValue::Byte(value)));
    match &e.kind {
        Live::Creeper(c) => {
            byte(16, c.state as i8);
            byte(17, c.powered as i8);
        }
        Live::Slime(s) => byte(16, s.size as i8),
        Live::Ghast(g) => byte(16, g.charging as i8),
        Live::Pig(p) => byte(16, p.saddled as i8),
        Live::Sheep(s) => byte(16, s.color as i8 | (s.sheared as i8) << 4),
        Live::Wolf(w) => {
            byte(16, bits(&[w.sitting, w.angry, w.tamed]));
            out.push((17, MetaValue::Text(w.owner.clone())));
            out.push((18, MetaValue::Int(w.shown_health)));
        }
        _ => {}
    }
    out
}

/// Only players have an inventory that others get to know. Clients give mobs their weapons by themselves.
fn equipment_of(e: &Entity) -> [Option<WireItem>; 5] {
    let Live::Player(p) = &e.kind else { return [None; 5] };
    let [boots, legs, chest, helmet] = p.inventory.armor;
    [p.held(), boots, legs, chest, helmet].map(|s| s.map(WireItem::from))
}

impl EntityView {
    /// What a server shows of a living entity. `None` for what clients cannot be told about.
    pub fn of(e: &Entity) -> Option<Self> {
        Some(Self {
            id: e.id,
            kind: kind_of(e)?,
            pos: [e.x, e.y, e.z],
            motion: [e.motion_x, e.motion_y, e.motion_z],
            yaw: e.yaw,
            pitch: e.pitch,
            metadata: metadata_of(e),
            equipment: equipment_of(e),
            bed: if let Live::Player(p) = &e.kind { p.bed.filter(|_| p.sleeping) } else { None },
            knocked: e.velocity_changed,
        })
    }

    pub fn velocity_packet(&self) -> Packet {
        let [vx, vy, vz] = velocity(self.motion);
        Packet::EntityVelocity { entity_id: self.id, vx, vy, vz }
    }

    pub fn spawn_packet(&self) -> Packet {
        let entity_id = self.id;
        let [x, y, z] = self.pos.map(fixed);
        let object = |kind: i8, thrown: (i32, [i16; 3])| Packet::SpawnObject { entity_id, kind, x, y, z, thrown };
        let plain = |kind: i8| object(kind, (0, [0; 3]));
        match &self.kind {
            EntityKind::Player { name } => Packet::SpawnPlayer {
                entity_id,
                name: name.clone(),
                x,
                y,
                z,
                yaw: angle(self.yaw),
                pitch: angle(self.pitch),
                held_item: self.equipment[0].map_or(0, |i| i.id),
            },
            EntityKind::Item(item) => {
                let [vx, vy, vz] = self.motion.map(|v| (v * 128.0) as i32 as i8);
                Packet::SpawnItem {
                    entity_id, item_id: item.id, count: item.count, damage: item.damage, x, y, z, vx, vy, vz,
                }
            }
            EntityKind::Mob(kind) => Packet::SpawnMob {
                entity_id,
                kind: *kind as i8,
                x,
                y,
                z,
                yaw: angle(self.yaw),
                pitch: angle(self.pitch),
                metadata: self.metadata.clone(),
            },
            EntityKind::Painting { title, x, y, z, direction } => Packet::SpawnPainting {
                entity_id, title: title.clone(), x: *x, y: *y, z: *z, direction: *direction,
            },
            EntityKind::Arrow { owner } => object(60, (if *owner > 0 { *owner } else { entity_id }, velocity(self.motion))),
            EntityKind::Fireball { owner, acceleration } => object(63, (*owner, velocity(*acceleration))),
            EntityKind::Minecart(kind) => plain(10 + *kind as i8),
            EntityKind::Boat => plain(1),
            EntityKind::PrimedTnt => plain(50),
            EntityKind::Snowball => plain(61),
            EntityKind::Egg => plain(62),
            EntityKind::FallingBlock(block) => plain(if *block == 13 { 71 } else { 70 }),
            EntityKind::FishingHook => plain(90),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_can_make_each_mob_that_the_server_tells_it_of() {
        for id in (49..=57).chain(90..=95) {
            let mob = crate::entity::mobs::new_by_network_id(id).expect("a mob");
            assert_eq!(kind_of(&mob), Some(EntityKind::Mob(id)));
        }
    }
}
