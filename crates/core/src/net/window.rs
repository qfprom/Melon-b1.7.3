//! Windows as the client's packets show them: a plain list of slots plus the item on the cursor.
//!
//! The rules are those of [`Container`]. The owner copies the slots in, runs a click and copies them back.

use super::wire::WireItem;
use crate::container::{self, Container, ContainerHost, ContainerKind, SlotKind, Storage};
use crate::item::{Inventory, ItemStack};
use crate::stats::StatId;
use std::ops::Range;

pub type Slot = Option<WireItem>;

/// Click position that means outside of the window.
pub const OUTSIDE: i16 = container::OUTSIDE as i16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// Result, 2x2 grid, 4 armor slots, inventory. Always open as window 0.
    Player,
    /// Result, 3x3 grid, inventory.
    Workbench,
    /// 3 or 6 rows.
    Chest(u8),
    /// Input, fuel, output, inventory.
    Furnace,
    Dispenser,
}

impl WindowKind {
    /// Number in the open window packet.
    pub fn wire_id(self) -> i8 {
        match self {
            WindowKind::Chest(_) => 0,
            WindowKind::Workbench | WindowKind::Player => 1,
            WindowKind::Furnace => 2,
            WindowKind::Dispenser => 3,
        }
    }

    pub fn from_wire(kind: i8, slots: i8) -> Option<Self> {
        Some(match kind {
            0 => WindowKind::Chest((slots as u8 / 9).clamp(1, 14)),
            1 => WindowKind::Workbench,
            2 => WindowKind::Furnace,
            3 => WindowKind::Dispenser,
            _ => return None,
        })
    }

    fn container(self) -> ContainerKind {
        match self {
            WindowKind::Player => ContainerKind::Player,
            WindowKind::Workbench => ContainerKind::Workbench,
            WindowKind::Chest(rows) => ContainerKind::Chest { rows: rows as usize },
            WindowKind::Furnace => ContainerKind::Furnace,
            WindowKind::Dispenser => ContainerKind::Dispenser,
        }
    }

    /// Slots in front of the 36 inventory slots.
    pub fn own_slots(self) -> usize {
        Container::new(self.container()).own_slots()
    }

    pub fn len(self) -> usize {
        self.own_slots() + 36
    }

    pub fn is_empty(self) -> bool {
        false
    }

    /// Crafting input slots. Slot 0 holds the result.
    pub fn grid(self) -> Range<usize> {
        match self {
            WindowKind::Player => 1..5,
            WindowKind::Workbench => 1..10,
            _ => 0..0,
        }
    }

    /// Player inventory index (0 to 8 is the hotbar) behind a window slot.
    pub fn inventory_index(self, slot: usize) -> Option<usize> {
        match Container::new(self.container()).slot_kind(slot) {
            SlotKind::Player(i) if slot < self.len() => Some(i),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub kind: WindowKind,
    pub slots: Vec<Slot>,
    pub cursor: Slot,
    /// Stacks thrown into the world by the last click.
    pub dropped: Vec<WireItem>,
}

/// The slots of the block behind a window.
struct BlockSlots(Vec<Option<ItemStack>>);

impl Storage for BlockSlots {
    fn len(&self) -> usize { self.0.len() }
    fn get(&self, slot: usize) -> Option<ItemStack> { self.0[slot] }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) { self.0[slot] = stack; }
}

/// Only the thrown stacks matter here. The server counts statistics and numbers new maps.
struct Thrown(Vec<WireItem>);

impl ContainerHost for Thrown {
    fn drop_stack(&mut self, stack: ItemStack) { self.0.push(stack.into()); }
    fn add_stat(&mut self, _: StatId, _: i32) {}
    fn new_map(&mut self) -> i16 { 0 }
}

impl Window {
    pub fn new(kind: WindowKind) -> Self {
        Self { kind, slots: vec![None; kind.len()], cursor: None, dropped: Vec::new() }
    }

    /// Run something on the real container that holds these slots.
    fn with<R>(&mut self, f: impl FnOnce(&mut Container, &mut Inventory, &mut BlockSlots, &mut Thrown) -> R) -> R {
        let mut window = Container::new(self.kind.container());
        let mut inventory = Inventory::new();
        let mut block = BlockSlots(vec![None; self.kind.own_slots()]);
        let mut thrown = Thrown(Vec::new());
        for (slot, item) in self.slots.iter().enumerate() {
            let stack = item.map(ItemStack::from);
            // Straight into the grid: `put` would work out the recipe for every cell.
            match window.slot_kind(slot) {
                SlotKind::CraftGrid(i) => window.grid[i] = stack,
                _ => window.put(slot, stack, &mut inventory, &mut block),
            }
        }
        inventory.held = self.cursor.map(Into::into);
        let out = f(&mut window, &mut inventory, &mut block, &mut thrown);
        for (slot, item) in self.slots.iter_mut().enumerate() {
            *item = window.get(slot, &inventory, &block).map(Into::into);
        }
        self.cursor = inventory.held.map(Into::into);
        self.dropped = thrown.0;
        out
    }

    /// Work out the crafting result again. Needed after the grid changed from outside.
    pub fn update_result(&mut self) {
        if !self.kind.grid().is_empty() {
            self.with(|window, inventory, block, _| {
                let first = window.grid[0];
                window.put(1, first, inventory, block);
            });
        }
    }

    /// Run a click. The return value is what the client sends along as proof: a copy of the clicked stack.
    pub fn click(&mut self, slot: i16, button: i8, shift: bool) -> Slot {
        self.dropped.clear();
        if slot != OUTSIDE && !(0..self.slots.len() as i16).contains(&slot) {
            return None;
        }
        self.with(|window, inventory, block, thrown| {
            window.click(slot as i32, button as u8, shift, inventory, block, thrown).map(Into::into)
        })
    }
}
