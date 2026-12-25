//! The windows a player clicks in: slot layout, click rules and shift-click routes.
//!
//! A [`Container`] owns only what the window itself holds (the crafting grid and its result). The player's
//! inventory and the block's storage are passed in, so the same code runs on the client, the server and in tests.

mod storage;

pub use storage::{capped, DoubleChest, NoStorage, Storage};

use crate::crafting::craft;
use crate::furnace::{Furnace, OUTPUT};
use crate::item::{def, Inventory, ItemKind, ItemStack};
use crate::stats::{self, StatId};

/// Slot number the client sends for a click outside the window.
pub const OUTSIDE: i32 = -999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    /// The player's own window: armour and the 2x2 grid.
    Player,
    Workbench,
    /// 3 rows for a chest, 6 for a double chest.
    Chest { rows: usize },
    Furnace,
    Dispenser,
}

/// Where a window slot keeps its stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    CraftResult,
    CraftGrid(usize),
    /// Armour type 0 helmet to 3 boots.
    Armor(usize),
    /// Slot of the block's storage.
    Block(usize),
    FurnaceResult,
    /// Slot of the player's inventory.
    Player(usize),
}

/// Where a stack taken out of a result slot was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeIn { Grid, Furnace }

/// What a click does outside the window.
pub trait ContainerHost {
    /// The player throws this stack into the world.
    fn drop_stack(&mut self, stack: ItemStack);
    fn add_stat(&mut self, stat: StatId, amount: i32);
    /// A map was crafted here: register it and return its number.
    fn new_map(&mut self) -> i16;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub kind: ContainerKind,
    pub grid: Vec<Option<ItemStack>>,
    pub result: Option<ItemStack>,
    /// Number of the last click, matched by the server's confirm packet.
    pub transaction: i16,
    sent: Vec<Option<ItemStack>>,
    sent_progress: [i16; 3],
}

/// Everything one click can touch.
struct Click<'a> {
    window: &'a mut Container,
    inv: &'a mut Inventory,
    block: &'a mut dyn Storage,
    host: &'a mut dyn ContainerHost,
}

impl Container {
    pub fn new(kind: ContainerKind) -> Self {
        let grid = match kind { ContainerKind::Player => 4, ContainerKind::Workbench => 9, _ => 0 };
        Self { kind, grid: vec![None; grid], result: None, transaction: 0, sent: Vec::new(), sent_progress: [0; 3] }
    }

    fn grid_width(&self) -> usize { if self.kind == ContainerKind::Player { 2 } else { 3 } }

    /// Slots before the player's 27 main slots.
    pub fn own_slots(&self) -> usize {
        match self.kind {
            ContainerKind::Player => 9,
            ContainerKind::Workbench => 10,
            ContainerKind::Chest { rows } => rows * 9,
            ContainerKind::Furnace => 3,
            ContainerKind::Dispenser => 9,
        }
    }

    pub fn slot_count(&self) -> usize { self.own_slots() + 36 }

    pub fn slot_kind(&self, slot: usize) -> SlotKind {
        let own = self.own_slots();
        if slot >= own { return SlotKind::Player((slot - own + 9) % 36); }
        match (self.kind, slot) {
            (ContainerKind::Player | ContainerKind::Workbench, 0) => SlotKind::CraftResult,
            (ContainerKind::Player, 5..) => SlotKind::Armor(slot - 5),
            (ContainerKind::Player | ContainerKind::Workbench, _) => SlotKind::CraftGrid(slot - 1),
            (ContainerKind::Furnace, OUTPUT) => SlotKind::FurnaceResult,
            _ => SlotKind::Block(slot),
        }
    }

