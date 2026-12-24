//! Row types and lookups for the measured tables.

use super::tables::{BLOCKS, ITEMS, KEY_NAMES};
use crate::entity_render::item::opaque_shift;
use std::sync::OnceLock;

/// Lists hold one entry when every damage value agrees, else one per damage value 0..16.
pub struct Item {
    pub id: i32,
    pub max_damage: i32,
    pub base: &'static str,
    pub icons: &'static [i32],
    pub colors: &'static [u32],
    pub names: &'static [&'static str],
}

pub struct Block {
    pub id: i32,
    pub render: i32,
    pub bounds: [f64; 6],
    /// Texture per face when the renderer ignores damage.
    pub plain: [i32; 6],
    pub faces: &'static [[i32; 6]],
    pub colors: &'static [u32],
}

pub struct Achievement {
    pub x: i32,
    pub y: i32,
    pub parent: i32,
    pub item: i32,
    pub damage: i32,
    pub special: bool,
}

fn pick<T: Copy>(list: &[T], damage: i32) -> T {
    match list.len() {
        1 => list[0],
        // The last entry is for any damage past 15.
        17 if !(0..16).contains(&damage) => list[16],
        _ => list[(damage & 15) as usize],
    }
}

impl Item {
    pub fn icon(&self, damage: i32) -> i32 {
        pick(self.icons, damage) + opaque_shift(self.id)
    }
    pub fn color(&self, damage: i32) -> u32 {
        pick(self.colors, damage)
    }
    /// Language key without the `.name` suffix.
    pub fn name_key(&self, damage: i32) -> &'static str {
        pick(self.names, damage)
    }
}

impl Block {
    pub fn face_textures(&self, damage: i32) -> [i32; 6] {
        // Beta tests for plain white before it drops the high bits, and lands on an unused tile here.
        if self.id == 35 && damage != 0 && damage & 15 == 0 {
            return [226; 6];
        }
        pick(self.faces, damage).map(|t| t + opaque_shift(self.id))
    }
    pub fn color(&self, damage: i32) -> u32 {
        pick(self.colors, damage)
    }
}

pub fn item(id: i32) -> Option<&'static Item> {
    static INDEX: OnceLock<Vec<u16>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let size = ITEMS.iter().map(|i| i.id).max().unwrap_or(0) as usize + 1;
        let mut v = vec![u16::MAX; size];
        for (n, i) in ITEMS.iter().enumerate() {
            v[i.id as usize] = n as u16;
        }
        v
    });
    index.get(usize::try_from(id).ok()?).and_then(|&n| ITEMS.get(n as usize))
}

pub fn block(id: i32) -> Option<&'static Block> {
    BLOCKS.iter().find(|b| b.id == id)
}

/// Name LWJGL gives a key code, as the controls screen shows it.
pub fn key_name(code: i32) -> &'static str {
    KEY_NAMES.iter().find(|k| k.0 == code).map_or("null", |k| k.1)
}

/// Language keys of the achievements, in table order.
pub const ACHIEVEMENT_NAMES: [&str; 16] = [
    "openInventory",
    "mineWood",
    "buildWorkBench",
    "buildPickaxe",
    "buildFurnace",
    "acquireIron",
    "buildHoe",
    "makeBread",
    "bakeCake",
    "buildBetterPickaxe",
    "cookFish",
    "onARail",
    "buildSword",
    "killEnemy",
    "killCow",
    "flyPig",
];

/// Statistic of an item: how often it was mined, crafted, used or broken. Some items share one.
pub fn item_stat(table: (&[i32], &[(i32, i32)]), base: i32, id: i32) -> Option<i32> {
    if table.0.contains(&id) {
        return Some(base + id);
    }
    table.1.iter().find(|a| a.0 == id).map(|a| a.1)
}
