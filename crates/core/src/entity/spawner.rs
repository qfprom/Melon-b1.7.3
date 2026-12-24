// SWARM-STUB: owned by agent 6 (mobs). On merge take agent 6's version of this file.
//! Natural mob spawning.
use crate::world::World;

/// One round of spawning around all players.
pub fn spawn_tick(_world: &mut World, _hostile: bool, _peaceful: bool) {}
/// Everyone sleeps: may a monster appear beside a bed? True if one woke a player.
pub fn disturb_sleepers(_world: &mut World) -> bool { false }
