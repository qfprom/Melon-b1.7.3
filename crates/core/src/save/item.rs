//! Item stacks and slot lists in NBT.

use crate::nbt::{Compound, NbtTag};
use crate::{MelonError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemRecord {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
}

impl ItemRecord {
    pub fn new(id: i16, count: i8, damage: i16) -> Self { Self { id, count, damage } }

    pub fn from_nbt(c: &Compound) -> Result<Self> {
        Ok(Self { id: c.short("id")?, count: c.byte("Count")?, damage: c.short("Damage")? })
    }
    pub fn write(&self, c: &mut Compound) {
        c.put("id", self.id);
        c.put("Count", self.count);
        c.put("Damage", self.damage);
    }
}

/// Reads a list of `{Slot, id, Count, Damage}`. `Slot` is a byte read as 0..255. Slots past
/// `size` are dropped; a repeated slot keeps the last stack.
pub fn read_slots(list: &[NbtTag], size: usize) -> Result<Vec<Option<ItemRecord>>> {
    let mut slots = vec![None; size];
    for tag in list {
        let c = expect_compound(tag)?;
        let slot = c.byte("Slot")? as u8 as usize;
        if slot < size { slots[slot] = Some(ItemRecord::from_nbt(c)?); }
    }
    Ok(slots)
}

/// Writes the filled slots, numbered from `first_slot`.
pub fn write_slots(slots: &[Option<ItemRecord>], first_slot: usize, out: &mut Vec<NbtTag>) {
    for (i, item) in slots.iter().enumerate() {
        let Some(item) = item else { continue };
        let mut c = Compound::new();
        c.put("Slot", (first_slot + i) as u8 as i8);
        item.write(&mut c);
        out.push(c.into());
    }
}

pub fn expect_compound(tag: &NbtTag) -> Result<&Compound> {
    tag.as_compound().ok_or_else(|| MelonError::Parse(format!("list holds tag type {}, wanted a compound", tag.type_id())))
}

/// Items of Beta 1.7.3: blocks 1..=96 and the items from 256 up. Inventories drop all others.
pub fn is_known_item(id: i16) -> bool { matches!(id, 1..=96 | 256..=359 | 2256 | 2257) }
