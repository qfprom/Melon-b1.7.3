//! What the renderer has to know about each block: which shape draws it, which tiles, what it hides.
//! Checked against the jar by `tools/test_block_render_parity.py`.

/// The drawing routine for a block, one per render type of the game.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Nothing in the terrain mesh (air, signs, moving pistons).
    None,
    Cube,
    /// Two crossed sheets.
    Cross,
    Torch,
    Fire,
    Fluid,
    Wire,
    /// Four parallel sheets.
    Crops,
    Door,
    Ladder,
    Rail,
    Stairs,
    Fence,
    Lever,
    Cactus,
    Bed,
    Repeater,
    Piston,
    PistonHead,
}

pub fn shape(id: u8) -> Shape {
    match id {
        0 | 36 | 63 | 68 => Shape::None,
        6 | 30 | 31 | 32 | 37..=40 | 83 => Shape::Cross,
        8..=11 => Shape::Fluid,
        26 => Shape::Bed,
        27 | 28 | 66 => Shape::Rail,
        29 | 33 => Shape::Piston,
        34 => Shape::PistonHead,
        50 | 75 | 76 => Shape::Torch,
        51 => Shape::Fire,
        53 | 67 => Shape::Stairs,
        55 => Shape::Wire,
        59 => Shape::Crops,
        64 | 71 => Shape::Door,
        65 => Shape::Ladder,
        69 => Shape::Lever,
        81 => Shape::Cactus,
        85 => Shape::Fence,
        93 | 94 => Shape::Repeater,
        1..=96 => Shape::Cube,
        _ => Shape::None,
    }
}

/// Blocks drawn in the second, blended pass.
pub fn translucent(id: u8) -> bool {
    matches!(id, 8 | 9 | 79 | 90)
}

/// Hides the faces of its neighbours. Leaves only do so with fast graphics.
pub fn opaque(id: u8, fancy: bool) -> bool {
    match id {
        18 => !fancy,
        0 | 6 | 8..=11 | 20 | 26..=34 | 36..=40 | 44 | 50..=53 | 55 | 59 | 60 | 63..=72 | 75..=79 => false,
        81 | 83 | 85 | 90 | 92..=94 | 96 => false,
        1..=96 => true,
        _ => false,
    }
}

/// The opacity table filled while blocks are created, which misses double slabs. Chests orient by it.
fn opaque_at_startup(id: u8) -> bool {
    id != 43 && opaque(id, false)
}

/// A full cube of a material that stops movement. Fire, wire and fences care.
pub fn solid_cube(id: u8) -> bool {
    match id {
        20 | 52 | 79 => true,
        _ => opaque(id, false),
    }
}

/// Light a block gives off, 0 to 15.
pub fn emission(id: u8) -> u8 {
    match id {
        10 | 11 | 51 | 89 | 91 | 95 => 15,
        50 => 14,
        62 => 13,
        90 => 11,
        74 | 94 => 9,
        76 => 7,
        39 => 1,
        _ => 0,
    }
}

