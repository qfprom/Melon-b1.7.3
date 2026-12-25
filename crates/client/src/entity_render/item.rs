//! Blocks and items in item form: in a hand, on the ground, in an inventory slot.

use super::canvas::{packed_normal, Canvas};
use super::tables::{BLOCKS, ITEMS, LAST_LOOK};

pub const TERRAIN: &str = "terrain.png";
pub const ITEM_SHEET: &str = "gui/items.png";
/// Icons and block faces stop just short of the next sheet cell.
const CELL: f32 = 15.99;
const FULL: [f32; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
const NORMALS: [[f32; 3]; 6] = [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];

/// How a block draws in item form.
#[derive(Copy, Clone, Debug)]
pub struct BlockLook {
    pub id: i32,
    /// Bit mask of the damage values this row covers.
    pub metas: u16,
    /// Beta render type: 0 box, 10 stairs, 11 fence, 13 cactus, 16 piston.
    pub shape: i32,
    /// Opaque full cube.
    pub cube: bool,
    /// `[x0, y0, z0, x1, y1, z1]`.
    pub bounds: [f32; 6],
    /// terrain.png cell for bottom, top, north (-z), south, west (-x), east.
    pub tex: [i32; 6],
    pub color: u32,
}

/// Icon and holding style of an item.
#[derive(Copy, Clone, Debug)]
pub struct ItemLook {
    pub id: i32,
    /// Bit mask of the damage values (modulo 16) this row covers.
    pub damages: u16,
    pub icon: i32,
    pub color: u32,
    /// Held by its handle, like a sword.
    pub tool: bool,
    /// Held turned around, like a fishing rod.
    pub flip: bool,
    /// Index into the armour textures, or -1.
    pub armor: i32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub id: i32,
    pub damage: i32,
    pub count: i32,
}

impl Stack {
    pub fn new(id: i32, damage: i32) -> Self {
        Self { id, damage, count: 1 }
    }
    /// Set when the item draws as a solid block rather than as an icon.
    pub fn block(&self) -> Option<BlockLook> {
        block_look(self.id, self.damage)
    }
    pub fn look(&self) -> ItemLook {
        item_look(self.id, self.damage)
    }
    pub fn sheet(&self) -> &'static str {
        if self.id < 256 {
            TERRAIN
        } else {
            ITEM_SHEET
        }
    }
}

/// Fast graphics turn leaves to the tile without holes, one further, in item form too.
pub fn opaque_shift(id: i32) -> i32 {
    i32::from(id == 18 && !melon_core::block::fancy_leaves())
}

/// The damage value from 0 to 15 that looks the same.
fn sixteenth(id: i32, damage: i32) -> i32 {
    if damage > 15 && LAST_LOOK.contains(&id) { 15 } else { damage & 15 }
}

const WOOL: i32 = 35;

/// The solid form of a block, or `None` for blocks shown as flat icons.
pub fn block_look(id: i32, meta: i32) -> Option<BlockLook> {
    let start = BLOCKS.partition_point(|b| b.id < id);
    let mut look = *BLOCKS[start..].iter().take_while(|b| b.id == id).find(|b| b.metas >> sixteenth(id, meta) & 1 != 0)?;
    look.tex = look.tex.map(|t| t + opaque_shift(id));
    if id == WOOL && meta != 0 && meta & 15 == 0 {
        // Beta tests for plain white before it drops the high bits, and lands on an unused tile here.
        look.tex = [226; 6];
    }
    Some(look)
}

/// Its picture depends on all bits of the damage value.
const DYE: i32 = 351;

pub fn item_look(id: i32, damage: i32) -> ItemLook {
    const UNKNOWN: ItemLook = ItemLook { id: 0, damages: 0xffff, icon: 0, color: 0xffffff, tool: false, flip: false, armor: -1 };
    let start = ITEMS.partition_point(|i| i.id < id);
    let look = ITEMS[start..].iter().take_while(|i| i.id == id).find(|i| i.damages >> sixteenth(id, damage) & 1 != 0);
    let mut look = look.map_or(UNKNOWN, |i| ItemLook { icon: i.icon + opaque_shift(id), ..*i });
    if id == DYE {
        look.icon = 78 + damage % 8 * 16 + damage / 8;
    }
    look
}

/// Texture rectangle `[u0, v0, u1, v1]` of a cell in a 16x16 sheet.
pub fn cell(index: i32, extent: f32) -> [f32; 4] {
    let (x, y) = ((index % 16 * 16) as f32, (index / 16 * 16) as f32);
    [x / 256.0, y / 256.0, (x + extent) / 256.0, (y + extent) / 256.0]
}

