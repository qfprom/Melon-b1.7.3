//! Items: the stack type, the registry of every Beta 1.7.3 item, tool rules, the player inventory,
//! maps, and what an item does when it is used.

mod inventory;
mod map;
mod registry;
mod stack;
mod usage;
mod world_glue;

pub use inventory::{Inventory, ARMOR_SLOTS, MAIN_SLOTS};
pub use map::{map_color, MapData, MapHolder, MapMarker, MapStore, MapTerrain, MAP_COLORS, MAP_SIZE};
pub use registry::{
    blocks_with_items, can_harvest, def, dig_speed, icon, name_key, placed_meta, ItemDef, ItemKind, Material, ToolClass,
    DYE_COLORS, DYE_NAMES,
};
pub use stack::ItemStack;
pub use usage::{
    hit_block, hit_entity, use_on_air, use_on_block, use_on_entity, ItemSpawn, ItemUser, ItemWorld, RayTarget, UseTarget,
};
pub use world_glue::{normal_cube, solid_material, step_sound, ItemRequest, WorldHands};
