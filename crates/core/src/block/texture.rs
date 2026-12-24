//! Which of the 256 tiles of terrain.png each face shows, which faces are drawn, and biome tints.
use super::ids::*;
use super::pos::{DOWN, EAST, NORTH, SOUTH, UP, WEST};
use super::{doors, info, is_opaque_cube, misc, shape, Material};
use crate::world::World;
use crate::BlockPos;

/// Tile for faces that all look the same.
const fn plain(id: u8) -> i32 {
    match id {
        STONE => 1, DIRT => 2, COBBLESTONE | FENCE => 4, PLANKS => 4, SAPLING => 15, BEDROCK => 17,
        SAND => 18, GRAVEL => 19, GOLD_ORE => 32, IRON_ORE => 33, COAL_ORE => 34, LEAVES => 52, SPONGE => 48,
        GLASS => 49, LAPIS_ORE => 160, LAPIS_BLOCK => 144, NOTE_BLOCK | JUKEBOX => 74, WEB => 11,
        DEAD_BUSH => 55, WOOL => 64, DANDELION => 13, ROSE => 12, BROWN_MUSHROOM => 29, RED_MUSHROOM => 28,
        GOLD_BLOCK => 23, IRON_BLOCK => 22, BRICKS => 7, MOSSY_COBBLESTONE => 36, OBSIDIAN => 37, TORCH => 80,
        FIRE => 31, SPAWNER => 65, REDSTONE_WIRE => 164, DIAMOND_ORE => 50, DIAMOND_BLOCK => 24,
        SIGN_POST | WALL_SIGN | WOOD_PLATE => 4, LADDER => 83, LEVER => 96, STONE_PLATE | BUTTON => 1,
        REDSTONE_ORE | REDSTONE_ORE_LIT => 51, REDSTONE_TORCH_OFF => 115, REDSTONE_TORCH => 99,
        SNOW_LAYER | SNOW_BLOCK => 66, ICE => 67, CLAY => 72, REEDS => 73, NETHERRACK => 103, SOUL_SAND => 104,
        GLOWSTONE => 105, PORTAL => 14, TRAPDOOR => 84, DETECTOR_RAIL => 195,
        _ => 0,
    }
}

/// Top, bottom, front and side tiles of a block with a front.
struct Fronted { ends: i32, front: i32, side: i32 }

const fn fronted(id: u8) -> Option<Fronted> {
    Some(match id {
        DISPENSER => Fronted { ends: 62, front: 46, side: 45 },
        FURNACE => Fronted { ends: 62, front: 44, side: 45 },
        FURNACE_LIT => Fronted { ends: 62, front: 61, side: 45 },
        CHEST | LOCKED_CHEST => Fronted { ends: 25, front: 27, side: 26 },
        _ => return None,
    })
}

/// Tile of a face, from metadata only. Doors return a negative tile for a mirrored face.
/// Blocks that need their surroundings (grass sides, chests, furnaces) show their inventory look here;
/// use [`texture_at`] in the world.
pub fn texture(id: u8, face: u8, meta: u8) -> i32 {
    let ends = |end: i32, side: i32| if face <= UP { end } else { side };
    let caps = |top: i32, bottom: i32, side: i32| match face { UP => top, DOWN => bottom, _ => side };
    if let Some(f) = fronted(id) {
        // A lit furnace held in hand shows the unlit front.
        let front = if id == FURNACE_LIT { 44 } else { f.front };
        return if face == SOUTH { front } else { ends(f.ends, f.side) };
    }
    match id {
        GRASS => plain(id) + 3,
        SAPLING => match meta & 3 { 1 => 63, 2 => 79, _ => 15 },
        WATER_FLOWING | WATER => ends(205, 206),
        LAVA_FLOWING | LAVA => ends(237, 238),
        LOG => ends(21, match meta { 1 => 116, 2 => 117, _ => 20 }),
        LEAVES if meta & 3 == 1 => 132,
        SANDSTONE => caps(176, 208, 192),
        BED => bed_texture(face, meta),
        POWERED_RAIL => if meta & 8 == 0 { 163 } else { 179 },
        RAIL => if meta >= 6 { 112 } else { 128 },
        TALL_GRASS => match meta { 0 => 55, 2 => 56, _ => 39 },
        PISTON | STICKY_PISTON | PISTON_HEAD => piston_texture(id, face, meta),
        // Dyed wool runs down two columns of the sheet, from black to orange.
        WOOL if meta != 0 => { let from_black = 15 - (meta & 15) as i32; 113 + (from_black >> 3) + (from_black & 7) * 16 }
        SLAB | DOUBLE_SLAB => match meta { 0 => ends(6, 5), 1 => caps(176, 208, 192), 2 => 4, 3 => 16, _ => 6 },
        TNT => caps(9, 10, 8),
        BOOKSHELF => ends(4, 35),
        WOOD_STAIRS => 4,
        STONE_STAIRS => 16,
        COBBLESTONE => 16,
        WORKBENCH => match face { UP => 43, DOWN => 4, NORTH | WEST => 60, _ => 59 },
        WHEAT => 88 + meta as i32,
        FARMLAND => match (face, meta) { (UP, 0) => 87, (UP, _) => 86, _ => 2 },
        WOOD_DOOR => door_texture(97, face, meta),
        IRON_DOOR => door_texture(98, face, meta),
        REDSTONE_TORCH | REDSTONE_TORCH_OFF if face == UP => plain(REDSTONE_WIRE),
        CACTUS => caps(69, 71, 70),
        JUKEBOX if face == UP => 75,
        PUMPKIN | JACK_O_LANTERN => {
            let carved = [SOUTH, WEST, NORTH, EAST].get(meta as usize) == Some(&face);
            ends(102, match (carved, id) { (false, _) => 118, (_, PUMPKIN) => 119, _ => 120 })
        }
        CAKE => caps(121, 124, if meta > 0 && face == WEST { 123 } else { 122 }),
        REPEATER_OFF => caps(131, 115, 5),
        REPEATER_ON => caps(147, 99, 5),
        _ => plain(id),
    }
}