    /// Top left corner of the slot inside the window texture.
    pub fn slot_pos(&self, slot: usize) -> (i32, i32) {
        let cell = |i: usize, columns: usize, x: i32, y: i32| (x + (i % columns) as i32 * 18, y + (i / columns) as i32 * 18);
        let main_top = match self.kind { ContainerKind::Chest { rows } => 103 + (rows as i32 - 4) * 18, _ => 84 };
        match self.slot_kind(slot) {
            SlotKind::CraftResult if self.kind == ContainerKind::Player => (144, 36),
            SlotKind::CraftResult => (124, 35),
            SlotKind::CraftGrid(i) if self.kind == ContainerKind::Player => cell(i, 2, 88, 26),
            SlotKind::CraftGrid(i) => cell(i, 3, 30, 17),
            SlotKind::Armor(i) => (8, 8 + i as i32 * 18),
            SlotKind::FurnaceResult => (116, 35),
            SlotKind::Block(i) => match self.kind {
                ContainerKind::Furnace => (56, 17 + i as i32 * 36),
                ContainerKind::Dispenser => cell(i, 3, 62, 17),
                _ => cell(i, 9, 8, 18),
            },
            SlotKind::Player(i @ 0..=8) => (8 + i as i32 * 18, main_top + 58),
            SlotKind::Player(i) => cell(i - 9, 9, 8, main_top),
        }
    }

    pub fn get(&self, slot: usize, inv: &Inventory, block: &dyn Storage) -> Option<ItemStack> {
        match self.slot_kind(slot) {
            SlotKind::CraftResult => self.result,
            SlotKind::CraftGrid(i) => self.grid[i],
            SlotKind::Armor(i) => inv.armor[3 - i],
            SlotKind::Block(i) => block.get(i),
            SlotKind::FurnaceResult => block.get(OUTPUT),
            SlotKind::Player(i) => inv.slots[i],
        }
    }

    /// Store a stack directly, as a server update does.
    pub fn put(&mut self, slot: usize, stack: Option<ItemStack>, inv: &mut Inventory, block: &mut dyn Storage) {
        match self.slot_kind(slot) {
            SlotKind::CraftResult => self.result = stack,
            SlotKind::CraftGrid(i) => {
                self.grid[i] = stack;
                self.update_result();
            }
            SlotKind::Armor(i) => { inv.armor[3 - i] = stack; inv.changed = true; }
            SlotKind::Block(i) => { block.set(i, stack); block.mark_changed(); }
            SlotKind::FurnaceResult => { block.set(OUTPUT, stack); block.mark_changed(); }
            SlotKind::Player(i) => { inv.slots[i] = stack; inv.changed = true; }
        }
    }

    fn update_result(&mut self) { self.result = craft(&self.grid, self.grid_width()); }

    /// Click a slot with mouse button 0 or 1. Returns what the slot held, which the client sends along.
    pub fn click(
        &mut self, slot: i32, button: u8, shift: bool, inv: &mut Inventory, block: &mut dyn Storage, host: &mut dyn ContainerHost,
    ) -> Option<ItemStack> {
        if button > 1 { return None; }
        let mut click = Click { window: self, inv, block, host };
        match (slot, shift) {
            (OUTSIDE, _) => { click.outside(button); None }
            (_, true) => click.shift(slot as usize),
            (_, false) => click.normal(slot as usize, button),
        }
    }

    /// The player closes the window: the cursor stack and the crafting grid fall out.
    pub fn close(&mut self, inv: &mut Inventory, host: &mut dyn ContainerHost) {
        for stack in inv.held.take().into_iter().chain(self.grid.iter_mut().filter_map(Option::take)) { host.drop_stack(stack); }
        self.result = None;
    }

    /// Slots that differ from the last call, for the server to send. The first call returns every filled slot.
    pub fn changed_slots(&mut self, inv: &Inventory, block: &dyn Storage) -> Vec<(usize, Option<ItemStack>)> {
        let now: Vec<_> = (0..self.slot_count()).map(|i| self.get(i, inv, block)).collect();
        self.sent.resize(now.len(), None);
        let changed = now.iter().zip(&self.sent).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, _))| (i, *a)).collect();
        self.sent = now;
        changed
    }

    /// Furnace gauges (cook, fire, fire total) that differ from the last call.
    pub fn changed_progress(&mut self, furnace: &Furnace) -> Vec<(u8, i16)> {
        let now = furnace.progress();
        let changed = (0..3).filter(|&i| now[i] != self.sent_progress[i]).map(|i| (i as u8, now[i])).collect();
        self.sent_progress = now;
        changed
    }

    pub fn next_transaction(&mut self) -> i16 {
        self.transaction = self.transaction.wrapping_add(1);
        self.transaction
    }
}

