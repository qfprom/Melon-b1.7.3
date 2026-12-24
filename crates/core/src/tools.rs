//! How fast a player digs. The figures per tool live in `item`; this is the rule that combines them.
//!
//! Checked against `Block.strength(player)` of the running game by `tools/test_mining_parity.py`.
use crate::item::{self, Inventory};

/// Speed multiplier of an item (0 is a bare hand) against a block.
pub fn tool_speed(tool: u16, block: u8) -> f32 { item::dig_speed(tool as i16, block) }

/// Does the block drop its item when broken with `tool`?
pub fn can_harvest(tool: u16, block: u8) -> bool { drops_by_hand(block) || item::can_harvest(tool as i16, block) }

/// Everything but stone, metal, snow and web gives its drops to a bare hand.
pub fn drops_by_hand(block: u8) -> bool {
    !matches!(block, 1 | 4 | 7 | 14..=16 | 21..=24 | 30 | 41..=45 | 48 | 49 | 52 | 56 | 57 | 61 | 62 | 67 | 70 | 71 | 73 | 74 | 78 | 80 | 87 | 89)
}

pub fn can_harvest_block(inventory: &Inventory, block: u8) -> bool { drops_by_hand(block) || inventory.can_harvest(block) }

/// Digging speed of whatever is in hand. Eyes under water and hanging in the air each make it five times slower.
pub fn effective_speed(inventory: &Inventory, block: u8, under_water: bool, on_ground: bool) -> f32 {
    let mut speed = inventory.dig_speed(block);
    if under_water { speed /= 5.0; }
    if !on_ground { speed /= 5.0; }
    speed
}

/// Share of the block that one tick takes off. The block breaks when the sum reaches 1.
pub fn dig_strength(inventory: &Inventory, block: u8, speed: f32) -> f32 {
    let hardness = crate::blocks::def(block).hardness;
    if hardness < 0.0 { 0.0 }
    else if can_harvest_block(inventory, block) { speed / hardness / 30.0 }
    // Without the right tool neither speed nor surroundings matter.
    else { 1.0 / hardness / 100.0 }
}
