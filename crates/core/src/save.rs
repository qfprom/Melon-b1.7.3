//! World saves in the exact Beta 1.7.3 format.
//!
//! The codec works on plain records (`LevelRecord`, `ChunkRecord`, `EntityRecord`,
//! `TileEntityRecord`, `PlayerRecord`, `MapRecord`) that do not depend on the live game structs.
//! Live code converts at the edge: build a record from the live value to save it, and build the
//! live value from a record after loading. `live` holds those conversions.

mod chunk;
mod entity;
mod item;
mod level;
mod live;
mod map;
mod stats;
mod tile;
mod worlds;

pub use chunk::{is_known_block, ChunkRecord, LoadedChunk};
pub use entity::{
    painting_position, EntityBase, EntityData, EntityRecord, LivingRecord, MinecartRecord, PlayerRecord, StuckRecord,
    MINECART_SLOTS, PAINTINGS, PLAIN_MOBS,
};
pub use item::{is_known_item, read_slots, write_slots, ItemRecord};
pub use level::{LevelRecord, WorldStorage, MCREGION_VERSION};
pub use live::{chunk_from_record, chunk_to_record, load_world, load_world_meta, player_from_record, save_world, save_world_meta, KeptRecords, WorldSave};
pub use map::{MapRecord, MapStorage, MAP_SIZE};
pub use stats::{md5, parse_guid_map, parse_stats, render_stats, StatList, StatsStorage};
pub use tile::{TileEntityData, TileEntityRecord, CHEST_SLOTS, DISPENSER_SLOTS, FURNACE_SLOTS};
pub use worlds::{
    convert_world, delete_world, folder_for_name, is_old_format, list_worlds, old_chunk_path, open_world, parse_seed, rename_world,
    WorldSummary,
};
