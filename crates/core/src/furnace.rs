//! Smelting recipes, fuel values and the furnace itself.

use crate::container::Storage;
use crate::item::ItemStack;

/// What one item smelts into. The damage value of the input never matters.
pub fn smelt_result(id: i16) -> Option<ItemStack> {
    let (out, damage) = match id {
        4 => (1, 0),
        12 => (20, 0),
        14 => (266, 0),
        15 => (265, 0),
        17 => (263, 1),
        56 => (264, 0),
        81 => (351, 2),
        319 => (320, 0),
        337 => (336, 0),
        349 => (350, 0),
        _ => return None,
    };
    Some(ItemStack::new(out, 1, damage))
}

/// Ticks one item burns; 0 when it is no fuel.
pub fn fuel_ticks(id: i16) -> i32 {
    match id {
        // Every block made of wood.
        5 | 17 | 25 | 47 | 53 | 54 | 58 | 63 | 64 | 68 | 72 | 84 | 85 | 95 | 96 => 300,
        6 | 280 => 100,
        263 => 1600,
        327 => 20000,
        _ => 0,
    }
}

pub const COOK_TICKS: i32 = 200;
pub const INPUT: usize = 0;
pub const FUEL: usize = 1;
pub const OUTPUT: usize = 2;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Furnace {
    pub slots: [Option<ItemStack>; 3],
    /// Ticks of fire left.
    pub burn: i32,
    /// Ticks the current fuel item burns in total.
    pub burn_total: i32,
    pub cook: i32,
}

/// What a furnace tick means for the world.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FurnaceStep {
    /// The contents or the fire changed and need saving.
    pub changed: bool,
    /// The fire went on or out, so the block must be swapped.
    pub lit: Option<bool>,
}

impl Storage for Furnace {
    fn len(&self) -> usize { 3 }
    fn get(&self, slot: usize) -> Option<ItemStack> { self.slots[slot] }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) { self.slots[slot] = crate::container::capped(stack); }
}

impl Furnace {
    pub fn is_burning(&self) -> bool { self.burn > 0 }

    fn can_smelt(&self) -> bool {
        let Some(result) = self.slots[INPUT].and_then(|s| smelt_result(s.id)) else { return false };
        self.slots[OUTPUT].is_none_or(|out| out.same_item(&result) && out.count < out.max_stack())
    }

    fn smelt(&mut self) {
        let Some(result) = self.slots[INPUT].and_then(|s| smelt_result(s.id)) else { return };
        self.slots[OUTPUT].get_or_insert(ItemStack { count: 0, ..result }).count += 1;
        self.use_one(INPUT);
    }

    fn use_one(&mut self, slot: usize) {
        if let Some(s) = &mut self.slots[slot] {
            s.count -= 1;
            if s.count <= 0 { self.slots[slot] = None; }
        }
    }

    /// One game tick. On a network client (`remote`) only the fire counts down.
    pub fn step(&mut self, remote: bool) -> FurnaceStep {
        let was_burning = self.is_burning();
        self.burn -= was_burning as i32;
        if remote { return FurnaceStep::default(); }
        let mut step = FurnaceStep::default();
        if self.burn == 0 && self.can_smelt() {
            self.burn = self.slots[FUEL].map_or(0, |s| fuel_ticks(s.id));
            self.burn_total = self.burn;
            if self.is_burning() {
                step.changed = true;
                // A lava bucket goes as a whole; no empty bucket comes back.
                self.use_one(FUEL);
            }
        }
        if self.is_burning() && self.can_smelt() {
            self.cook += 1;
            if self.cook == COOK_TICKS {
                self.cook = 0;
                self.smelt();
                step.changed = true;
            }
        } else {
            self.cook = 0;
        }
        if was_burning != self.is_burning() {
            step.changed = true;
            step.lit = Some(self.is_burning());
        }
        step
    }

    /// Arrow length out of `pixels`.
    pub fn cook_scaled(&self, pixels: i32) -> i32 { self.cook * pixels / COOK_TICKS }

    /// Flame height out of `pixels`.
    pub fn burn_scaled(&mut self, pixels: i32) -> i32 {
        if self.burn_total == 0 { self.burn_total = COOK_TICKS; }
        self.burn * pixels / self.burn_total
    }

    /// Values a client window tracks: cook time, fire left, fire total.
    pub fn progress(&self) -> [i16; 3] { [self.cook as i16, self.burn as i16, self.burn_total as i16] }

    pub fn set_progress(&mut self, which: u8, value: i16) {
        match which {
            0 => self.cook = value as i32,
            1 => self.burn = value as i32,
            2 => self.burn_total = value as i32,
            _ => {}
        }
    }
}