/// Corners of each face as bits: 1 = x1, 2 = y1, 4 = z1, 8 = u1, 16 = v1.
const FACE_CORNERS: [[u8; 4]; 6] = [
    [4 | 16, 0, 1 | 8, 5 | 24],
    [7 | 24, 3 | 8, 2, 6 | 16],
    [2 | 8, 3, 1 | 16, 24],
    [6, 4 | 16, 5 | 24, 7 | 8],
    [6 | 8, 2, 16, 4 | 24],
    [5 | 16, 1 | 24, 3 | 8, 7],
];

/// One face of a block-sized box, textured by where the box sits inside its block.
pub fn block_face(face: usize, bounds: &[f32; 6], tex: i32) -> [[f32; 5]; 4] {
    let (tx, ty) = ((tex % 16 * 16) as f32, (tex / 16 * 16) as f32);
    let span = |origin: f32, lo: f32, hi: f32, flip: bool| {
        if lo < 0.0 || hi > 1.0 {
            (origin / 256.0, (origin + CELL) / 256.0)
        } else if flip {
            ((origin + 16.0 - hi * 16.0) / 256.0, (origin + 16.0 - lo * 16.0 - 0.01) / 256.0)
        } else {
            ((origin + lo * 16.0) / 256.0, (origin + hi * 16.0 - 0.01) / 256.0)
        }
    };
    let ua = if face >= 4 { 2 } else { 0 };
    let (u0, u1) = span(tx, bounds[ua], bounds[ua + 3], false);
    let (v0, v1) = if face < 2 { span(ty, bounds[2], bounds[5], false) } else { span(ty, bounds[1], bounds[4], true) };
    FACE_CORNERS[face].map(|b| {
        let pick = |bit: u8, lo: f32, hi: f32| if b & bit != 0 { hi } else { lo };
        [pick(1, bounds[0], bounds[3]), pick(2, bounds[1], bounds[4]), pick(4, bounds[2], bounds[5]), pick(8, u0, u1), pick(16, v0, v1)]
    })
}

fn block_box(c: &mut Canvas, bounds: &[f32; 6], tex: &[i32; 6], side_inset: f32) {
    for face in 0..6 {
        let mut q = block_face(face, bounds, tex[face]);
        if face >= 2 {
            let n = NORMALS[face];
            for v in &mut q {
                v[0] -= n[0] * side_inset;
                v[2] -= n[2] * side_inset;
            }
        }
        c.quad(q, packed_normal(NORMALS[face]));
    }
}

/// Draws a block centred on the origin, one unit wide, tinted and lit. Leaves the tint as the current colour.
pub fn draw_block(c: &mut Canvas, look: BlockLook, light: f32) {
    const POST: f32 = 0.125;
    const RAIL: f32 = 0.0625;
    let rail = |top: f32| [0.5 - RAIL, top - RAIL * 3.0, -RAIL * 2.0, 0.5 + RAIL, top - RAIL, 1.0 + RAIL * 2.0];
    c.tint(look.color, light);
    c.push();
    c.translate(-0.5, -0.5, -0.5);
    match look.shape {
        10 => {
            block_box(c, &[0.0, 0.0, 0.0, 1.0, 1.0, 0.5], &look.tex, 0.0);
            block_box(c, &[0.0, 0.0, 0.5, 1.0, 0.5, 1.0], &look.tex, 0.0);
        }
        11 => {
            block_box(c, &[0.5 - POST, 0.0, 0.0, 0.5 + POST, 1.0, POST * 2.0], &look.tex, 0.0);
            block_box(c, &[0.5 - POST, 0.0, 1.0 - POST * 2.0, 0.5 + POST, 1.0, 1.0], &look.tex, 0.0);
            block_box(c, &rail(1.0), &look.tex, 0.0);
            block_box(c, &rail(0.5), &look.tex, 0.0);
        }
        13 => block_box(c, &FULL, &look.tex, 0.0625),
        _ => block_box(c, &look.bounds, &look.tex, 0.0),
    }
    c.pop();
}

