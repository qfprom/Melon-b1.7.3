//! What mobs do with the item in a player's hand.
use super::super::stack;
use super::{Entity, EntityKind};
use crate::item::ItemStack;

pub fn held(player: &Entity) -> Option<ItemStack> {
    match &player.kind { EntityKind::Player(p) => p.held(), _ => None }
}
pub fn holds(player: &Entity, item: i32) -> bool { held(player).is_some_and(|s| s.id as i32 == item) }

fn put(player: &mut Entity, s: Option<ItemStack>) {
    if let EntityKind::Player(p) = &mut player.kind { p.inventory.set_selected(s); }
}

pub fn use_up_one(player: &mut Entity) {
    let Some(mut s) = held(player) else { return };
    s.count -= 1;
    put(player, (s.count > 0).then_some(s));
}

pub fn replace(player: &mut Entity, item: i32) { put(player, Some(stack(item, 1, 0))); }

/// One use of a tool.
pub fn wear(player: &mut Entity) {
    let Some(mut s) = held(player) else { return };
    let broke = s.wear(1);
    put(player, Some(s));
    if let (true, EntityKind::Player(p)) = (broke, &mut player.kind) { p.stats.items_broken.push((s.id, 1)); }
}
