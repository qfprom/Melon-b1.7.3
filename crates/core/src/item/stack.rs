use super::registry::{def, ItemKind};

/// A pile of one item. Empty slots are `None`, but a stack can briefly hold zero while it is being moved.
#[derive(Debug, Clone, Copy, Default)]
pub struct ItemStack {
    pub id: i16,
    pub count: i8,
    /// Wear for tools and armour, colour or variant for blocks and dyes, map number for maps.
    pub damage: i16,
    /// Ticks left of the squash in the hotbar after the stack was picked up or grew. It goes where the stack goes,
    /// stands still outside the player's 36 slots, and is not part of what a stack is.
    pub pop: u8,
}

impl PartialEq for ItemStack {
    fn eq(&self, other: &Self) -> bool { (self.id, self.count, self.damage) == (other.id, other.count, other.damage) }
}
impl Eq for ItemStack {}

impl ItemStack {
    pub const fn new(id: i16, count: i8, damage: i16) -> Self { Self { id, count, damage, pop: 0 } }

    pub const fn one(id: i16) -> Self { Self::new(id, 1, 0) }

    pub fn is_empty(&self) -> bool { self.id == 0 || self.count <= 0 }

    pub fn max_stack(&self) -> i8 { def(self.id).map_or(64, |d| d.max_stack) }

    /// Uses before the item breaks; 0 for items that do not wear.
    pub fn max_damage(&self) -> i16 { def(self.id).map_or(0, |d| d.max_damage) }

    pub fn wears(&self) -> bool { self.max_damage() > 0 }

    pub fn is_worn(&self) -> bool { self.wears() && self.damage > 0 }

    pub fn has_subtypes(&self) -> bool { def(self.id).is_some_and(|d| d.subtypes) }

    pub fn is_stackable(&self) -> bool { self.max_stack() > 1 && !self.is_worn() }

    pub fn is_tool(&self) -> bool {
        matches!(def(self.id).map(|d| d.kind), Some(ItemKind::Tool(..) | ItemKind::Sword(_) | ItemKind::Hoe(_)))
    }

    /// Same item and same damage value; counts may differ.
    pub fn same_item(&self, other: &ItemStack) -> bool { self.id == other.id && self.damage == other.damage }

    /// Would `other` pile up on this stack? The damage value only matters for items with variants.
    pub fn merges_with(&self, other: &ItemStack) -> bool {
        self.id == other.id && (!self.has_subtypes() || self.damage == other.damage)
    }

    /// Take `n` off this stack. The count can reach zero or below; the owner clears the slot.
    pub fn split(&mut self, n: i8) -> ItemStack {
        self.count = self.count.saturating_sub(n);
        ItemStack { count: n, pop: 0, ..*self }
    }

    /// Take one item off and lose it. The owner clears the slot.
    pub fn use_one(&mut self) { self.split(1); }

    /// Wear the item by `amount`. Returns true when it broke: one item is gone and the wear restarts at 0.
    pub fn wear(&mut self, amount: i16) -> bool {
        if !self.wears() { return false; }
        self.damage = self.damage.saturating_add(amount);
        if self.damage <= self.max_damage() { return false; }
        self.count = self.count.saturating_sub(1).max(0);
        self.damage = 0;
        true
    }

    /// Translation key without the trailing ".name", such as "tile.cloth.red" or "item.charcoal".
    pub fn name_key(&self) -> String { super::registry::name_key(self.id, self.damage) }

    /// Tile index: in terrain.png for block items, in gui/items.png for the rest.
    pub fn icon(&self) -> i32 { super::registry::icon(self.id, self.damage) }
}
