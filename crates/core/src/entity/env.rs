// SWARM-STUB: owned by agent 5 (player).
use crate::items::ItemStack;
pub fn stack(id: i32, count: i32, damage: i32) -> ItemStack { ItemStack { id: id as u16, count: count as u8, damage: damage as u16 } }
