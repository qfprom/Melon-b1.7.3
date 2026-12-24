// SWARM-STUB: owned by agent 5 (player). Only what mobs ask of a player.
use crate::items::ItemStack;
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerData { pub name: String, pub held: Option<ItemStack>, pub sleeping: bool }
