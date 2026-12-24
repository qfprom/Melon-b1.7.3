use crate::item::ItemStack;

/// A row of item slots: a chest, a furnace, a player.
#[allow(clippy::len_without_is_empty)]
pub trait Storage {
    fn len(&self) -> usize;
    fn get(&self, slot: usize) -> Option<ItemStack>;
    fn set(&mut self, slot: usize, stack: Option<ItemStack>);
    /// The contents changed and need saving.
    fn mark_changed(&mut self) {}

    /// Take up to `n` items out of a slot.
    fn take(&mut self, slot: usize, n: i8) -> Option<ItemStack> {
        let mut stack = self.get(slot)?;
        let taken = if stack.count <= n { std::mem::take(&mut stack) } else { stack.split(n) };
        self.set(slot, (stack.count != 0).then_some(stack));
        self.mark_changed();
        Some(taken)
    }
}

/// Inventories of blocks hold at most 64 of anything per slot.
pub fn capped(stack: Option<ItemStack>) -> Option<ItemStack> {
    stack.map(|s| ItemStack { count: s.count.min(64), ..s })
}

/// Stand-in for windows without a block storage.
pub struct NoStorage;

impl Storage for NoStorage {
    fn len(&self) -> usize { 0 }
    fn get(&self, _slot: usize) -> Option<ItemStack> { None }
    fn set(&mut self, _slot: usize, _stack: Option<ItemStack>) {}
}

/// Two chests side by side as one: the first half is the one with the lower coordinate.
pub struct DoubleChest<'a>(pub &'a mut dyn Storage, pub &'a mut dyn Storage);

impl Storage for DoubleChest<'_> {
    fn len(&self) -> usize { self.0.len() + self.1.len() }
    fn get(&self, slot: usize) -> Option<ItemStack> {
        let first = self.0.len();
        if slot < first { self.0.get(slot) } else { self.1.get(slot - first) }
    }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) {
        let first = self.0.len();
        if slot < first { self.0.set(slot, stack) } else { self.1.set(slot - first, stack) }
    }
    fn mark_changed(&mut self) { self.0.mark_changed(); self.1.mark_changed(); }
}