impl Click<'_> {
    fn get(&self, slot: usize) -> Option<ItemStack> { self.window.get(slot, self.inv, self.block) }

    fn put(&mut self, slot: usize, stack: Option<ItemStack>) { self.window.put(slot, stack, self.inv, self.block); }

    fn limit(&self, slot: usize) -> i8 { if matches!(self.window.slot_kind(slot), SlotKind::Armor(_)) { 1 } else { 64 } }

    fn accepts(&self, slot: usize, stack: &ItemStack) -> bool {
        match self.window.slot_kind(slot) {
            SlotKind::CraftResult | SlotKind::FurnaceResult => false,
            // A pumpkin is the one block that can be worn.
            SlotKind::Armor(place) => match def(stack.id).map(|d| d.kind) {
                Some(ItemKind::Armor { slot, .. }) => slot as usize == place,
                _ => stack.id == 86 && place == 0,
            },
            _ => true,
        }
    }

    /// Take `n` items out of a slot. The crafting result always comes out whole.
    fn take(&mut self, slot: usize, n: i8) -> Option<ItemStack> {
        let mut stack = self.get(slot)?;
        if stack.count <= n || self.window.slot_kind(slot) == SlotKind::CraftResult {
            self.put(slot, None);
            return Some(stack);
        }
        let taken = stack.split(n);
        self.put(slot, (stack.count != 0).then_some(stack));
        Some(taken)
    }

    /// Statistics and achievements for a finished stack. After a shift-click its count is what did not fit, often 0.
    fn took_result(&mut self, stack: &mut ItemStack, made_in: MadeIn) {
        if let Some(stat) = stats::crafted(stack.id) { self.host.add_stat(stat, stack.count as i32); }
        if def(stack.id).is_some_and(|d| d.kind == ItemKind::Map) { stack.damage = self.host.new_map(); }
        if let Some(goal) = stats::achievement_for(stack.id, made_in) { self.host.add_stat(goal, 1); }
    }

    /// Follow-up of taking items from a slot. Only the result slots do anything.
    fn picked_up(&mut self, slot: usize, stack: &mut ItemStack) {
        match self.window.slot_kind(slot) {
            SlotKind::FurnaceResult => self.took_result(stack, MadeIn::Furnace),
            SlotKind::CraftResult => {
                self.took_result(stack, MadeIn::Grid);
                for cell in &mut self.window.grid {
                    let Some(used) = cell else { continue };
                    let left_over = def(used.id).and_then(|d| d.container);
                    used.use_one();
                    if used.count <= 0 { *cell = None; }
                    if let Some(id) = left_over { *cell = Some(ItemStack::one(id)); }
                }
                self.window.update_result();
            }
            _ => {}
        }
    }

    fn outside(&mut self, button: u8) {
        let Some(mut held) = self.inv.held else { return };
        let dropped = if button == 0 { std::mem::take(&mut held) } else { held.split(1) };
        self.host.drop_stack(dropped);
        self.inv.held = (held.count != 0).then_some(held);
    }

    fn normal(&mut self, slot: usize, button: u8) -> Option<ItemStack> {
        let before = self.get(slot);
        match (before, self.inv.held) {
            (None, None) => {}
            (None, Some(mut held)) => {
                if !self.accepts(slot, &held) { return before; }
                let n = if button == 0 { held.count } else { 1 }.min(self.limit(slot));
                let placed = held.split(n);
                self.put(slot, Some(placed));
                self.inv.held = (held.count != 0).then_some(held);
            }
            (Some(stack), None) => {
                let n = if button == 0 { stack.count } else { ((stack.count as i32 + 1) / 2) as i8 };
                let mut taken = self.take(slot, n);
                if let Some(taken) = &mut taken { self.picked_up(slot, taken); }
                self.inv.held = taken;
            }
            (Some(mut stack), Some(mut held)) if self.accepts(slot, &held) => {
                if !stack.merges_with(&held) {
                    if held.count <= self.limit(slot) {
                        self.put(slot, Some(held));
                        self.inv.held = Some(stack);
                    }
                    return before;
                }
                let wanted = if button == 0 { held.count } else { 1 };
                let room = self.limit(slot).min(held.max_stack()) as i32 - stack.count as i32;
                // A slot over its limit, from an edited save, hands the surplus to the cursor, as far as it can count.
                let n = (wanted as i32).min(room).max(held.count as i32 - i8::MAX as i32) as i8;
                held.split(n);
                stack.count += n;
                self.put(slot, Some(stack));
                self.inv.held = (held.count != 0).then_some(held);
            }
            // Result slots: pile the whole result onto the cursor stack, or do nothing.
            (Some(stack), Some(mut held)) => {
                let fits = stack.count > 0 && stack.count as i32 + held.count as i32 <= held.max_stack() as i32;
                if !stack.merges_with(&held) || held.max_stack() <= 1 || !fits { return before; }
                held.count += stack.count;
                self.put(slot, None);
                self.picked_up(slot, &mut held);
                self.inv.held = Some(held);
            }
        }
        before
    }

    fn shift(&mut self, slot: usize) -> Option<ItemStack> {
        let first = self.transfer(slot)?;
        let mut moved = first;
        // Go again while the slot holds less than it did, as after a partial move.
        while self.get(slot).is_some_and(|left| left.count < moved.count) {
            let Some(next) = self.transfer(slot) else { break };
            moved = next;
        }
        Some(first)
    }

    /// Slot range (and direction) that a shift-click moves a stack into.
    fn route(&self, slot: usize) -> (usize, usize, bool) {
        let own = self.window.own_slots();
        let (hotbar, end) = (own + 27, own + 36);
        let result = matches!(self.window.slot_kind(slot), SlotKind::CraftResult | SlotKind::FurnaceResult);
        match self.window.kind {
            ContainerKind::Chest { .. } if slot < own => (own, end, true),
            ContainerKind::Chest { .. } => (0, own, false),
            _ if slot < own => (own, end, result),
            _ if slot < hotbar => (hotbar, end, false),
            _ => (own, hotbar, false),
        }
    }

    /// Move the slot's stack along its route. Returns what the slot held, or `None` when nothing could move.
    fn transfer(&mut self, slot: usize) -> Option<ItemStack> {
        let before = self.get(slot)?;
        // The dispenser window has no route: the click changes nothing.
        if self.window.kind == ContainerKind::Dispenser { return Some(before); }
        let mut stack = before;
        let (start, end, reverse) = self.route(slot);
        self.merge(&mut stack, start, end, reverse);
        self.put(slot, (stack.count != 0).then_some(stack));
        if !matches!(self.window.kind, ContainerKind::Chest { .. }) {
            if stack.count == before.count { return None; }
            self.picked_up(slot, &mut stack);
        }
        Some(before)
    }

    /// Spread a stack over slots `start..end`: partial stacks first, then the first empty slot.
    fn merge(&mut self, stack: &mut ItemStack, start: usize, end: usize, reverse: bool) {
        let order: Vec<usize> = if reverse { (start..end).rev().collect() } else { (start..end).collect() };
        if stack.is_stackable() {
            for &slot in &order {
                if stack.count <= 0 { break; }
                let Some(mut there) = self.get(slot).filter(|s| s.merges_with(stack)) else { continue };
                let n = (stack.count as i32).min(stack.max_stack() as i32 - there.count as i32) as i8;
                if n <= 0 { continue; }
                stack.count -= n;
                there.count += n;
                self.put(slot, Some(there));
            }
        }
        if stack.count <= 0 { return; }
        if let Some(&slot) = order.iter().find(|&&slot| self.get(slot).is_none()) {
            self.put(slot, Some(ItemStack { pop: 0, ..*stack }));
            stack.count = 0;
        }
    }
}
