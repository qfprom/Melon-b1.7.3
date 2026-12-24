//! Slot rules of every window. The server runs them for real and the client runs them to predict a click.
//!
//! A window is a plain list of slots plus the item on the cursor. The owner copies the slots in, runs a click and
//! copies them back.

use super::adapter::items;
use super::wire::WireItem;
use std::ops::Range;

pub type Slot = Option<WireItem>;

/// Click position that means outside of the window.
pub const OUTSIDE: i16 = -999;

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

    /// Slots in front of the 36 inventory slots.
    pub fn own_slots(self) -> usize {
        match self {
            WindowKind::Player => 9,
            WindowKind::Workbench => 10,
            WindowKind::Chest(rows) => rows as usize * 9,
            WindowKind::Furnace => 3,
            WindowKind::Dispenser => 9,
        }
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
        match slot.checked_sub(self.own_slots())? {
            i @ 0..=26 => Some(i + 9),
            i @ 27..=35 => Some(i - 27),
            _ => None,
        }
    }

    fn has_crafting(self) -> bool {
        !self.grid().is_empty()
    }

    fn is_output(self, slot: usize) -> bool {
        self.has_crafting() && slot == 0 || self == WindowKind::Furnace && slot == 2
    }

    /// Armor slot number, 0 for the helmet.
    fn armor(self, slot: usize) -> Option<usize> {
        (self == WindowKind::Player && (5..9).contains(&slot)).then(|| slot - 5)
    }

    fn accepts(self, slot: usize, item: &WireItem) -> bool {
        match self.armor(slot) {
            Some(piece) => items::armor_slot(item.id) == Some(piece),
            None => !self.is_output(slot),
        }
    }

    fn limit(self, slot: usize) -> i8 {
        if self.armor(slot).is_some() { 1 } else { 64 }
    }

    /// Where a shift-click on `slot` moves the stack, and whether it fills from the end.
    fn transfer_target(self, slot: usize) -> Option<(Range<usize>, bool)> {
        let own = self.own_slots();
        let (all, hotbar) = (own..own + 36, own + 27..own + 36);
        Some(match self {
            WindowKind::Dispenser => return None,
            WindowKind::Chest(_) => if slot < own { (all, true) } else { (0..own, false) },
            _ if self.is_output(slot) => (all, true),
            _ if slot < own => (all, false),
            _ if slot < hotbar.start => (hotbar, false),
            _ => (own..hotbar.start, false),
        })
    }
}

/// Same item for stacking. Damage counts only for items that come in kinds, such as wool.
fn same_kind(a: &WireItem, b: &WireItem) -> bool {
    a.id == b.id && (!items::has_kinds(a.id) || a.damage == b.damage)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub kind: WindowKind,
    pub slots: Vec<Slot>,
    pub cursor: Slot,
    /// Stacks thrown into the world by the last click.
    pub dropped: Vec<WireItem>,
}

impl Window {
    pub fn new(kind: WindowKind) -> Self {
        Self { kind, slots: vec![None; kind.len()], cursor: None, dropped: Vec::new() }
    }

    /// Work out the crafting result again. Needed after the grid changed from outside.
    pub fn update_result(&mut self) {
        if self.kind.has_crafting() {
            self.slots[0] = items::craft(&self.slots[self.kind.grid()]);
        }
    }

    fn set(&mut self, slot: usize, item: Slot) {
        self.slots[slot] = item.filter(|i| i.count != 0);
        if self.kind.grid().contains(&slot) {
            self.update_result();
        }
    }

    /// An output was taken: crafting uses up one item per grid slot.
    fn taken(&mut self, slot: usize) {
        if !(self.kind.has_crafting() && slot == 0) {
            return;
        }
        for cell in self.kind.grid() {
            let Some(item) = self.slots[cell] else { continue };
            self.slots[cell] = items::crafting_remainder(item.id)
                .or((item.count > 1).then(|| WireItem { count: item.count - 1, ..item }));
        }
        self.update_result();
    }

