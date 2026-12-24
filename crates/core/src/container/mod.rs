// SWARM-STUB: the one trait `item::Inventory` needs from agent 9's module. On merge take agent 9's version.
use crate::item::ItemStack;

pub trait Storage {
    fn len(&self) -> usize;
    fn get(&self, slot: usize) -> Option<ItemStack>;
    fn set(&mut self, slot: usize, stack: Option<ItemStack>);
    fn mark_changed(&mut self) {}
}