fn piston_texture(id: u8, face: u8, meta: u8) -> i32 {
    let (facing, extended) = (meta & 7, meta & 8 != 0);
    let (platform, inside, back, side) = (107, 110, 109, 108);
    if id == PISTON_HEAD {
        return match face {
            f if f == facing => if extended { platform - 1 } else { platform },
            f if f ^ 1 == facing => platform,
            _ => side,
        };
    }
    let own = if id == STICKY_PISTON { 106 } else { platform };
    match face {
        _ if facing > 5 => own,
        f if f == facing => if extended { inside } else { own },
        f if f ^ 1 == facing => back,
        _ => side,
    }
}

/// Beds are drawn from a strip: feet, middle and pillow, each with top and side tiles.
fn bed_texture(face: u8, meta: u8) -> i32 {
    if face == DOWN { return 4; }
    let head = meta & misc::BED_HEAD != 0;
    if face == UP { return if head { 135 } else { 134 }; }
    let (dx, dz) = misc::BED_DIRECTIONS[(meta & 3) as usize];
    let towards_pillow = match (dx, dz) { (0, 1) => SOUTH, (-1, 0) => WEST, (0, -1) => NORTH, _ => EAST };
    match (head, face) {
        (true, f) if f == towards_pillow => 152,
        (false, f) if f ^ 1 == towards_pillow => 149,
        // The joint between the halves is never seen; Beta gives it the top tile.
        (_, f) if f / 2 == towards_pillow / 2 => if head { 135 } else { 134 },
        (true, _) => 151,
        (false, _) => 150,
    }
}

fn door_texture(tile: i32, face: u8, meta: u8) -> i32 {
    if face <= UP { return tile; }
    let edge = doors::door_edge(meta) as i32;
    let across_z = edge == 0 || edge == 2;
    if across_z != (face <= SOUTH) { return tile; }
    let turns = edge / 2 + (face as i32 & 1 ^ edge) + (meta & doors::OPEN != 0) as i32;
    let tile = if meta & doors::UPPER != 0 { tile - 16 } else { tile };
    if turns & 1 != 0 { -tile } else { tile }
}

/// Tile of a face in the world.
pub fn texture_at(w: &World, x: i32, y: i32, z: i32, face: u8) -> i32 {
    let p = BlockPos::new(x, y, z);
    let (id, meta) = (w.id_at(p), w.meta_at(p));
    match id {
        GRASS => match face {
            UP => 0,
            DOWN => 2,
            _ if matches!(w.material_at(p.up()), Material::Snow | Material::SnowBlock) => 68,
            _ => 3,
        },
        CHEST => chest_texture(w, p, face),
        LOCKED_CHEST if face > UP => if face == open_side(w, &[p]) { 27 } else { 26 },
        DISPENSER | FURNACE | FURNACE_LIT if face > UP => {
            let f = fronted(id).unwrap();
            if face == meta { f.front } else { f.side }
        }
        // Stairs ask the block they are made of.
        _ => texture(id, face, meta),
    }
}

/// Front of a chest made of `cells`: away from solid blocks, else south, or east for a pair along z.
fn open_side(w: &World, cells: &[BlockPos]) -> u8 {
    let wall = |face| cells.iter().any(|c| is_opaque_row(w.id_at(c.side(face))));
    let mut front = SOUTH;
    if wall(SOUTH) && !wall(NORTH) { front = NORTH; }
    if wall(WEST) && !wall(EAST) { front = EAST; }
    if wall(EAST) && !wall(WEST) { front = WEST; }
    front
}
fn is_opaque_row(id: u8) -> bool { info(id).opaque }