    /// Run a click. The return value is what the client sends along as proof: a copy of the clicked stack.
    pub fn click(&mut self, slot: i16, button: i8, shift: bool) -> Slot {
        self.dropped.clear();
        if button != 0 && button != 1 {
            return None;
        }
        if slot == OUTSIDE {
            let part = if button == 0 { i8::MAX } else { 1 };
            self.dropped.extend(items::split(&mut self.cursor, part));
            return None;
        }
        let slot = usize::try_from(slot).ok().filter(|&s| s < self.slots.len())?;
        if shift {
            return self.shift_click(slot);
        }
        let before = self.slots[slot];
        self.plain_click(slot, button == 0);
        before
    }

    fn shift_click(&mut self, slot: usize) -> Slot {
        let first = self.transfer(slot)?;
        // A stack that moved only in part gets another try. The answer stays that of the first one.
        let mut moved = first;
        while self.slots[slot].is_some_and(|rest| rest.count < moved.count) {
            match self.transfer(slot) {
                Some(again) => moved = again,
                None => break,
            }
        }
        Some(first)
    }

    fn transfer(&mut self, slot: usize) -> Slot {
        let before = self.slots[slot]?;
        let Some((target, from_end)) = self.kind.transfer_target(slot) else { return Some(before) };
        let rest = self.merge(before, target, from_end);
        self.set(slot, (rest > 0).then_some(WireItem { count: rest, ..before }));
        if rest == before.count && !matches!(self.kind, WindowKind::Chest(_)) {
            return None;
        }
        self.taken(slot);
        Some(before)
    }

    /// Spread a stack over a range: matching stacks first, then the first empty slot. Returns what is left.
    fn merge(&mut self, item: WireItem, target: Range<usize>, from_end: bool) -> i8 {
        let order: Vec<usize> = if from_end { target.rev().collect() } else { target.collect() };
        let max = items::max_stack(&item);
        let mut left = item.count;
        if max > 1 && !(items::max_damage(item.id) > 0 && item.damage > 0) {
            for &i in &order {
                let Some(stack) = self.slots[i].filter(|s| same_kind(s, &item) && s.count < max) else { continue };
                let n = left.min(max - stack.count);
                left -= n;
                self.set(i, Some(WireItem { count: stack.count + n, ..stack }));
                if left == 0 {
                    return 0;
                }
            }
        }
        if let Some(&free) = order.iter().find(|&&i| self.slots[i].is_none()) {
            self.set(free, Some(WireItem { count: left, ..item }));
            left = 0;
        }
        left
    }

    fn plain_click(&mut self, slot: usize, left: bool) {
        let limit = self.kind.limit(slot);
        match (self.slots[slot], self.cursor) {
            (None, None) => {}
            (None, Some(held)) => {
                if self.kind.accepts(slot, &held) {
                    let n = if left { held.count } else { 1 }.min(limit);
                    let part = items::split(&mut self.cursor, n);
                    self.set(slot, part);
                }
            }
            (Some(stack), None) => {
                // The crafting result only leaves as a whole.
                let whole = left || self.kind.has_crafting() && slot == 0;
                let n = if whole { stack.count } else { (stack.count + 1) / 2 };
                let mut rest = Some(stack);
                self.cursor = items::split(&mut rest, n);
                self.set(slot, rest);
                self.taken(slot);
            }
            (Some(stack), Some(held)) if self.kind.accepts(slot, &held) => {
                if !same_kind(&stack, &held) {
                    if held.count <= limit {
                        self.set(slot, Some(held));
                        self.cursor = Some(stack);
                    }
                    return;
                }
                let room = (limit - stack.count).min(items::max_stack(&held) - stack.count);
                let n = if left { held.count } else { 1 }.min(room);
                if n > 0 {
                    items::split(&mut self.cursor, n);
                    self.set(slot, Some(WireItem { count: stack.count + n, ..stack }));
                }
            }
            (Some(stack), Some(held)) => {
                // An output: add it to the cursor when all of it fits.
                let max = items::max_stack(&held);
                if same_kind(&stack, &held) && max > 1 && stack.count as i32 + held.count as i32 <= max as i32 {
                    self.cursor = Some(WireItem { count: held.count + stack.count, ..held });
                    self.set(slot, None);
                    self.taken(slot);
                }
            }
        }
    }

    /// Everything that falls out when the window closes: the cursor and the crafting grid.
    pub fn close(&mut self) -> Vec<WireItem> {
        let mut out: Vec<WireItem> = self.cursor.take().into_iter().collect();
        for cell in self.kind.grid() {
            out.extend(self.slots[cell].take());
        }
        self.update_result();
        out
    }
}
