// SWARM-STUB: owned by agent 5 (player). Only what the objects ask of a player.
use crate::item::Inventory;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerData {
    pub inventory: Inventory,
    /// The hook this player has out.
    pub fish_hook: Option<i32>,
}
