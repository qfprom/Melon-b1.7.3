// SWARM-STUB: copy of agent 9's file so the player can use it. On merge take agent 9's version.
use super::registry::{can_harvest, def, dig_speed, ItemKind};
use super::stack::ItemStack;
use crate::container::Storage;

pub const MAIN_SLOTS: usize = 36;
pub const ARMOR_SLOTS: usize = 4;

/// The player's 36 slots (0..=8 is the hotbar), four armour slots (0 boots, 3 helmet) and the stack on the cursor.
///
/// Seen as [`Storage`], slots 36..=39 are the armour.
#[derive(Debug, Clone, PartialEq)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; MAIN_SLOTS],
    pub armor: [Option<ItemStack>; ARMOR_SLOTS],
    pub held: Option<ItemStack>,
    pub selected: usize,
    /// Ticks left of the "pop" animation after a stack grew, per main slot.
    pub pop: [u8; MAIN_SLOTS],
    /// Set by any slot change; the owner clears it.
    pub changed: bool,
}

impl Default for Inventory {
    fn default() -> Self {
        Self { slots: [None; MAIN_SLOTS], armor: [None; ARMOR_SLOTS], held: None, selected: 0, pop: [0; MAIN_SLOTS], changed: false }
    }
}

impl Storage for Inventory {
    fn len(&self) -> usize { MAIN_SLOTS + ARMOR_SLOTS }
    fn get(&self, slot: usize) -> Option<ItemStack> {
        if slot < MAIN_SLOTS { self.slots[slot] } else { self.armor[slot - MAIN_SLOTS] }
    }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) {
        if slot < MAIN_SLOTS { self.slots[slot] = stack } else { self.armor[slot - MAIN_SLOTS] = stack }
    }
    fn mark_changed(&mut self) { self.changed = true; }
}

const POP_TICKS: u8 = 5;
const SLOT_LIMIT: i8 = 64;

impl Inventory {
    pub fn new() -> Self { Self::default() }

    pub fn selected_stack(&self) -> Option<ItemStack> {
        if self.selected < 9 { self.slots[self.selected] } else { None }
    }

    /// Replace the stack in hand, clearing the slot when nothing is left of it.
    pub fn set_selected(&mut self, stack: Option<ItemStack>) {
        self.slots[self.selected] = stack.filter(|s| s.count != 0);
    }

    fn first_with(&self, id: i16) -> Option<usize> { self.slots.iter().position(|s| s.is_some_and(|s| s.id == id)) }

    fn first_empty(&self) -> Option<usize> { self.slots.iter().position(Option::is_none) }

    fn first_with_room(&self, stack: &ItemStack) -> Option<usize> {
        self.slots.iter().position(|s| {
            s.is_some_and(|s| s.is_stackable() && s.merges_with(stack) && s.count < s.max_stack() && s.count < SLOT_LIMIT)
        })
    }

    /// Point the hotbar at the first slot holding `id`, when it is in the hotbar (middle click).
    pub fn select_item(&mut self, id: i16) {
        if let Some(slot @ 0..=8) = self.first_with(id) { self.selected = slot; }
    }

    /// Mouse wheel: up is positive and moves left.
    pub fn scroll(&mut self, delta: i32) { self.selected = (self.selected as i32 - delta.signum()).rem_euclid(9) as usize; }

    /// Put as much of `stack` as fits into one slot. Partial stacks fill first, in slot order.
    fn store_once(&mut self, stack: &mut ItemStack) {
        let Some(slot) = self.first_with_room(stack).or_else(|| self.first_empty()) else { return };
        let target = self.slots[slot].get_or_insert(ItemStack { count: 0, ..*stack });
        let moved = stack.count.min(target.max_stack() - target.count).min(SLOT_LIMIT - target.count);
        if moved == 0 { return; }
        stack.count -= moved;
        target.count += moved;
        self.pop[slot] = POP_TICKS;
    }

