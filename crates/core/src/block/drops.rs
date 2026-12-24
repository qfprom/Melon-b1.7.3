//! What a block leaves behind when it breaks. Every function draws random numbers in Beta's order.
use crate::entity::Entity;
use super::glue::{self, items, ItemDrop, Spawn};
use super::ids::*;
use crate::java_random::JavaRandom;
use crate::world::World;
use crate::BlockPos;

/// How many times the block drops its item. Draws only for blocks with a random count.
pub fn count(id: u8, _meta: u8, rand: &mut JavaRandom) -> i32 {
    match id {
        LEAVES => (rand.next_i32_bound(20) == 0) as i32,
        LAPIS_ORE => 4 + rand.next_i32_bound(5),
        REDSTONE_ORE | REDSTONE_ORE_LIT => 4 + rand.next_i32_bound(2),
        GLOWSTONE => 2 + rand.next_i32_bound(3),
        SNOW_BLOCK | CLAY => 4,
        DOUBLE_SLAB => 2,
        AIR | WATER_FLOWING..=LAVA | GLASS | TNT | BOOKSHELF | FIRE | SPAWNER | SNOW_LAYER | ICE | PORTAL | CAKE
        | PISTON_HEAD => 0,
        _ => 1,
    }
}

/// The item one drop gives, or `None`. Draws for gravel and tall grass.
pub fn item(id: u8, meta: u8, rand: &mut JavaRandom) -> Option<i16> {
    Some(match id {
        STONE => COBBLESTONE as i16,
        GRASS | FARMLAND => DIRT as i16,
        GRAVEL => if rand.next_i32_bound(10) == 0 { 318 } else { GRAVEL as i16 },
        COAL_ORE => 263,
        DIAMOND_ORE => 264,
        LAPIS_ORE => 351,
        LEAVES => SAPLING as i16,
        BED if meta & 8 == 0 => 355,
        WEB => 287,
        TALL_GRASS => if rand.next_i32_bound(8) == 0 { items::SEEDS } else { return None },
        DOUBLE_SLAB => SLAB as i16,
        WHEAT if meta == 7 => 296,
        FURNACE_LIT => FURNACE as i16,
        SIGN_POST | WALL_SIGN => 323,
        WOOD_DOOR if meta & 8 == 0 => 324,
        IRON_DOOR if meta & 8 == 0 => 330,
        REDSTONE_WIRE | REDSTONE_ORE | REDSTONE_ORE_LIT => 331,
        REDSTONE_TORCH_OFF => REDSTONE_TORCH as i16,
        SNOW_LAYER | SNOW_BLOCK => items::SNOWBALL,
        CLAY => 337,
        REEDS => 338,
        GLOWSTONE => 348,
        REPEATER_OFF | REPEATER_ON => 356,
        BED | WHEAT | WOOD_DOOR | IRON_DOOR | DEAD_BUSH | WATER_FLOWING..=LAVA | SPAWNER | PISTON_MOVING | CAKE
        | AIR => return None,
        _ => id as i16,
    })
}

/// Damage value of the dropped item (wool colour, log kind and so on).
pub fn damage(id: u8, meta: u8) -> i16 {
    (match id {
        LAPIS_ORE => 4,
        SAPLING | LEAVES => meta & 3,
        LOG | WOOL | SLAB | DOUBLE_SLAB => meta,
        _ => 0,
    }) as i16
}

/// The block whose drop rules apply: stairs drop what they are made of.
fn source(id: u8) -> u8 {
    match id { WOOD_STAIRS => PLANKS, STONE_STAIRS => COBBLESTONE, _ => id }
}

/// Drops as a list, for callers without a world. Draws as [`drop_items`] does, minus the positions.
pub fn drops(id: u8, meta: u8, rand: &mut JavaRandom) -> Vec<ItemDrop> {
    let id = source(id);
    let mut out = Vec::new();
    for _ in 0..count(id, meta, rand) {
        rand.next_f32();
        if let Some(item) = item(id, meta, rand) { out.push(ItemDrop { id: item, count: 1, damage: damage(id, meta) }); }
    }
    if id == WHEAT {
        for _ in 0..3 {
            if rand.next_i32_bound(15) <= meta as i32 { out.push(ItemDrop { id: items::SEEDS, count: 1, damage: 0 }); }
        }
    }
    out
}

