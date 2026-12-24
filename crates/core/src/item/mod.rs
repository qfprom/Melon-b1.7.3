// SWARM-STUB: copy of agent 9's module, trimmed to what the player needs. On merge take agent 9's version.
mod inventory;
mod registry;
mod stack;

pub use inventory::{Inventory, ARMOR_SLOTS, MAIN_SLOTS};
pub use registry::*;
pub use stack::ItemStack;