fn chest_texture(w: &World, p: BlockPos, face: u8) -> i32 {
    if face <= UP { return 25; }
    let Some(partner) = [NORTH, SOUTH, WEST, EAST].into_iter().find(|&f| w.id_at(p.side(f)) == CHEST) else {
        return if face == open_side(w, &[p]) { 27 } else { 26 };
    };
    // The short ends of a large chest look like a single chest.
    if face / 2 == partner / 2 { return 26; }
    let cells = [p, p.side(partner)];
    let wall = |face| cells.iter().any(|c| is_opaque_row(w.id_at(c.side(face))));
    // The two long sides, the usual front first.
    let (usual, other) = if partner <= SOUTH { (EAST, WEST) } else { (SOUTH, NORTH) };
    let front = if wall(usual) && !wall(other) { other } else { usual };
    // Seen from the front, which half is this? The left one uses the tile before.
    let before = partner == NORTH || partner == WEST;
    let flipped = face == WEST || face == SOUTH;
    let left = if before != flipped { -1 } else { 0 };
    (if face == front { 42 } else { 58 }) + left
}

/// Is `face` of the block at (x,y,z) worth drawing, given its neighbour there?
pub fn should_draw_face(w: &World, x: i32, y: i32, z: i32, face: u8) -> bool {
    let p = BlockPos::new(x, y, z);
    let id = w.id_at(p);
    let beyond = p.side(face);
    let neighbor = w.id_at(beyond);
    let default = || {
        let b = shape::render_bounds(w, p);
        let inset = match face {
            DOWN => b.min_y > 0.0,
            UP => b.max_y < 1.0,
            NORTH => b.min_z > 0.0,
            SOUTH => b.max_z < 1.0,
            WEST => b.min_x > 0.0,
            _ => b.max_x < 1.0,
        };
        inset || !is_opaque_cube(neighbor)
    };
    match id {
        WATER_FLOWING..=LAVA => {
            let there = info(neighbor).material;
            there != info(id).material && there != Material::Ice && (face == UP || default())
        }
        LEAVES if !super::fancy_leaves() => neighbor != id && default(),
        GLASS | ICE => neighbor != id && default(),
        SLAB | DOUBLE_SLAB => face == UP || (default() && (face == DOWN || neighbor != id)),
        SNOW_LAYER => face == UP || default(),
        REPEATER_OFF | REPEATER_ON => face > UP,
        PORTAL => {
            // Only the edges of the sheet, and only against a portal that ends there. Never true beside this block.
            if neighbor == id { return false; }
            let ends = |f: u8| w.id_at(beyond.side(f)) == id && w.id_at(beyond.side(f).side(f)) != id;
            match face {
                WEST | EAST => ends(WEST) || ends(EAST),
                NORTH | SOUTH => ends(NORTH) || ends(SOUTH),
                _ => false,
            }
        }
        _ => default(),
    }
}

/// Colour multiplied into a block's tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Fixed(u32),
    /// Grass colour of the biome climate at this column.
    Grass { x: i32, z: i32 },
    /// Leaf colour of the biome climate at this column.
    Foliage { x: i32, z: i32 },
}
const WHITE: Tint = Tint::Fixed(0xFFFFFF);
const SPRUCE: Tint = Tint::Fixed(0x619961);
const BIRCH: Tint = Tint::Fixed(0x80A755);

/// Tint of a block in the world. For grass blocks it applies to the top face only.
pub fn tint(w: &World, x: i32, y: i32, z: i32) -> Tint {
    let p = BlockPos::new(x, y, z);
    let meta = w.meta_at(p);
    match w.id_at(p) {
        GRASS => Tint::Grass { x, z },
        LEAVES if meta & 1 != 0 => SPRUCE,
        LEAVES if meta & 2 != 0 => BIRCH,
        LEAVES => Tint::Foliage { x, z },
        TALL_GRASS if meta != 0 => {
            // Every tuft samples the climate up to 31 blocks away, which speckles the meadow.
            let h = x.wrapping_mul(3129871).wrapping_add(z.wrapping_mul(6129781)).wrapping_add(y) as i64;
            let h = h.wrapping_mul(h).wrapping_mul(42317861).wrapping_add(h.wrapping_mul(11));
            Tint::Grass { x: x.wrapping_add((h >> 14 & 31) as i32), z: z.wrapping_add((h >> 24 & 31) as i32) }
        }
        REDSTONE_WIRE => Tint::Fixed(0x800000),
        _ => WHITE,
    }
}

/// Tint of a block held as an item.
pub fn item_tint(id: u8, meta: u8) -> u32 {
    match (id, meta) {
        (LEAVES, m) if m & 1 != 0 => 0x619961,
        (LEAVES, m) if m & 2 != 0 => 0x80A755,
        (LEAVES, _) => 0x48B518,
        _ => 0xFFFFFF,
    }
}

/// Pixel of the 256x256 colour maps (row * 256 + column) for a climate.
pub fn color_map_index(temperature: f64, humidity: f64) -> usize {
    let column = ((1.0 - temperature) * 255.0) as usize;
    let row = ((1.0 - humidity * temperature) * 255.0) as usize;
    row << 8 | column
}
