// SWARM-STUB: owned by agent 6 (mobs). On merge take agent 6's version of this folder.
//! Each mob is a unit struct implementing [`Behavior`] with only its differences from the defaults.
use super::*;

struct DefaultMob;
impl Behavior for DefaultMob {}

pub fn behavior(_kind: &EntityKind) -> &'static dyn Behavior { &DefaultMob }

/// A player hit `foe` or was hit by it: its tame wolves join in. `standing_only` leaves sitting ones alone.
pub fn rally_wolves(_world: &mut World, _player: &mut Entity, _foe: &Attacker, _standing_only: bool) {}
