//! Block ids and material classes that dimension code depends on.
//!
//! The classes are checked against the jar by `tools/test_dimension_parity.py` (case `materials`).

pub const AIR: u8 = 0;
pub const STONE: u8 = 1;
pub const GRASS: u8 = 2;
pub const DIRT: u8 = 3;
pub const COBBLESTONE: u8 = 4;
pub const BEDROCK: u8 = 7;
pub const FLOWING_WATER: u8 = 8;
pub const WATER: u8 = 9;
pub const FLOWING_LAVA: u8 = 10;
pub const LAVA: u8 = 11;
pub const SAND: u8 = 12;
pub const GRAVEL: u8 = 13;
pub const BED: u8 = 26;
pub const SANDSTONE: u8 = 24;
pub const BROWN_MUSHROOM: u8 = 39;
pub const RED_MUSHROOM: u8 = 40;
pub const OBSIDIAN: u8 = 49;
pub const FIRE: u8 = 51;
pub const NETHERRACK: u8 = 87;
pub const SOUL_SAND: u8 = 88;
pub const GLOWSTONE: u8 = 89;
pub const PORTAL: u8 = 90;

pub fn is_water(id: u8) -> bool {
    matches!(id, FLOWING_WATER | WATER)
}

pub fn is_lava(id: u8) -> bool {
    matches!(id, FLOWING_LAVA | LAVA)
}

/// Liquid materials share one identity for both the flowing and the still block.
pub fn same_liquid(a: u8, b: u8) -> bool {
    (is_water(a) && is_water(b)) || (is_lava(a) && is_lava(b))
}

/// Plants, wires, rails, torches and similar: nothing collides with them and liquids wash them away.
fn is_decoration(id: u8) -> bool {
    matches!(
        id,
        6 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 55 | 59 | 65 | 66 | 69 | 75 | 76 | 77 | 78 | 83 | 93 | 94
    )
}

/// Material counts as solid. A portal platform may only rest on this.
pub fn is_solid(id: u8) -> bool {
    !(id == AIR || is_water(id) || is_lava(id) || id == FIRE || id == PORTAL || is_decoration(id))
}

/// Material stops movement, and with it the flow of a liquid.
pub fn blocks_movement(id: u8) -> bool {
    is_solid(id)
}

/// Hides what is behind it. The game fills this table while it creates the blocks, before a slab knows that it
/// is double, so the double slab (43) is missing from it.
pub fn is_opaque_cube(id: u8) -> bool {
    matches!(
        id,
        1..=5 | 7 | 12..=19 | 21..=25 | 35 | 41 | 42 | 45..=49 | 54 | 56..=58 | 61 | 62 | 73 | 74 | 80
            | 82 | 84 | 86..=89 | 91 | 95
    )
}

/// Full cube of an opaque material. Fire and redstone parts can stand on this.
pub fn is_normal_cube(id: u8) -> bool {
    matches!(id, 43 | 52) || (is_opaque_cube(id) && !matches!(id, 18 | 46))
}

/// Fire can catch on this block.
pub fn is_flammable(id: u8) -> bool {
    matches!(id, 5 | 17 | 18 | 31 | 35 | 46 | 47 | 53 | 85)
}
