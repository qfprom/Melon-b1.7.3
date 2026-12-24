//! Tile entities, item stacks and the player's inventory in the save format.

use super::{Chest, Dispenser, MobSpawner, Piston, Sign, TileEntity, LINE_CHARS};
use crate::container::Storage;
use crate::furnace::{fuel_ticks, Furnace, FUEL};
use crate::item::{def, Inventory, ItemStack, MAIN_SLOTS};
use crate::nbt::NbtTag;

use crate::nbt::Compound;

fn compound<const N: usize>(tags: [(&str, NbtTag); N]) -> Compound {
    let mut out = Compound::new();
    for (name, tag) in tags { out.insert(name.into(), tag); }
    out
}

// Missing values read as zero, like the game's own reader.
fn int(tag: &Compound, key: &str) -> i32 {
    match tag.get(key) {
        Some(NbtTag::Byte(v)) => *v as i32,
        Some(NbtTag::Short(v)) => *v as i32,
        Some(NbtTag::Int(v)) => *v,
        _ => 0,
    }
}
fn float(tag: &Compound, key: &str) -> f32 { if let Some(NbtTag::Float(v)) = tag.get(key) { *v } else { 0.0 } }
fn text(tag: &Compound, key: &str) -> String { if let Some(NbtTag::String(v)) = tag.get(key) { v.clone() } else { String::new() } }

impl ItemStack {
    pub fn to_nbt(&self) -> Compound {
        compound([
            ("id", NbtTag::Short(self.id)),
            ("Count", NbtTag::Byte(self.count)),
            ("Damage", NbtTag::Short(self.damage)),
        ])
    }
    pub fn from_nbt(tag: &Compound) -> Self {
        Self::new(int(tag, "id") as i16, int(tag, "Count") as i8, int(tag, "Damage") as i16)
    }
}

fn slot_tag(slot: usize, stack: ItemStack) -> NbtTag {
    let mut tag = stack.to_nbt();
    tag.insert("Slot".into(), NbtTag::Byte(slot as i8));
    NbtTag::Compound(tag)
}

fn list(items: Vec<NbtTag>) -> NbtTag {
    // The game writes an empty list with element type 1.
    NbtTag::List { element_type: if items.is_empty() { 1 } else { 10 }, items }
}

/// A list of filled slots, as saved in chests, furnaces and dispensers.
pub fn items_to_nbt(storage: &dyn Storage) -> NbtTag {
    list((0..storage.len()).filter_map(|i| storage.get(i).map(|s| slot_tag(i, s))).collect())
}

fn read_slots(tag: Option<&NbtTag>, mut put: impl FnMut(usize, ItemStack)) {
    let Some(NbtTag::List { items, .. }) = tag else { return };
    for item in items.iter().filter_map(NbtTag::as_compound) { put((int(item, "Slot") & 255) as usize, ItemStack::from_nbt(item)); }
}

/// Fill a storage from a saved list. Slots out of range are dropped.
pub fn items_from_nbt(storage: &mut dyn Storage, tag: Option<&NbtTag>) {
    let len = storage.len();
    read_slots(tag, |slot, stack| if slot < len { storage.set(slot, Some(stack)) });
}

const ARMOR_BASE: usize = 100;

impl Inventory {
    pub fn to_nbt(&self) -> NbtTag {
        let armor = self.armor.iter().enumerate().map(|(i, s)| (i + ARMOR_BASE, s));
        list(self.slots.iter().enumerate().chain(armor).filter_map(|(i, s)| s.map(|s| slot_tag(i, s))).collect())
    }

    pub fn from_nbt(tag: Option<&NbtTag>) -> Self {
        let mut inv = Self::new();
        // Unlike block storages, the player drops items the game does not know.
        read_slots(tag, |slot, stack| match slot {
            _ if def(stack.id).is_none() => {}
            0..MAIN_SLOTS => inv.slots[slot] = Some(stack),
            ARMOR_BASE..=103 => inv.armor[slot - ARMOR_BASE] = Some(stack),
            _ => {}
        });
        inv
    }
}