/// Lets corner light past it in smooth lighting.
pub fn lets_corner_light_through(id: u8) -> bool {
    matches!(id, 0 | 6 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
}

/// Uses the brightest neighbour as its own light: slabs, stairs, farmland.
pub fn borrows_light(id: u8) -> bool {
    matches!(id, 44 | 53 | 60 | 67)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Fluid {
    Water,
    Lava,
}

pub fn fluid(id: u8) -> Option<Fluid> {
    match id {
        8 | 9 => Some(Fluid::Water),
        10 | 11 => Some(Fluid::Lava),
        _ => None,
    }
}

/// Part of the block a fluid level leaves empty.
pub fn fluid_gap(level: u8) -> f32 {
    f32::from(if level >= 8 { 1 } else { level + 1 }) / 9.0
}

/// Material is solid (the `isSolid` flag), used by fluid surfaces.
pub fn material_solid(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8..=11 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
}

/// Material stops movement, which here is the same set.
pub fn blocks_movement(id: u8) -> bool {
    material_solid(id)
}

pub fn flammable(id: u8) -> bool {
    matches!(id, 5 | 17 | 18 | 31 | 35 | 46 | 47 | 53 | 85)
}

/// Can power redstone, so wire connects to it from any side.
fn powers(id: u8) -> bool {
    matches!(id, 28 | 55 | 69 | 70 | 72 | 75 | 76 | 77)
}

/// Whether redstone wire connects to a block. `side` is the wire's side towards it (0 south, 1 west, 2 north,
/// 3 east), or `None` for the diagonal steps, where repeaters never count.
pub fn wire_connects(id: u8, meta: u8, side: Option<u8>) -> bool {
    match id {
        93 | 94 => side == Some([2, 3, 0, 1][(meta & 3) as usize]),
        _ => powers(id),
    }
}

/// Door orientation with the hinge and open bits folded in.
pub fn door_side(meta: u8) -> u8 {
    if meta & 4 == 0 {
        meta.wrapping_sub(1) & 3
    } else {
        meta & 3
    }
}

/// Bed direction to world side, for the face that touches the other half (seen from the foot).
pub const BED_FACE: [u8; 4] = [3, 4, 2, 5];

/// Tile and mirroring for a face without looking at the world.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub index: u8,
    pub mirrored: bool,
}

impl From<u8> for Tile {
    fn from(index: u8) -> Self {
        Tile { index, mirrored: false }
    }
}

fn ends(face: u8, bottom: u8, top: u8, side: u8) -> u8 {
    match face {
        0 => bottom,
        1 => top,
        _ => side,
    }
}

/// Tile of a face by metadata. Faces: 0 down, 1 up, 2 north (-z), 3 south, 4 west (-x), 5 east.
pub fn tile(id: u8, face: u8, meta: u8, fancy: bool) -> Tile {
    let t = match id {
        1 => 1,
        2 => 3,
        3 => 2,
        4 | 67 => 16,
        5 | 53 | 63 | 68 | 72 | 85 => 4,
        6 => match meta & 3 {
            1 => 63,
            2 => 79,
            _ => 15,
        },
        7 => 17,
        8 | 9 => ends(face, 205, 205, 206),
        10 | 11 => ends(face, 237, 237, 238),
        12 => 18,
        13 => 19,
        14 => 32,
        15 => 33,
        16 => 34,
        17 => ends(face, 21, 21, [20, 116, 117, 20][meta.min(3) as usize]),
        18 => 52 + u8::from(!fancy) + if meta & 3 == 1 { 80 } else { 0 },
        19 => 48,
        20 => 49,
        21 => 160,
        22 => 144,
        23 => ends(face, 62, 62, if face == 3 { 46 } else { 45 }),
        24 => ends(face, 208, 176, 192),
        25 => 74,
        26 => bed_tile(face, meta),
        27 => 163 + (meta & 8) * 2,
        28 => 195,
        29 | 33 => piston_tile(id, face, meta, false),
        30 => 11,
        31 => match meta {
            0 => 55,
            2 => 56,
            _ => 39,
        },
        32 => 55,
        34 => match meta & 7 {
            d if d == face => 107 - (meta >> 3 & 1),
            d if d < 6 && d ^ 1 == face => 107,
            _ => 108,
        },
        35 if meta == 0 => 64,
        35 => {
            let m = !meta & 15;
            113 + (m >> 3) + (m & 7) * 16
        }
        37 => 13,
        38 => 12,
        39 => 29,
        40 => 28,
        41 => 23,
        42 => 22,
        43 | 44 => match meta {
            1 => ends(face, 208, 176, 192),
            2 => 4,
            3 => 16,
            _ => ends(face, 6, 6, 5),
        },
        45 => 7,
        46 => ends(face, 10, 9, 8),
        47 => ends(face, 4, 4, 35),
        48 => 36,
        49 => 37,
        50 => 80,
        51 => 31,
        52 => 65,
        54 | 95 => ends(face, 25, 25, if face == 3 { 27 } else { 26 }),
        55 => 164,
        56 => 50,
        57 => 24,
        58 => ends(face, 4, 43, if face == 2 || face == 4 { 60 } else { 59 }),
        59 => 88 + meta,
        60 => ends(face, 2, if meta > 0 { 86 } else { 87 }, 2),
        61 | 62 => ends(face, 62, 62, if face == 3 { 44 } else { 45 }),
        64 => return door_tile(97, face, meta),
        65 => 83,
        66 => 128 - if meta >= 6 { 16 } else { 0 },
        69 => 96,
        70 | 77 => 1,
        71 => return door_tile(98, face, meta),
        73 | 74 => 51,
        75 | 76 if face == 1 => 164,
        75 => 115,
        76 => 99,
        78 | 80 => 66,
        79 => 67,
        81 => ends(face, 71, 69, 70),
        82 => 72,
        83 => 73,
        84 => ends(face, 74, 75, 74),
        86 => ends(face, 102, 102, pumpkin_side(face, meta, 119)),
        87 => 103,
        88 => 104,
        89 => 105,
        90 => 14,
        91 => ends(face, 102, 102, pumpkin_side(face, meta, 120)),
        92 => ends(face, 124, 121, if meta > 0 && face == 4 { 123 } else { 122 }),
        93 => ends(face, 115, 131, 5),
        94 => ends(face, 99, 147, 5),
        96 => 84,
        _ => 0,
    };
    t.into()
}

fn bed_tile(face: u8, meta: u8) -> u8 {
    if face == 0 {
        return 4;
    }
    // side of the bed this face is, for a bed lying along +z
    const TURN: [[u8; 6]; 4] = [[1, 0, 3, 2, 5, 4], [1, 0, 5, 4, 2, 3], [1, 0, 2, 3, 4, 5], [1, 0, 4, 5, 3, 2]];
    let part = TURN[(meta & 3) as usize][face as usize];
    match (meta & 8 != 0, part) {
        (true, 2) => 152,
        (true, 4 | 5) => 151,
        (true, _) => 135,
        (false, 3) => 149,
        (false, 4 | 5) => 150,
        (false, _) => 134,
    }
}

/// `open`: the arm is out, so the front shows the inside.
pub fn piston_tile(id: u8, face: u8, meta: u8, open: bool) -> u8 {
    let front = if id == 29 { 106 } else { 107 };
    match meta & 7 {
        dir if dir > 5 => front,
        dir if dir == face => {
            if open || meta & 8 != 0 {
                110
            } else {
                front
            }
        }
        dir if dir ^ 1 == face => 109,
        _ => 108,
    }
}

fn pumpkin_side(face: u8, meta: u8, carved: u8) -> u8 {
    let front = [3, 4, 2, 5].get(meta as usize) == Some(&face);
    if front {
        carved
    } else {
        118
    }
}

fn door_tile(base: u8, face: u8, meta: u8) -> Tile {
    let side = door_side(meta);
    if face < 2 || ((side & 1 == 0) != (face <= 3)) {
        return base.into();
    }
    let turn = side / 2 + (face & 1 ^ side) + (meta & 4) / 4;
    Tile { index: base - (meta & 8) * 2, mirrored: turn & 1 == 1 }
}

/// Reads block IDs around a block.
pub trait Neighbours {
    fn id(&self, x: i32, y: i32, z: i32) -> u8;
}

/// Tile of a face in the world, for blocks that look at their surroundings.
pub fn world_tile(
    ids: &impl Neighbours,
    id: u8,
    (x, y, z): (i32, i32, i32),
    face: u8,
    meta: u8,
    fancy: bool,
) -> Tile {
    match id {
        2 => match face {
            0 => 2.into(),
            1 => 0.into(),
            _ if matches!(ids.id(x, y + 1, z), 78 | 80) => 68.into(),
            _ => 3.into(),
        },
        23 => ends(face, 62, 62, if face == meta { 46 } else { 45 }).into(),
        61 | 62 => {
            let front = if id == 62 { 61 } else { 44 };
            ends(face, 62, 62, if face == meta { front } else { 45 }).into()
        }
        54 if face > 1 => chest_tile(ids, (x, y, z), face).into(),
        95 if face > 1 => (26 + u8::from(face == chest_front(ids, (x, y, z)))).into(),
        _ => tile(id, face, meta, fancy),
    }
}

/// Front of a single chest: away from a solid neighbour. Later sides win.
fn chest_front(ids: &impl Neighbours, (x, y, z): (i32, i32, i32)) -> u8 {
    let solid = |dx, dz| opaque_at_startup(ids.id(x + dx, y, z + dz));
    let (north, south, west, east) = (solid(0, -1), solid(0, 1), solid(-1, 0), solid(1, 0));
    if east && !west {
        4
    } else if west && !east {
        5
    } else if south && !north {
        2
    } else {
        3
    }
}

fn chest_tile(ids: &impl Neighbours, (x, y, z): (i32, i32, i32), face: u8) -> u8 {
    const CHEST: u8 = 54;
    let chest = |dx: i32, dz: i32| ids.id(x + dx, y, z + dz) == CHEST;
    let solid = |dx: i32, dz: i32| opaque_at_startup(ids.id(x + dx, y, z + dz));
    // direction of the other half, if any
    let (dx, dz) = if chest(0, -1) {
        (0, -1)
    } else if chest(0, 1) {
        (0, 1)
    } else if chest(-1, 0) {
        (-1, 0)
    } else if chest(1, 0) {
        (1, 0)
    } else {
        return if face == chest_front(ids, (x, y, z)) { 27 } else { 26 };
    };
    let along_z = dz != 0;
    if (face <= 3) == along_z {
        return 26; // short ends
    }
    // The two long faces: one step aside for this half, and the same step aside of the other half.
    let (low, high) = if along_z { ((-1, 0), (1, 0)) } else { ((0, -1), (0, 1)) };
    let blocked = |(sx, sz): (i32, i32)| solid(sx, sz) || solid(sx + dx, sz + dz);
    let faces_low = blocked(high) && !blocked(low);
    let front = match (along_z, faces_low) {
        (true, true) => 4,
        (true, false) => 5,
        (false, true) => 2,
        (false, false) => 3,
    };
    let first = dx < 0 || dz < 0;
    let mirrored_side = if along_z { face == 4 } else { face == 3 };
    // columns 9 and 10 of the row hold the left and right half
    let left = if mirrored_side { !first } else { first };
    let row = if face == front { 42 } else { 58 };
    row - u8::from(left)
}