    /// Pick up `stack`. What does not fit stays in it. Returns true when anything was stored.
    pub fn add_stack(&mut self, stack: &mut ItemStack) -> bool {
        if stack.is_worn() {
            let Some(slot) = self.first_empty() else { return false };
            self.slots[slot] = Some(*stack);
            self.pop[slot] = POP_TICKS;
            stack.count = 0;
            return true;
        }
        let start = stack.count;
        loop {
            let before = stack.count;
            self.store_once(stack);
            if stack.count <= 0 || stack.count >= before { return stack.count < start; }
        }
    }

    /// Like [`Self::add_stack`], returning what did not fit.
    pub fn add(&mut self, mut stack: ItemStack) -> Option<ItemStack> {
        self.add_stack(&mut stack);
        (stack.count > 0).then_some(stack)
    }

    /// Use up one `id` from the first slot holding it (arrows).
    pub fn consume(&mut self, id: i16) -> bool {
        let Some(slot) = self.first_with(id) else { return false };
        let stack = self.slots[slot].as_mut().unwrap();
        stack.count -= 1;
        if stack.count <= 0 { self.slots[slot] = None; }
        true
    }

    /// Is there a stack equal in item, count and damage?
    pub fn contains(&self, stack: &ItemStack) -> bool {
        self.armor.iter().chain(&self.slots).flatten().any(|s| s == stack)
    }

    /// Armour points shown on the HUD, 0..=20. Worn armour protects less.
    pub fn armor_value(&self) -> i32 {
        let (mut points, mut left, mut full) = (0, 0, 0);
        for s in self.armor.iter().flatten() {
            if let Some(ItemKind::Armor { points: p, .. }) = def(s.id).map(|d| d.kind) {
                points += p;
                left += (s.max_damage() - s.damage) as i32;
                full += s.max_damage() as i32;
            }
        }
        if full == 0 { 0 } else { (points - 1) * left / full + 1 }
    }

    /// Wear every armour piece. Returns the item IDs that broke.
    pub fn damage_armor(&mut self, amount: i16) -> Vec<i16> {
        let mut broken = Vec::new();
        for slot in &mut self.armor {
            let Some(s) = slot else { continue };
            if !matches!(def(s.id).map(|d| d.kind), Some(ItemKind::Armor { .. })) { continue; }
            if s.wear(amount) { broken.push(s.id); }
            if s.count == 0 { *slot = None; }
        }
        broken
    }

    pub fn dig_speed(&self, block: u8) -> f32 { self.selected_stack().map_or(1.0, |s| dig_speed(s.id, block)) }

    /// Can the held item harvest a block whose material needs a tool?
    pub fn can_harvest(&self, block: u8) -> bool { self.selected_stack().is_some_and(|s| can_harvest(s.id, block)) }

    pub fn attack_damage(&self) -> i32 {
        self.selected_stack().and_then(|s| def(s.id)).map_or(1, |d| d.attack_damage())
    }

    /// Empty everything, in the order the items fall on death.
    pub fn take_all(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().chain(&mut self.armor).filter_map(Option::take).collect()
    }

    /// Advance the pop animations by one tick.
    pub fn tick(&mut self) {
        for (slot, pop) in self.pop.iter_mut().enumerate() {
            if self.slots[slot].is_some() { *pop = pop.saturating_sub(1); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_stacks_fill_before_empty_slots() {
        let mut inv = Inventory::new();
        inv.slots[5] = Some(ItemStack::new(3, 60, 0));
        assert_eq!(inv.add(ItemStack::new(3, 10, 0)), None);
        assert_eq!(inv.slots[5].unwrap().count, 64);
        assert_eq!(inv.slots[0].unwrap().count, 6);
    }

    #[test]
    fn leather_helmet_alone_gives_three_points() {
        let mut inv = Inventory::new();
        inv.armor[3] = Some(ItemStack::one(298));
        assert_eq!(inv.armor_value(), 3);
        assert!(inv.damage_armor(34).contains(&298));
        assert_eq!(inv.armor[3], None);
    }
}
