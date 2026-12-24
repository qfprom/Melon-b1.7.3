//! What mobs do with the item in a player's hand.
use super::super::env::stack;
use super::{Entity, EntityKind};
use crate::items::ItemStack;

pub fn held(player: &Entity) -> Option<&ItemStack> {
    match &player.kind { EntityKind::Player(p) => p.held.as_ref(), _ => None }
}
pub fn holds(player: &Entity, item: i32) -> bool { held(player).is_some_and(|s| s.id as i32 == item) }

fn slot(player: &mut Entity) -> Option<&mut Option<ItemStack>> {
    match &mut player.kind { EntityKind::Player(p) => Some(&mut p.held), _ => None }
}

pub fn use_up_one(player: &mut Entity) {
    let Some(slot) = slot(player) else { return };
    if let Some(s) = slot { s.count = s.count.saturating_sub(1); }
    if slot.as_ref().is_some_and(|s| s.count == 0) { *slot = None; }
}

pub fn replace(player: &mut Entity, item: i32) {
    if let Some(slot) = slot(player) { *slot = Some(stack(item, 1, 0)); }
}

/// One use of a tool that breaks after `uses`. A broken tool leaves an empty stack behind for this tick.
pub fn wear(player: &mut Entity, uses: u16) {
    let Some(Some(s)) = slot(player) else { return };
    s.damage += 1;
    if s.damage > uses { (s.count, s.damage) = (s.count.saturating_sub(1), 0); }
}
