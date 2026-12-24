// SWARM-STUB: owned by agent 7 (objects). On merge take agent 7's version of this folder.
//! Each object is a unit struct implementing [`Behavior`] with only its differences from the defaults.
use super::*;

pub mod trig;

struct DefaultObject;
impl Behavior for DefaultObject {}

pub fn behavior(_kind: &EntityKind) -> &'static dyn Behavior { &DefaultObject }
