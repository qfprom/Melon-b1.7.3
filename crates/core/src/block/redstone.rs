// SWARM-STUB: owned by agent 4 (circuits). Take agent 4's version of this file on merge.
use super::Behavior;

pub struct Stub;
impl Behavior for Stub {}
pub static BEHAVIOR: &dyn Behavior = &Stub;
