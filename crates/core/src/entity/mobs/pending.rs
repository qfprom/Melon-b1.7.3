// SWARM-STUB: what mobs need from branches that have not landed. Replace the callers and delete this file.
use super::Entity;
use crate::world::World;

/// Agent 7: explosion centred on `source`.
pub fn explode(_world: &mut World, _source: &mut Entity, _power: f32) {}

/// Agent 2: is there a thunderstorm?
pub fn thundering(_world: &World) -> bool { false }