/// An icon given one texel of thickness, in the unit square with its back at z = -1/16.
fn draw_extruded(c: &mut Canvas, icon: i32) {
    const D: f32 = 1.0 / 16.0;
    const HALF_TEXEL: f32 = 1.0 / 512.0;
    let [u0, v0, u1, v1] = cell(icon, CELL);
    // The icon is mirrored: u runs from right to left.
    let at = |x: f32, y: f32, z: f32| [x, y, z, if x > 0.5 { u0 } else { u1 }, if y > 0.5 { v0 } else { v1 }];
    c.quad([at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(0.0, 1.0, 0.0)], packed_normal(NORMALS[3]));
    c.quad([at(0.0, 1.0, -D), at(1.0, 1.0, -D), at(1.0, 0.0, -D), at(0.0, 0.0, -D)], packed_normal(NORMALS[2]));
    // Each texel column and row gets an edge strip on both sides, sampling the middle of the texel.
    for far in [false, true] {
        for i in 0..16 {
            let t = i as f32 / 16.0;
            let (x, u) = (if far { t + D } else { t }, u1 + (u0 - u1) * t - HALF_TEXEL);
            let mut q = [[x, 0.0, -D, u, v1], [x, 0.0, 0.0, u, v1], [x, 1.0, 0.0, u, v0], [x, 1.0, -D, u, v0]];
            if far {
                q.reverse();
            }
            c.quad(q, packed_normal(NORMALS[if far { 5 } else { 4 }]));
        }
    }
    for far in [true, false] {
        for i in 0..16 {
            let t = i as f32 / 16.0;
            let (y, v) = (if far { t + D } else { t }, v1 + (v0 - v1) * t - HALF_TEXEL);
            let mut q = [[0.0, y, 0.0, u1, v], [1.0, y, 0.0, u0, v], [1.0, y, -D, u0, v], [0.0, y, -D, u1, v]];
            if !far {
                q = [q[1], q[0], q[3], q[2]];
            }
            c.quad(q, packed_normal(NORMALS[if far { 1 } else { 0 }]));
        }
    }
}

/// Draws a held stack in hand space. Icons use the current colour; solid blocks set their own from `light`.
/// `icon_shift` moves to another sheet cell (a cast fishing rod uses the cell below).
pub fn draw_held(c: &mut Canvas, stack: Stack, icon_shift: i32, light: f32) {
    c.push();
    if let Some(look) = stack.block() {
        c.texture(TERRAIN);
        draw_block(c, look, light);
    } else {
        c.texture(stack.sheet());
        c.paint.rescale = true;
        c.translate(0.0, -0.3, 0.0);
        c.scale_all(1.5);
        c.turn_y(50.0);
        c.turn_z(335.0);
        c.translate(-0.9375, -0.0625, 0.0);
        draw_extruded(c, stack.look().icon + icon_shift);
        c.paint.rescale = false;
    }
    c.pop();
}

/// Positions a stack in the right hand of a two-legged model; call with the arm attached.
/// Mobs skip the half turn that players give fishing rods.
pub fn grip(c: &mut Canvas, stack: Stack, player: bool) {
    let look = stack.look();
    c.translate(-0.0625, 0.4375, 0.0625);
    if stack.block().is_some() {
        c.translate(0.0, 0.1875, -0.3125);
        c.turn_x(20.0);
        c.turn_y(45.0);
        c.scale(0.375, -0.375, 0.375);
    } else if look.tool {
        if player && look.flip {
            c.turn_z(180.0);
            c.translate(0.0, -0.125, 0.0);
        }
        c.translate(0.0, 0.1875, 0.0);
        c.scale(0.625, -0.625, 0.625);
        c.turn_x(-100.0);
        c.turn_y(45.0);
    } else {
        c.translate(0.25, 0.1875, -0.1875);
        c.scale_all(0.375);
        c.turn_z(60.0);
        c.turn_x(-90.0);
        c.turn_z(20.0);
    }
}

/// Lights for item icons in screens and the hotbar. Call once before [`draw_gui`], in GUI space.
pub fn gui_lights(c: &mut Canvas) {
    c.push();
    c.turn_x(120.0);
    c.place_lights();
    c.pop();
    c.paint.rescale = true;
}

/// An item icon in a 16x16 GUI slot with its corner at `x, y`. Count and damage bar are the GUI's job.
pub fn draw_gui(c: &mut Canvas, stack: Stack, x: i32, y: i32) {
    c.texture(stack.sheet());
    if let Some(look) = stack.block() {
        c.push();
        c.translate((x - 2) as f32, (y + 3) as f32, -3.0);
        c.scale_all(10.0);
        c.translate(1.0, 0.5, 1.0);
        c.scale(1.0, 1.0, -1.0);
        c.turn_x(210.0);
        c.turn_y(45.0);
        c.turn_y(-90.0);
        draw_block(c, look, 1.0);
        c.pop();
    } else {
        let look = stack.look();
        let [u0, v0, u1, v1] = cell(look.icon, 16.0);
        let (x0, y0) = (x as f32, y as f32);
        let (x1, y1) = (x0 + 16.0, y0 + 16.0);
        c.tint(look.color, 1.0);
        let lit = std::mem::replace(&mut c.paint.lit, false);
        c.quad([[x0, y1, 0.0, u0, v1], [x1, y1, 0.0, u1, v1], [x1, y0, 0.0, u1, v0], [x0, y0, 0.0, u0, v0]], [0.0; 3]);
        c.paint.lit = lit;
    }
}
