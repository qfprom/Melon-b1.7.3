//! Old path of the item types; new code uses `crate::item`.

pub use crate::item::{Inventory, ItemStack};

// SWARM-STUB: agents 5 and 7 replace this with `EntityKind::Item`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemEntity {
    pub id: i32,
    pub x: f64, pub y: f64, pub z: f64,
    pub vx: f64, pub vy: f64, pub vz: f64,
    pub stack: ItemStack,
    pub age: u32,
}
