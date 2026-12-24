//! Tile entities in chunk NBT. Every type the game registers is here, with its exact field types.

use super::item::{read_slots, write_slots, ItemRecord};
use crate::nbt::Compound;
use crate::Result;

type Slots = Vec<Option<ItemRecord>>;

pub const FURNACE_SLOTS: usize = 3;
pub const CHEST_SLOTS: usize = 27;
pub const DISPENSER_SLOTS: usize = 9;
const SIGN_LINE_MAX: usize = 15;

#[derive(Debug, Clone, PartialEq)]
pub struct TileEntityRecord {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub data: TileEntityData,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TileEntityData {
    /// `id` "Furnace".
    Furnace { items: Slots, burn_time: i16, cook_time: i16 },
    /// `id` "Chest".
    Chest { items: Slots },
    /// `id` "RecordPlayer" (jukebox). `record` is an item id, 0 when empty.
    Jukebox { record: i32 },
    /// `id` "Trap" (dispenser).
    Dispenser { items: Slots },
    /// `id` "Sign".
    Sign { lines: [String; 4] },
    /// `id` "MobSpawner".
    MobSpawner { entity_id: String, delay: i16 },
    /// `id` "Music" (note block).
    NoteBlock { note: i8 },
    /// `id` "Piston" (a block being moved). The game saves the progress of the previous tick.
    Piston { block_id: i32, block_data: i32, facing: i32, progress: f32, extending: bool },
}

impl TileEntityData {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Furnace { .. } => "Furnace",
            Self::Chest { .. } => "Chest",
            Self::Jukebox { .. } => "RecordPlayer",
            Self::Dispenser { .. } => "Trap",
            Self::Sign { .. } => "Sign",
            Self::MobSpawner { .. } => "MobSpawner",
            Self::NoteBlock { .. } => "Music",
            Self::Piston { .. } => "Piston",
        }
    }

    /// True when `block` is the kind of block this belongs to. The game drops other tile entities.
    pub fn belongs_to(&self, block: u8) -> bool {
        match self {
            Self::Furnace { .. } => matches!(block, 61 | 62),
            Self::Chest { .. } => block == 54,
            Self::Jukebox { .. } => block == 84,
            Self::Dispenser { .. } => block == 23,
            Self::Sign { .. } => matches!(block, 63 | 68),
            Self::MobSpawner { .. } => block == 52,
            Self::NoteBlock { .. } => block == 25,
            Self::Piston { .. } => block == 36,
        }
    }
}

impl TileEntityRecord {
    /// `None` for an id the game does not know: it skips those.
    pub fn from_nbt(c: &Compound) -> Result<Option<Self>> {
        let data = match c.string("id")? {
            "Furnace" => {
                // The furnace alone reads `Slot` as signed. With 3 slots the result is the same.
                let items = read_slots(c.list("Items")?, FURNACE_SLOTS)?;
                TileEntityData::Furnace { items, burn_time: c.short("BurnTime")?, cook_time: c.short("CookTime")? }
            }
            "Chest" => TileEntityData::Chest { items: read_slots(c.list("Items")?, CHEST_SLOTS)? },
            "RecordPlayer" => TileEntityData::Jukebox { record: c.int("Record")? },
            "Trap" => TileEntityData::Dispenser { items: read_slots(c.list("Items")?, DISPENSER_SLOTS)? },
            "Sign" => {
                let line = |key| -> Result<String> { Ok(first_chars(c.string(key)?, SIGN_LINE_MAX)) };
                TileEntityData::Sign { lines: [line("Text1")?, line("Text2")?, line("Text3")?, line("Text4")?] }
            }
            "MobSpawner" => TileEntityData::MobSpawner { entity_id: c.string("EntityId")?.to_string(), delay: c.short("Delay")? },
            "Music" => TileEntityData::NoteBlock { note: c.byte("note")?.clamp(0, 24) },
            "Piston" => TileEntityData::Piston {
                block_id: c.int("blockId")?,
                block_data: c.int("blockData")?,
                facing: c.int("facing")?,
                progress: c.float("progress")?,
                extending: c.bool("extending")?,
            },
            _ => return Ok(None),
        };
        Ok(Some(Self { x: c.int("x")?, y: c.int("y")?, z: c.int("z")?, data }))
    }

    pub fn to_nbt(&self) -> Compound {
        let mut c = Compound::new();
        c.put("id", self.data.id());
        c.put("x", self.x);
        c.put("y", self.y);
        c.put("z", self.z);
        match &self.data {
            TileEntityData::Furnace { items, burn_time, cook_time } => {
                c.put("BurnTime", *burn_time);
                c.put("CookTime", *cook_time);
                put_items(&mut c, items);
            }
            TileEntityData::Chest { items } | TileEntityData::Dispenser { items } => put_items(&mut c, items),
            TileEntityData::Jukebox { record } => {
                if *record > 0 { c.put("Record", *record); }
            }
            TileEntityData::Sign { lines } => {
                for (i, line) in lines.iter().enumerate() { c.put(&format!("Text{}", i + 1), line.as_str()); }
            }
            TileEntityData::MobSpawner { entity_id, delay } => {
                c.put("EntityId", entity_id.as_str());
                c.put("Delay", *delay);
            }
            TileEntityData::NoteBlock { note } => c.put("note", *note),
            TileEntityData::Piston { block_id, block_data, facing, progress, extending } => {
                c.put("blockId", *block_id);
                c.put("blockData", *block_data);
                c.put("facing", *facing);
                c.put("progress", *progress);
                c.put("extending", *extending);
            }
        }
        c
    }
}

fn put_items(c: &mut Compound, items: &Slots) {
    let mut list = Vec::new();
    write_slots(items, 0, &mut list);
    c.put("Items", list);
}

/// The first `max` UTF-16 units, as `String.substring` cuts.
fn first_chars(s: &str, max: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(max).collect();
    String::from_utf16_lossy(&units)
}
