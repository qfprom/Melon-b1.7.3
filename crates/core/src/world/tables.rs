//! Per-block facts the world itself needs. Values were read from the running jar and are compared
//! with it by `tools/test_world_parity.py` (mode `tables`).

const fn ids(list: &[u8]) -> [bool; 256] {
    let mut out = [false; 256];
    let mut i = 0;
    while i < list.len() { out[list[i] as usize] = true; i += 1; }
    out
}

/// Blocks that react to random ticks.
static RANDOM_TICK: [bool; 256] = ids(&[
    2, 6, 8, 10, 11, 18, 28, 31, 32, 37, 38, 39, 40, 50, 51, 59, 60, 70, 72, 74, 75, 76, 77, 78, 79, 80, 81, 83,
    86, 91, 92, 95,
]);
/// Blocks whose look depends on metadata, so a metadata change asks for a redraw.
static META_REDRAW: [bool; 256] = ids(&[
    5, 6, 8, 9, 10, 11, 17, 18, 23, 25, 26, 27, 28, 29, 33, 34, 35, 50, 51, 53, 54, 55, 59, 61, 62, 63, 64, 65, 66,
    67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 84, 85, 86, 91, 92, 93, 94, 95, 96,
]);
/// Blocks made of a material that stops movement (also stops rain and holds snow up).
static BLOCKS_MOVEMENT: [bool; 256] = ids(&[
    1, 2, 3, 4, 5, 7, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 29, 30, 33, 34, 35, 36, 41, 42,
    43, 44, 45, 46, 47, 48, 49, 52, 53, 54, 56, 57, 58, 60, 61, 62, 63, 64, 67, 68, 70, 71, 72, 73, 74, 79, 80, 81,
    82, 84, 85, 86, 87, 88, 89, 91, 92, 95, 96,
]);
/// Full cubes of an opaque material: conduct power, hold torches, suffocate.
static NORMAL_CUBE: [bool; 256] = ids(&[
    1, 2, 3, 4, 5, 7, 12, 13, 14, 15, 16, 17, 19, 21, 22, 23, 24, 25, 35, 41, 42, 43, 45, 47, 48, 49, 52, 54, 56, 57,
    58, 61, 62, 73, 74, 80, 82, 84, 86, 87, 88, 89, 91, 95,
]);
/// Blocks that own a tile entity.
static HAS_TILE: [bool; 256] = ids(&[23, 25, 36, 52, 54, 61, 62, 63, 68, 84]);

pub fn ticks_randomly(id: u8) -> bool { RANDOM_TICK[id as usize] }
pub fn meta_redraws(id: u8) -> bool { META_REDRAW[id as usize] }
pub fn blocks_movement(id: u8) -> bool { BLOCKS_MOVEMENT[id as usize] }
pub fn is_normal_cube(id: u8) -> bool { NORMAL_CUBE[id as usize] }
pub fn has_tile_entity(id: u8) -> bool { HAS_TILE[id as usize] }
pub fn is_liquid(id: u8) -> bool { matches!(id, 8..=11) }
pub fn is_water(id: u8) -> bool { matches!(id, 8 | 9) }
pub fn is_lava(id: u8) -> bool { matches!(id, 10 | 11) }
/// Slabs, farmland and stairs take their light from the cells around them.
pub fn borrows_light(id: u8) -> bool { matches!(id, 44 | 53 | 60 | 67) }