impl TileEntity {
    /// Name in the save format.
    pub fn id(&self) -> &'static str {
        match self {
            Self::Furnace(_) => "Furnace",
            Self::Chest(_) => "Chest",
            Self::Dispenser(_) => "Trap",
            Self::Sign(_) => "Sign",
            Self::MobSpawner(_) => "MobSpawner",
            Self::Jukebox { .. } => "RecordPlayer",
            Self::Note { .. } => "Music",
            Self::Piston(_) => "Piston",
        }
    }

    pub fn to_nbt(&self, x: i32, y: i32, z: i32) -> NbtTag {
        let mut tag = compound([
            ("id", NbtTag::String(self.id().into())),
            ("x", NbtTag::Int(x)),
            ("y", NbtTag::Int(y)),
            ("z", NbtTag::Int(z)),
        ]);
        let mut put = |key: &str, value: NbtTag| { tag.insert(key.into(), value); };
        match self {
            Self::Furnace(f) => {
                put("BurnTime", NbtTag::Short(f.burn as i16));
                put("CookTime", NbtTag::Short(f.cook as i16));
                put("Items", items_to_nbt(f));
            }
            Self::Chest(c) => put("Items", items_to_nbt(c)),
            Self::Dispenser(d) => put("Items", items_to_nbt(d)),
            Self::Sign(s) => for (i, line) in s.lines.iter().enumerate() { put(&format!("Text{}", i + 1), NbtTag::String(line.clone())); },
            Self::MobSpawner(s) => {
                put("EntityId", NbtTag::String(s.mob.clone()));
                put("Delay", NbtTag::Short(s.delay as i16));
            }
            Self::Jukebox { record } => if *record > 0 { put("Record", NbtTag::Int(*record)) },
            Self::Note { note, .. } => put("note", NbtTag::Byte(*note as i8)),
            Self::Piston(p) => {
                put("blockId", NbtTag::Int(p.block as i32));
                put("blockData", NbtTag::Int(p.meta as i32));
                put("facing", NbtTag::Int(p.facing as i32));
                put("progress", NbtTag::Float(p.last_progress));
                put("extending", NbtTag::Byte(p.extending as i8));
            }
        }
        NbtTag::Compound(tag)
    }

    /// Position and tile entity, or `None` for an unknown ID, which the game skips too.
    pub fn from_nbt(tag: &NbtTag) -> Option<((i32, i32, i32), Self)> {
        let tag = tag.as_compound()?;
        let entity = match text(tag, "id").as_str() {
            "Furnace" => {
                let mut f = Furnace { burn: int(tag, "BurnTime"), cook: int(tag, "CookTime"), ..Default::default() };
                items_from_nbt(&mut f, tag.get("Items"));
                f.burn_total = f.slots[FUEL].map_or(0, |s| fuel_ticks(s.id));
                Self::Furnace(f)
            }
            "Chest" => {
                let mut c = Chest::default();
                items_from_nbt(&mut c, tag.get("Items"));
                Self::Chest(c)
            }
            "Trap" => {
                let mut d = Dispenser::default();
                items_from_nbt(&mut d, tag.get("Items"));
                Self::Dispenser(d)
            }
            "Sign" => Self::Sign(Sign {
                lines: std::array::from_fn(|i| text(tag, &format!("Text{}", i + 1)).chars().take(LINE_CHARS).collect()),
                editing: None,
                editable: false,
            }),
            "MobSpawner" => Self::MobSpawner(MobSpawner { mob: text(tag, "EntityId"), delay: int(tag, "Delay"), ..Default::default() }),
            "RecordPlayer" => Self::Jukebox { record: int(tag, "Record") },
            "Music" => Self::Note { note: int(tag, "note").clamp(0, 24) as u8, powered: false },
            "Piston" => {
                let progress = float(tag, "progress");
                Self::Piston(Piston {
                    block: int(tag, "blockId") as u8,
                    meta: int(tag, "blockData") as u8,
                    facing: int(tag, "facing") as u8,
                    extending: int(tag, "extending") != 0,
                    is_base: false,
                    progress,
                    last_progress: progress,
                })
            }
            _ => return None,
        };
        Some(((int(tag, "x"), int(tag, "y"), int(tag, "z")), entity))
    }
}