/// Drop the block's items into the world. Each one appears with probability `chance`
/// (1 when mined, less in explosions).
pub fn drop_items(world: &mut World, x: i32, y: i32, z: i32, id: u8, meta: u8, chance: f32) {
    let p = BlockPos::new(x, y, z);
    if world.remote || super::behavior(id).drop_items(world, p, id, meta, chance) { return; }
    let id = source(id);
    if id == BED && meta & 8 != 0 { return; }
    for _ in 0..count(id, meta, &mut world.rand) {
        if world.rand.next_f32() > chance { continue; }
        if let Some(item) = item(id, meta, &mut world.rand) {
            spawn_drop(world, p, ItemDrop { id: item, count: 1, damage: damage(id, meta) });
        }
    }
    if id == WHEAT {
        for _ in 0..3 {
            if world.rand.next_i32_bound(15) <= meta as i32 { spawn_seed(world, p); }
        }
    }
}

/// Put one item somewhere in the middle of the block, pickable after 10 ticks.
pub fn spawn_drop(world: &mut World, p: BlockPos, item: ItemDrop) { spawn_scattered(world, p, item, 0.0, 0.5) }

/// Like [`spawn_drop`], but `lift` blocks higher and with another share of the vertical margin (jukebox).
pub(super) fn spawn_scattered(world: &mut World, p: BlockPos, item: ItemDrop, lift: f64, margin_y: f64) {
    if world.remote { return; }
    let mut draw = |margin: f64| (world.rand.next_f32() * 0.7f32) as f64 + (1.0f32 - 0.7f32) as f64 * margin;
    let (dx, dy, dz) = (draw(0.5), draw(margin_y) + lift, draw(0.5));
    glue::spawn(world, Spawn::Item {
        item, x: p.x as f64 + dx, y: p.y as f64 + dy, z: p.z as f64 + dz, pickup_delay: 10, motion: None,
    });
}

/// Extra seeds from wheat are placed with single-precision arithmetic.
fn spawn_seed(world: &mut World, p: BlockPos) {
    let mut place = |base: i32| {
        let offset = world.rand.next_f32() * 0.7f32 + (1.0f32 - 0.7f32) * 0.5f32;
        (base as f32 + offset) as f64
    };
    let (x, y, z) = (place(p.x), place(p.y), place(p.z));
    let item = ItemDrop { id: items::SEEDS, count: 1, damage: 0 };
    glue::spawn(world, Spawn::Item { item, x, y, z, pickup_delay: 10, motion: None });
}

/// Drops for a block a player mined with the right tool. The block is already gone.
/// Statistics and tool wear are the caller's.
pub fn harvest(world: &mut World, x: i32, y: i32, z: i32, id: u8, meta: u8, player: &mut Entity) {
    let p = BlockPos::new(x, y, z);
    match id {
        LEAVES if glue::held_item(player) == items::SHEARS && !world.remote => {
            spawn_drop(world, p, ItemDrop { id: LEAVES as i16, count: 1, damage: (meta & 3) as i16 });
        }
        SNOW_LAYER => {
            spawn_drop(world, p, ItemDrop { id: items::SNOWBALL, count: 1, damage: 0 });
            world.clear(p);
        }
        ICE => {
            drop_items(world, x, y, z, id, meta, 1.0);
            let below = world.material_at(p.down());
            if below.blocks_movement() || below.is_liquid() { world.put_id(p, WATER_FLOWING); }
        }
        _ => drop_items(world, x, y, z, id, meta, 1.0),
    }
}

/// One block of `id` lies as an item at this point.
pub fn pop_off(world: &mut World, [x, y, z]: [f64; 3], id: u8) {
    let item = ItemDrop { id: id as i16, count: 1, damage: 0 };
    glue::spawn(world, Spawn::Item { item, x, y, z, pickup_delay: 10, motion: None });
}
