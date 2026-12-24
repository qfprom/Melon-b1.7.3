//! Turns blocks into quads: every shape, with Beta's texture mapping, face shading and lighting.
//!
//! Positions are relative to an origin the caller picks (a section corner). `tools/test_block_render_parity.py`
//! compares the result with the tessellator output of the real block renderer.

use super::anaglyph;
use super::batch::PackedVertex;
use super::block_info::{self as info, Fluid, Neighbours, Shape, Tile};
use super::tint::{BIRCH, SPRUCE};
use super::util::{cos, sin};

/// Everything a block looks at while it is meshed.
pub trait BlockView: Neighbours {
    fn meta(&self, x: i32, y: i32, z: i32) -> u8;
    /// Light level 0 to 15 after skylight dimming, with slabs, stairs and farmland borrowing from neighbours.
    fn light(&self, x: i32, y: i32, z: i32) -> u8;
    /// Brightness of the 16 light levels in this dimension.
    fn brightness_table(&self) -> &[f32; 16];
    /// Grass colour of a column, 0..1 per channel in 8-bit steps.
    fn grass_color(&self, x: i32, z: i32) -> [u8; 3];
    fn foliage_color(&self, x: i32, z: i32) -> [u8; 3];
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Options {
    /// Fancy graphics: see-through leaves.
    pub fancy: bool,
    /// Smooth lighting.
    pub smooth: bool,
    /// Mix biome tints for 3D glasses.
    pub anaglyph: bool,
}

const FULL: [f32; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
/// Brightness of each face direction: down, up, north, south, west, east.
const SHADE: [f32; 6] = [0.5, 1.0, 0.8, 0.8, 0.6, 0.6];
/// Step to the neighbour behind each face.
pub const STEP: [[i32; 3]; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];
const GRASS_SIDE: u8 = 3;
const GRASS_SIDE_TINTED: u8 = 38;
const COBBLESTONE: u8 = 16;
const PISTON_ARM: u8 = 108;
/// Tiles end just short of their last texel so rounding never reaches the next one.
const EDGE: f64 = 0.01;

/// How a cube face's texture is turned. Pistons lay their side texture along any axis.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Turn {
    None,
    Half,
    Quarter,
    ThreeQuarter,
}

/// Corner of a face in texture terms: (far end of u, far end of v).
type Corner = (bool, bool);
const A: Corner = (false, false);
const B: Corner = (true, true);
const C: Corner = (true, false);
const D: Corner = (false, true);

/// Vertex order of each face: texture corner, then which end of x, y, z it sits on.
const FACES: [[(Corner, [bool; 3]); 4]; 6] = {
    const O: bool = false;
    const I: bool = true;
    [
        [(D, [O, O, I]), (A, [O, O, O]), (C, [I, O, O]), (B, [I, O, I])],
        [(B, [I, I, I]), (C, [I, I, O]), (A, [O, I, O]), (D, [O, I, I])],
        [(C, [O, I, O]), (A, [I, I, O]), (D, [I, O, O]), (B, [O, O, O])],
        [(A, [O, I, I]), (D, [O, O, I]), (B, [I, O, I]), (C, [I, I, I])],
        [(C, [O, I, I]), (A, [O, I, O]), (D, [O, O, O]), (B, [O, O, I])],
        [(D, [I, O, I]), (B, [I, O, O]), (C, [I, I, O]), (A, [I, I, I])],
    ]
};

fn tile_origin(tile: u8) -> (f64, f64) {
    (f64::from(tile & 15) * 16.0, f64::from(tile & 0xf0))
}

/// Texture coordinates of a cube face's four vertices, in `FACES` order.
fn face_uv(face: usize, bounds: &[f64; 6], tile: Tile, turn: Turn) -> [[f32; 2]; 4] {
    let (tu, tv) = tile_origin(tile.index);
    let across = if face < 4 { 0 } else { 2 };
    // extent of the face in texels: along u, and along v counted from the top of the tile
    let u = [bounds[across] * 16.0, bounds[across + 3] * 16.0];
    let v = if face < 2 {
        [bounds[2] * 16.0, bounds[5] * 16.0]
    } else {
        [16.0 - bounds[4] * 16.0, 16.0 - bounds[1] * 16.0]
    };
    // these two faces are stored mirrored, which shows once the texture is turned
    let backwards = matches!(face, 2 | 5);
    let past_edge = |a: usize| bounds[a] < 0.0 || bounds[a + 3] > 1.0;
    let whole_u = past_edge(across);
    let whole_v = past_edge(if face < 2 { 2 } else { 1 });

    FACES[face].map(|((far_u, far_v), _)| {
        let (iu, iv) = (usize::from(far_u), usize::from(far_v));
        let shrink = |far: bool| if far { EDGE } else { 0.0 };
        let (s, t) = match turn {
            Turn::None => {
                let far_u = far_u != tile.mirrored;
                let s = if whole_u {
                    if iu == 1 { 15.99 } else { 0.0 }
                } else {
                    u[usize::from(far_u)] - shrink(far_u)
                };
                let t = if whole_v { if far_v { 15.99 } else { 0.0 } } else { v[iv] - shrink(far_v) };
                (s, t)
            }
            Turn::Half => (16.0 - u[iu] - shrink(far_u), 16.0 - v[iv] - shrink(far_v)),
            Turn::Quarter if face < 2 => (v[iv], 16.0 - u[iu]),
            Turn::ThreeQuarter if face < 2 => (16.0 - v[iv], u[iu]),
            Turn::Quarter => (16.0 - v[1 - iv], 16.0 - u[if backwards { 1 - iu } else { iu }]),
            Turn::ThreeQuarter => (v[1 - iv], u[if backwards { 1 - iu } else { iu }]),
        };
        [((tu + s) / 256.0) as f32, ((tv + t) / 256.0) as f32]
    })
}

/// A flat tile's texture edges: `[u0, u1, v0, v1]`, rounded the way sheet-like blocks do.
fn sheet_uv(tile: u8) -> [f32; 4] {
    let (u, v) = (f32::from(tile & 15) * 16.0, f32::from(tile & 0xf0));
    [u / 256.0, (u + 15.99) / 256.0, v / 256.0, (v + 15.99) / 256.0]
}

fn pack(rgb: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = rgb.map(|v| (v * 255.0) as u8); // cuts, saturates
    [r, g, b, 255]
}

fn gray(v: f32) -> [f32; 3] {
    [v; 3]
}

fn scale(c: [f32; 3], f: f32) -> [f32; 3] {
    c.map(|v| v * f)
}

/// Offset from a block coordinate after adding `parts` to it in single precision. Beta places some thin blocks this
/// way, so they shift slightly far from the origin.
fn rounded(at: i32, parts: &[f32]) -> f64 {
    f64::from(parts.iter().fold(at as f32, |sum, p| sum + p)) - f64::from(at)
}

fn widen(b: [f32; 6]) -> [f64; 6] {
    b.map(f64::from)
}

pub struct Mesher<'a, V: BlockView> {
    view: &'a V,
    options: Options,
    origin: [i32; 3],
    /// Draw every face with this tile: the block breaking overlay.
    tile_override: Option<u8>,
    /// Keep faces that touch neighbours (moving pistons).
    all_faces: bool,
    pub out: Vec<PackedVertex>,
}

/// The block being meshed.
#[derive(Copy, Clone)]
struct At {
    id: u8,
    meta: u8,
    x: i32,
    y: i32,
    z: i32,
}

impl<'a, V: BlockView> Mesher<'a, V> {
    pub fn new(view: &'a V, options: Options, origin: [i32; 3]) -> Self {
        Self { view, options, origin, tile_override: None, all_faces: false, out: Vec::new() }
    }

    /// Adds the block at a position. Returns whether it drew anything.
    pub fn block(&mut self, x: i32, y: i32, z: i32) -> bool {
        let id = self.view.id(x, y, z);
        self.block_as(id, self.view.meta(x, y, z), x, y, z)
    }

    /// The same shape covered with one tile, for the breaking overlay.
    pub fn block_with_tile(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        self.tile_override = Some(tile);
        let drew = self.block(x, y, z);
        self.tile_override = None;
        drew
    }

    /// Draws a piston base with its arm out, or a head with a full or half arm, showing hidden faces too.
    /// Moving pistons use this while the block itself is only a placeholder.
    pub fn moving_piston(&mut self, id: u8, meta: u8, x: i32, y: i32, z: i32, long_arm: bool) {
        self.all_faces = true;
        let at = At { id, meta, x, y, z };
        if info::shape(id) == Shape::PistonHead {
            self.piston_head(at, long_arm);
        } else {
            self.piston(at, true);
        }
        self.all_faces = false;
    }

    /// Any block with the faces that touch neighbours too, as it looks while a piston moves it.
    pub fn moving_block(&mut self, id: u8, meta: u8, x: i32, y: i32, z: i32) {
        self.all_faces = true;
        self.block_as(id, meta, x, y, z);
        self.all_faces = false;
    }

    /// Covers everything meshed from now on with one tile.
    pub fn set_tile(&mut self, tile: Option<u8>) {
        self.tile_override = tile;
    }

    /// Any block with all its faces, as falling sand and carried blocks need.
    pub fn block_as(&mut self, id: u8, meta: u8, x: i32, y: i32, z: i32) -> bool {
        let start = self.out.len();
        let at = At { id, meta, x, y, z };
        match info::shape(id) {
            Shape::None => {}
            Shape::Cube => self.cube(at, cube_bounds(self.view, at)),
            Shape::Cross => self.cross(at),
            Shape::Torch => self.torch_block(at),
            Shape::Fire => self.fire(at),
            Shape::Fluid => self.fluid(at),
            Shape::Wire => self.wire(at),
            Shape::Crops => self.crops(at),
            Shape::Door => self.door(at),
            Shape::Ladder => self.ladder(at),
            Shape::Rail => self.rail(at),
            Shape::Stairs => self.stairs(at),
            Shape::Fence => self.fence(at),
            Shape::Lever => self.lever(at),
            Shape::Cactus => self.cactus(at),
            Shape::Bed => self.bed(at),
            Shape::Repeater => self.repeater(at),
            Shape::Piston => self.piston(at, false),
            Shape::PistonHead => self.piston_head(at, true),
        }
        self.out.len() > start
    }

    // ---- lookups ----

    /// Brightness of a cell as seen by a block that may glow itself.
    fn light(&self, at: At, x: i32, y: i32, z: i32) -> f32 {
        let table = self.view.brightness_table();
        let here = table[self.view.light(x, y, z) as usize];
        match info::fluid(at.id) {
            Some(_) => here.max(table[self.view.light(x, y + 1, z) as usize]),
            // stairs answer for the block they are made of
            None => table[self.view.light(x, y, z).max(info::emission(at.id)) as usize],
        }
    }

    fn own_light(&self, at: At) -> f32 {
        self.light(at, at.x, at.y, at.z)
    }

    /// Full brightness for blocks that glow, else the light in their cell.
    fn glow_or_light(&self, at: At) -> f32 {
        if info::emission(at.id) > 0 {
            1.0
        } else {
            self.own_light(at)
        }
    }

    fn tint(&self, at: At) -> [f32; 3] {
        let c = match at.id {
            2 => self.view.grass_color(at.x, at.z),
            18 if at.meta & 1 == 1 => SPRUCE,
            18 if at.meta & 2 == 2 => BIRCH,
            18 => self.view.foliage_color(at.x, at.z),
            31 if at.meta != 0 => {
                let (dx, dz) = tall_grass_sample(at.x, at.y, at.z);
                self.view.grass_color(at.x + dx, at.z + dz)
            }
            _ => [255; 3],
        };
        let c = c.map(|v| f32::from(v) / 255.0);
        if self.options.anaglyph { anaglyph::mix(c) } else { c }
    }

    fn tile(&self, at: At, face: usize) -> Tile {
        match self.tile_override {
            Some(t) => Tile { index: t, ..self.world_tile(at, face) },
            None => self.world_tile(at, face),
        }
    }

    fn world_tile(&self, at: At, face: usize) -> Tile {
        info::world_tile(self.view, at.id, (at.x, at.y, at.z), face as u8, at.meta, self.options.fancy)
    }

    /// Tile of a sheet-like block.
    fn sheet_tile(&self, at: At, face: u8) -> u8 {
        self.tile_override.unwrap_or_else(|| info::tile(at.id, face, at.meta, self.options.fancy).index)
    }

    fn opaque(&self, x: i32, y: i32, z: i32) -> bool {
        info::opaque(self.view.id(x, y, z), self.options.fancy)
    }

    /// Whether a face is visible past the neighbour behind it.
    fn face_visible(&self, at: At, face: usize, bounds: &[f64; 6]) -> bool {
        self.all_faces || self.face_open(at, face, bounds)
    }

    fn face_open(&self, at: At, face: usize, bounds: &[f64; 6]) -> bool {
        let [dx, dy, dz] = STEP[face];
        let (x, y, z) = (at.x + dx, at.y + dy, at.z + dz);
        let neighbour = self.view.id(x, y, z);
        let plain = || {
            let inset = match face {
                0 => bounds[1] > 0.0,
                1 => bounds[4] < 1.0,
                2 => bounds[2] > 0.0,
                3 => bounds[5] < 1.0,
                4 => bounds[0] > 0.0,
                _ => bounds[3] < 1.0,
            };
            inset || !info::opaque(neighbour, self.options.fancy)
        };
        match at.id {
            8..=11 => {
                const ICE: u8 = 79;
                info::fluid(neighbour) != info::fluid(at.id) && neighbour != ICE && (face == 1 || plain())
            }
            18 => (self.options.fancy || neighbour != 18) && plain(),
            20 | 79 => neighbour != at.id && plain(),
            43 | 44 => face == 1 || (plain() && (face == 0 || neighbour != at.id)),
            78 => face == 1 || plain(),
            90 => self.portal_face(neighbour, x, y, z, face),
            93 | 94 => face > 1,
            _ => plain(),
        }
    }

    fn portal_face(&self, neighbour: u8, x: i32, y: i32, z: i32, face: usize) -> bool {
        const PORTAL: u8 = 90;
        if neighbour == PORTAL {
            return false;
        }
        let portal = |dx, dz| self.view.id(x + dx, y, z + dz) == PORTAL;
        // the frame edge of a sheet exactly one block thick
        let edge = |dx: i32, dz: i32| portal(dx, dz) && !portal(dx * 2, dz * 2);
        match face {
            4 | 5 => edge(-1, 0) || edge(1, 0),
            2 | 3 => edge(0, -1) || edge(0, 1),
            _ => false,
        }
    }

    // ---- output ----

    fn vertex(&mut self, at: At, p: [f64; 3], uv: [f32; 2], color: [u8; 4]) {
        let base = [at.x - self.origin[0], at.y - self.origin[1], at.z - self.origin[2]];
        let pos = [0, 1, 2].map(|i| (f64::from(base[i]) + p[i]) as f32);
        self.out.push(PackedVertex { pos, uv, color });
    }

    /// A quad from its corners in order, with `uv` naming each corner's texture position.
    fn quad(&mut self, at: At, p: [[f64; 3]; 4], uv: [[f32; 2]; 4], color: [f32; 3]) {
        let color = pack(color);
        for i in 0..4 {
            self.vertex(at, p[i], uv[i], color);
        }
    }

    /// An upright or leaning sheet running from side `a` to side `b`: each is (top corner, bottom corner).
    fn sheet(&mut self, at: At, a: [[f64; 3]; 2], b: [[f64; 3]; 2], [ua, ub, v0, v1]: [f32; 4], color: [f32; 3]) {
        self.quad(at, [a[0], a[1], b[1], b[0]], [[ua, v0], [ua, v1], [ub, v1], [ub, v0]], color);
    }

    /// One face of a box, corners coloured separately.
    fn face(&mut self, at: At, face: usize, bounds: &[f64; 6], tile: Tile, turn: Turn, inset: f64, colors: [[f32; 3]; 4]) {
        let uv = face_uv(face, bounds, tile, turn);
        let shift = STEP[face].map(|s| f64::from(-s) * inset);
        for (i, (_, ends)) in FACES[face].iter().enumerate() {
            let p = [0, 1, 2].map(|a| bounds[if ends[a] { a + 3 } else { a }] + shift[a]);
            self.vertex(at, p, uv[i], pack(colors[i]));
        }
    }

    // ---- boxes ----

    /// The standard block: a box with culled, shaded, tinted faces.
    fn cube(&mut self, at: At, bounds: [f32; 6]) {
        self.turned_cube(at, bounds, [Turn::None; 6]);
    }

    fn turned_cube(&mut self, at: At, bounds: [f32; 6], turns: [Turn; 6]) {
        const GRASS: u8 = 2;
        let bounds = widen(bounds);
        let tint = self.tint(at);
        let grass_like = self.options.smooth
            && (self.tile_override.is_some() || info::tile(at.id, 2, at.meta, self.options.fancy).index == GRASS_SIDE);
        for face in 0..6 {
            if !self.face_visible(at, face, &bounds) {
                continue;
            }
            let light = if self.options.smooth {
                self.corner_light(at, face)
            } else {
                [self.flat_light(at, face, &bounds); 4]
            };
            let tile = self.tile(at, face);
            let tinted = face == 1 || !(at.id == GRASS || grass_like);
            let base = if tinted { scale(tint, SHADE[face]) } else { gray(SHADE[face]) };
            let colors = light.map(|l| scale(base, l));
            self.face(at, face, &bounds, tile, turns[face], 0.0, colors);
            if face > 1 && tile.index == GRASS_SIDE && self.tile_override.is_none() {
                let colors = colors.map(|c| [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2]]);
                self.face(at, face, &bounds, GRASS_SIDE_TINTED.into(), turns[face], 0.0, colors);
            }
        }
    }

    /// Flat lighting: the cell in front of the face, or the block's own cell when the face lies inside it.
    fn flat_light(&self, at: At, face: usize, bounds: &[f64; 6]) -> f32 {
        let inside = match face {
            0 => false,
            1 => bounds[4] != 1.0 && info::fluid(at.id).is_none(),
            2 => bounds[2] > 0.0,
            3 => bounds[5] < 1.0,
            4 => bounds[0] > 0.0,
            _ => bounds[3] < 1.0,
        };
        if inside {
            return self.own_light(at);
        }
        let [dx, dy, dz] = STEP[face];
        self.light(at, at.x + dx, at.y + dy, at.z + dz)
    }

    /// Smooth lighting: each corner averages the four cells that meet there in front of the face. A corner cell
    /// hidden behind two blocking edges counts as one of those edges.
    fn corner_light(&self, at: At, face: usize) -> [f32; 4] {
        let step = STEP[face];
        let front = [at.x + step[0], at.y + step[1], at.z + step[2]];
        let normal = face_axis(face);
        // the edge along this axis stands in for a hidden corner
        let (first, second) = match normal {
            0 => (2, 1),
            1 => (0, 2),
            _ => (0, 1),
        };
        let light = |p: [i32; 3]| self.light(at, p[0], p[1], p[2]);
        let through = |p: [i32; 3]| info::lets_corner_light_through(self.view.id(p[0], p[1], p[2]));
        let center = light(front);
        let mut out = [0.0; 4];
        for (i, (_, ends)) in FACES[face].iter().enumerate() {
            let toward = |axis: usize, mut p: [i32; 3]| {
                p[axis] += if ends[axis] { 1 } else { -1 };
                p
            };
            let (a, b) = (toward(first, front), toward(second, front));
            let (la, lb) = (light(a), light(b));
            let corner = if through(a) || through(b) { light(toward(second, a)) } else { la };
            out[i] = sum_in_order(normal, (ends[first], ends[second]), [center, la, lb, corner]) / 4.0;
        }
        out
    }

    fn cactus(&mut self, at: At) {
        let bounds = widen(FULL);
        for face in 0..6 {
            if !self.face_visible(at, face, &bounds) {
                continue;
            }
            let color = gray(SHADE[face] * self.flat_light(at, face, &bounds));
            let inset = if face > 1 { 0.0625 } else { 0.0 };
            self.face(at, face, &bounds, self.tile(at, face), Turn::None, inset, [color; 4]);
        }
    }

    fn door(&mut self, at: At) {
        let bounds = widen(match info::door_side(at.meta) {
            0 => [0.0, 0.0, 0.0, 1.0, 1.0, 0.1875],
            1 => [1.0 - 0.1875, 0.0, 0.0, 1.0, 1.0, 1.0],
            2 => [0.0, 0.0, 1.0 - 0.1875, 1.0, 1.0, 1.0],
            _ => [0.0, 0.0, 0.0, 0.1875, 1.0, 1.0],
        });
        for face in 0..6 {
            let color = gray(SHADE[face] * self.flat_light(at, face, &bounds));
            self.face(at, face, &bounds, self.tile(at, face), Turn::None, 0.0, [color; 4]);
        }
    }

    fn stairs(&mut self, at: At) {
        let halves: [[f32; 6]; 2] = match at.meta {
            0 => [[0.0, 0.0, 0.0, 0.5, 0.5, 1.0], [0.5, 0.0, 0.0, 1.0, 1.0, 1.0]],
            1 => [[0.0, 0.0, 0.0, 0.5, 1.0, 1.0], [0.5, 0.0, 0.0, 1.0, 0.5, 1.0]],
            2 => [[0.0, 0.0, 0.0, 1.0, 0.5, 0.5], [0.0, 0.0, 0.5, 1.0, 1.0, 1.0]],
            3 => [[0.0, 0.0, 0.0, 1.0, 1.0, 0.5], [0.0, 0.0, 0.5, 1.0, 0.5, 1.0]],
            _ => return,
        };
        for half in halves {
            self.cube(at, half);
        }
    }

    fn fence(&mut self, at: At) {
        self.cube(at, [0.375, 0.0, 0.375, 0.625, 1.0, 0.625]);
        let joins = |dx, dz| self.view.id(at.x + dx, at.y, at.z + dz) == at.id;
        let (west, east, north, south) = (joins(-1, 0), joins(1, 0), joins(0, -1), joins(0, 1));
        let along_z = north || south;
        // a lone post still gets a stub along x
        let along_x = west || east || !along_z;
        let from = |open: bool| if open { 0.0 } else { 0.4375 };
        let to = |open: bool| if open { 1.0 } else { 0.5625 };
        for (low, high) in [(0.75, 0.9375), (0.375, 0.5625)] {
            if along_x {
                self.cube(at, [from(west), low, 0.4375, to(east), high, 0.5625]);
            }
            if along_z {
                self.cube(at, [0.4375, low, from(north), 0.5625, high, to(south)]);
            }
        }
    }

    // ---- sheets ----

    fn cross(&mut self, at: At) {
        const TALL_GRASS: u8 = 31;
        let color = scale(self.tint(at), self.own_light(at));
        let mut shift = [0.0; 3];
        if at.id == TALL_GRASS {
            let h = scramble(
                i64::from(at.x.wrapping_mul(3129871)) ^ i64::from(at.z).wrapping_mul(116129781) ^ i64::from(at.y),
            );
            let part = |bits: u32| f64::from((h >> bits & 15) as f32 / 15.0);
            shift = [(part(16) - 0.5) * 0.5, (part(20) - 1.0) * 0.2, (part(24) - 0.5) * 0.5];
        }
        let uv = sheet_uv(self.sheet_tile(at, 0));
        let r = f64::from(0.45f32);
        let post = |sx: f64, sz: f64| {
            let (x, z) = (0.5 + sx * r + shift[0], 0.5 + sz * r + shift[2]);
            [[x, 1.0 + shift[1], z], [x, shift[1], z]]
        };
        for (sx, sz) in [(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] {
            self.sheet(at, post(sx, sz), post(-sx, -sz), uv, color);
        }
    }

    fn crops(&mut self, at: At) {
        let color = gray(self.own_light(at));
        let uv = sheet_uv(self.sheet_tile(at, 0));
        let (bottom, top) = (-0.0625, 0.9375);
        let post = |x: f64, z: f64| [[x, top, z], [x, bottom, z]];
        for (offset, flipped) in [(0.25, false), (0.75, true)] {
            let (a, b) = if flipped { (1.0, 0.0) } else { (0.0, 1.0) };
            self.sheet(at, post(offset, a), post(offset, b), uv, color);
            self.sheet(at, post(offset, b), post(offset, a), uv, color);
        }
        for (offset, flipped) in [(0.25, false), (0.75, true)] {
            let (a, b) = if flipped { (1.0, 0.0) } else { (0.0, 1.0) };
            self.sheet(at, post(a, offset), post(b, offset), uv, color);
            self.sheet(at, post(b, offset), post(a, offset), uv, color);
        }
    }

    fn torch_block(&mut self, at: At) {
        let color = gray(self.glow_or_light(at));
        // wall torches move towards the wall and lean away from it
        let tilt = f64::from(0.4f32);
        let near = 0.5 - tilt;
        let up = f64::from(0.2f32);
        let (offset, lean) = match at.meta {
            1 => ([-near, up, 0.0], (-tilt, 0.0)),
            2 => ([near, up, 0.0], (tilt, 0.0)),
            3 => ([0.0, up, -near], (0.0, -tilt)),
            4 => ([0.0, up, near], (0.0, tilt)),
            _ => ([0.0; 3], (0.0, 0.0)),
        };
        self.torch(at, offset, lean, color);
    }

    /// A torch whose foot is moved by `lean`: a small cap and four full sheets.
    fn torch(&mut self, at: At, offset: [f64; 3], (lx, lz): (f64, f64), color: [f32; 3]) {
        let uv = sheet_uv(self.sheet_tile(at, 0));
        let [u0, _, v0, _] = uv.map(f64::from);
        let (x, y, z) = (0.5 + offset[0], offset[1], 0.5 + offset[2]);
        let (half, tip) = (0.0625, 0.625);
        let (cx, cz) = (x + lx * (1.0 - tip), z + lz * (1.0 - tip));
        let (ua, ub) = ((u0 + 0.02734375) as f32, (u0 + 0.03515625) as f32);
        let (va, vb) = ((v0 + 0.0234375) as f32, (v0 + 0.03125) as f32);
        let cap = |sx: f64, sz: f64| [cx + sx * half, y + tip, cz + sz * half];
        self.quad(
            at,
            [cap(-1.0, -1.0), cap(-1.0, 1.0), cap(1.0, 1.0), cap(1.0, -1.0)],
            [[ua, va], [ua, vb], [ub, vb], [ub, va]],
            color,
        );
        let post = |px: f64, pz: f64| [[px, y + 1.0, pz], [px + lx, y, pz + lz]];
        let sides = [
            ((x - half, z - 0.5), (x - half, z + 0.5)),
            ((x + half, z + 0.5), (x + half, z - 0.5)),
            ((x - 0.5, z + half), (x + 0.5, z + half)),
            ((x + 0.5, z - half), (x - 0.5, z - half)),
        ];
        for (a, b) in sides {
            self.sheet(at, post(a.0, a.1), post(b.0, b.1), uv, color);
        }
    }

    fn fire(&mut self, at: At) {
        let color = gray(self.own_light(at));
        let first = self.sheet_tile(at, 0);
        let upper = sheet_uv(first);
        let rows = [upper, [upper[0], upper[1], upper[2] + 0.0625, upper[3] + 0.0625]];
        let flip = |[a, b, c, d]: [f32; 4]| [b, a, c, d];
        let height = rounded(at.y, &[1.4]);
        let burns = |dx: i32, dy: i32, dz: i32| info::flammable(self.view.id(at.x + dx, at.y + dy, at.z + dz));

        if info::solid_cube(self.view.id(at.x, at.y - 1, at.z)) || burns(0, -1, 0) {
            // eight sheets: an inner pair crossing towards the middle and an outer pair hugging the edges
            let along_z = |top: f64, bottom: f64, z: f64| [[top, height, z], [bottom, 0.0, z]];
            let along_x = |top: f64, bottom: f64, x: f64| [[x, height, top], [x, 0.0, bottom]];
            let put = |this: &mut Self, z: bool, top: f64, bottom: f64, from: f64, uv: [f32; 4]| {
                let to = 1.0 - from;
                if z {
                    this.sheet(at, along_z(top, bottom, from), along_z(top, bottom, to), uv, color);
                } else {
                    this.sheet(at, along_x(top, bottom, from), along_x(top, bottom, to), uv, color);
                }
            };
            put(self, true, 0.5 - 0.3, 0.5 + 0.2, 1.0, flip(rows[0]));
            put(self, true, 0.5 + 0.3, 0.5 - 0.2, 0.0, flip(rows[0]));
            put(self, false, 0.5 + 0.3, 0.5 - 0.2, 1.0, flip(rows[1]));
            put(self, false, 0.5 - 0.3, 0.5 + 0.2, 0.0, flip(rows[1]));
            put(self, true, 0.5 - 0.4, 0.0, 0.0, rows[1]);
            put(self, true, 0.5 + 0.4, 1.0, 1.0, rows[1]);
            put(self, false, 0.5 + 0.4, 1.0, 0.0, rows[0]);
            put(self, false, 0.5 - 0.4, 0.0, 1.0, rows[0]);
            return;
        }

        let odd = (at.x + at.y + at.z) & 1 == 1;
        let mut uv = rows[usize::from(odd)];
        if (at.x / 2 + at.y / 2 + at.z / 2) & 1 == 1 {
            uv = flip(uv);
        }
        let (foot, top) = (rounded(at.y, &[0.0625]), rounded(at.y, &[1.4, 0.0625]));
        const LEAN: f32 = 0.2;
        let (low, high) = (|c: i32| rounded(c, &[LEAN]), |c: i32| rounded(c, &[1.0, -LEAN]));
        // sheets on burning walls, visible from both sides: direction, then top and bottom of both ends
        let walls: [((i32, i32), [[f64; 2]; 2], [[f64; 2]; 2]); 4] = [
            ((-1, 0), [[low(at.x), 1.0], [0.0, 1.0]], [[low(at.x), 0.0], [0.0, 0.0]]),
            ((1, 0), [[high(at.x), 1.0], [1.0, 1.0]], [[high(at.x), 0.0], [1.0, 0.0]]),
            ((0, -1), [[0.0, low(at.z)], [0.0, 0.0]], [[1.0, low(at.z)], [1.0, 0.0]]),
            ((0, 1), [[0.0, high(at.z)], [0.0, 1.0]], [[1.0, high(at.z)], [1.0, 1.0]]),
        ];
        for ((dx, dz), a, b) in walls {
            if !burns(dx, 0, dz) {
                continue;
            }
            let post = |[t, b]: [[f64; 2]; 2]| [[t[0], top, t[1]], [b[0], foot, b[1]]];
            let outward = [(a, b, flip(uv)), (b, a, uv)];
            let order = if dx == 1 || dz == 1 { [1, 0] } else { [0, 1] };
            for i in order {
                let (from, to, uv) = outward[i];
                self.sheet(at, post(from), post(to), uv, color);
            }
        }

        if burns(0, 1, 0) {
            let drop = 1.0 + rounded(at.y + 1, &[-LEAN]);
            if (at.x + at.y + 1 + at.z) & 1 == 0 {
                let hang = |low: f64, high: f64, z: f64| [[low, drop, z], [high, 1.0, z]];
                self.sheet(at, hang(0.0, 1.0, 0.0), hang(0.0, 1.0, 1.0), flip(rows[0]), color);
                self.sheet(at, hang(1.0, 0.0, 1.0), hang(1.0, 0.0, 0.0), flip(rows[1]), color);
            } else {
                let hang = |low: f64, high: f64, x: f64| [[x, drop, low], [x, 1.0, high]];
                self.sheet(at, hang(1.0, 0.0, 0.0), hang(1.0, 0.0, 1.0), flip(rows[0]), color);
                self.sheet(at, hang(0.0, 1.0, 1.0), hang(0.0, 1.0, 0.0), flip(rows[1]), color);
            }
        }
    }

    fn ladder(&mut self, at: At) {
        let color = gray(self.own_light(at));
        let [u0, u1, v0, v1] = sheet_uv(self.sheet_tile(at, 0));
        let along = if matches!(at.meta, 4 | 5) { at.x } else { at.z };
        let (near, far) = (rounded(along, &[0.05]), rounded(along, &[1.0, -0.05]));
        let point = |x: f64, z: f64| [[x, 1.0, z], [x, 0.0, z]];
        match at.meta {
            5 => self.sheet(at, point(near, 1.0), point(near, 0.0), [u0, u1, v0, v1], color),
            2 => self.sheet(at, point(1.0, far), point(0.0, far), [u0, u1, v0, v1], color),
            4 | 3 => {
                // same sheet, starting at the lower right corner
                let (a, b) =
                    if at.meta == 4 { (point(far, 1.0), point(far, 0.0)) } else { (point(1.0, near), point(0.0, near)) };
                self.quad(at, [a[1], a[0], b[0], b[1]], [[u1, v1], [u1, v0], [u0, v0], [u0, v1]], color);
            }
            _ => {}
        }
    }

    // ---- flat on the ground ----

    fn rail(&mut self, at: At) {
        const CURVED: u8 = 66;
        let shape = if at.id == CURVED { at.meta } else { at.meta & 7 };
        let color = gray(self.own_light(at));
        let [u0, u1, v0, v1] = sheet_uv(self.sheet_tile(at, 0));
        let ring = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]];
        let turn = match shape {
            1 | 2 | 3 | 7 => 1,
            8 => 2,
            9 => 3,
            _ => 0,
        };
        let raised = |i: usize| match shape {
            2 | 4 => i == 0 || i == 3,
            3 | 5 => i == 1 || i == 2,
            _ => false,
        };
        let p = [0, 1, 2, 3].map(|i| {
            let [x, z] = ring[(i + turn) % 4];
            [x, if raised(i) { 1.0625 } else { 0.0625 }, z]
        });
        let uv = [[u1, v0], [u1, v1], [u0, v1], [u0, v0]];
        self.quad(at, p, uv, color);
        self.quad(at, [p[3], p[2], p[1], p[0]], [uv[3], uv[2], uv[1], uv[0]], color);
    }

    fn repeater(&mut self, at: At) {
        self.cube(at, [0.0, 0.0, 0.0, 1.0, 0.125, 1.0]);
        let mut light = self.own_light(at);
        if info::emission(at.id) > 0 {
            light = (light + 1.0) * 0.5;
        }
        let color = gray(light);
        let (dir, delay) = (usize::from(at.meta & 3), at.meta >> 2 & 3);
        // unit step from the middle towards the output
        let (sx, sz) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][dir];
        let slide = 0.0625 - 0.125 * f64::from(delay);
        for along in [slide, 0.3125] {
            self.torch(at, [sx * along, -0.1875, sz * along], (0.0, 0.0), color);
        }
        // the breaking overlay leaves this face alone
        let [u0, u1, v0, v1] = sheet_uv(self.world_tile(at, 1).index);
        let ring = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
        let p = [0, 1, 2, 3].map(|i| {
            let [x, z] = ring[(i + 4 - dir) % 4];
            [x, 0.125, z]
        });
        self.quad(at, p, [[u0, v0], [u0, v1], [u1, v1], [u1, v0]], color);
    }

    fn wire(&mut self, at: At) {
        const WIRE: u8 = 55;
        let light = self.own_light(at);
        let power = f32::from(at.meta) / 15.0;
        let red = if at.meta == 0 { 0.3 } else { power * 0.6 + 0.4 };
        let tone = [red, power * power * 0.7 - 0.5, power * power * 0.6 - 0.7].map(|c: f32| light * c.max(0.0));

        // west, east, north, south
        let sides = [((-1, 0), 1u8), ((1, 0), 3), ((0, -1), 2), ((0, 1), 0)];
        let solid = |dx: i32, dy: i32, dz: i32| info::solid_cube(self.view.id(at.x + dx, at.y + dy, at.z + dz));
        let connects = |dx: i32, dy: i32, dz: i32, side: Option<u8>| {
            let (x, y, z) = (at.x + dx, at.y + dy, at.z + dz);
            info::wire_connects(self.view.id(x, y, z), self.view.meta(x, y, z), side)
        };
        let covered = solid(0, 1, 0);
        let [west, east, north, south] = sides.map(|((dx, dz), side)| {
            connects(dx, 0, dz, Some(side))
                || (!solid(dx, 0, dz) && connects(dx, -1, dz, None))
                || (!covered && solid(dx, 0, dz) && connects(dx, 1, dz, None))
        });

        let tile = self.sheet_tile(at, 1);
        let [mut u0, mut u1, mut v0, mut v1] = sheet_uv(tile).map(f64::from);
        let [line_u0, line_u1, line_v0, line_v1] = {
            let x = f32::from((tile & 15) * 16) + 16.0;
            let y = f32::from(tile & 0xf0);
            [x / 256.0, (x + 15.99) / 256.0, y / 256.0, (y + 15.99) / 256.0].map(f64::from)
        };
        let (mut x0, mut x1, mut z0, mut z1) = (0.0, 1.0, 0.0, 1.0);
        let along_x = (west || east) && !north && !south;
        let along_z = (north || south) && !west && !east;
        if along_x || along_z {
            [u0, u1, v0, v1] = [line_u0, line_u1, line_v0, line_v1];
        } else if west || east || north || south {
            // trim the arms of the cross that lead nowhere
            let (arm, texels) = (0.3125, 0.01953125);
            if !west {
                x0 += arm;
                u0 += texels;
            }
            if !east {
                x1 -= arm;
                u1 -= texels;
            }
            if !north {
                z0 += arm;
                v0 += texels;
            }
            if !south {
                z1 -= arm;
                v1 -= texels;
            }
        }
        // every piece is drawn twice: tinted line, then the untinted highlight one row further down
        let mut twice = |this: &mut Self, p: [[f64; 3]; 4], uv: [[f64; 2]; 4]| {
            for (row, color) in [(0.0, tone), (0.0625, gray(light))] {
                this.quad(at, p, uv.map(|[u, v]| [u as f32, (v + row) as f32]), color);
            }
        };
        let y = 0.015625;
        let flat = [[x1, y, z1], [x1, y, z0], [x0, y, z0], [x0, y, z1]];
        let uv = if along_z {
            [[u1, v1], [u0, v1], [u0, v0], [u1, v0]]
        } else {
            [[u1, v1], [u1, v0], [u0, v0], [u0, v1]]
        };
        twice(self, flat, uv);

        if covered {
            return;
        }
        let ([u0, u1], [v0, v1]) = ([line_u0, line_u1], [line_v0, line_v1]);
        let top = rounded(at.y, &[1.0, 0.021875]);
        let (near, far) = (0.015625, 1.0 - 0.015625);
        for (i, ((dx, dz), _)) in sides.into_iter().enumerate() {
            if !solid(dx, 0, dz) || self.view.id(at.x + dx, at.y + 1, at.z + dz) != WIRE {
                continue;
            }
            let (high, low) = (|x: f64, z: f64| [x, top, z], |x: f64, z: f64| [x, 0.0, z]);
            let (p, start_high) = match i {
                0 => ([high(near, 1.0), low(near, 1.0), low(near, 0.0), high(near, 0.0)], true),
                1 => ([low(far, 1.0), high(far, 1.0), high(far, 0.0), low(far, 0.0)], false),
                2 => ([low(1.0, near), high(1.0, near), high(0.0, near), low(0.0, near)], false),
                _ => ([high(1.0, far), low(1.0, far), low(0.0, far), high(0.0, far)], true),
            };
            let uv = if start_high {
                [[u1, v0], [u0, v0], [u0, v1], [u1, v1]]
            } else {
                [[u0, v1], [u1, v1], [u1, v0], [u0, v0]]
            };
            twice(self, p, uv);
        }
    }

    // ---- fluids ----

    /// Surface height at the north-west corner of a column, averaged over the four columns that share it.
    fn fluid_height(&self, kind: Fluid, x: i32, y: i32, z: i32) -> f32 {
        let (mut weight, mut missing) = (0, 0.0f32);
        for i in 0..4 {
            let (cx, cz) = (x - (i & 1), z - (i >> 1 & 1));
            if info::fluid(self.view.id(cx, y + 1, cz)) == Some(kind) {
                return 1.0;
            }
            let id = self.view.id(cx, y, cz);
            if info::fluid(id) == Some(kind) {
                let level = self.view.meta(cx, y, cz);
                let gap = info::fluid_gap(level);
                if level >= 8 || level == 0 {
                    // sources and falling fluid pull the corner up
                    missing += gap * 10.0;
                    weight += 10;
                }
                missing += gap;
                weight += 1;
            } else if !info::material_solid(id) {
                missing += 1.0;
                weight += 1;
            }
        }
        1.0 - missing / weight as f32
    }

    fn fluid(&mut self, at: At) {
        let Some(kind) = info::fluid(at.id) else { return };
        let full = widen(FULL);
        // a fluid closed in on all sides stays hidden even when every face is asked for
        if !(0..6).any(|face| self.face_open(at, face, &full)) {
            return;
        }
        let visible = [0, 1, 2, 3, 4, 5].map(|face| self.face_visible(at, face, &full));
        let height = |dx, dz| self.fluid_height(kind, at.x + dx, at.y, at.z + dz);
        // corners in ring order: north-west, south-west, south-east, north-east
        let [nw, sw, se, ne] = [height(0, 0), height(0, 1), height(1, 1), height(1, 0)];
        let level = |h: f32| rounded(at.y, &[h]);

        if visible[1] {
            let angle = flow_angle(self.view, kind, at.x, at.y, at.z);
            let (still, flowing) = (self.world_tile(at, 1).index, self.world_tile(at, 2).index);
            // the flowing texture spans two tiles, so it turns around the shared corner
            let (tile, middle) = if angle.is_some() { (flowing, 16.0) } else { (still, 8.0) };
            let (tu, tv) = tile_origin(tile);
            let (cu, cv) = ((tu + middle) / 256.0, (tv + middle) / 256.0);
            let angle = angle.unwrap_or(0.0);
            let s = f64::from(sin(angle) * 8.0 / 256.0);
            let c = f64::from(cos(angle) * 8.0 / 256.0);
            let color = gray(self.own_light(at));
            self.quad(
                at,
                [
                    [0.0, level(nw), 0.0],
                    [0.0, level(sw), 1.0],
                    [1.0, level(se), 1.0],
                    [1.0, level(ne), 0.0],
                ],
                [
                    [(cu - c - s) as f32, (cv - c + s) as f32],
                    [(cu - c + s) as f32, (cv + c + s) as f32],
                    [(cu + c + s) as f32, (cv + c - s) as f32],
                    [(cu + c - s) as f32, (cv - c - s) as f32],
                ],
                color,
            );
        }
        if visible[0] {
            let color = gray(SHADE[0] * self.light(at, at.x, at.y - 1, at.z));
            let tile = self.sheet_tile(at, 0).into();
            self.face(at, 0, &full, tile, Turn::None, 0.0, [color; 4]);
        }
        let sides = [
            (2, nw, ne, [0.0, 0.0], [1.0, 0.0]),
            (3, se, sw, [1.0, 1.0], [0.0, 1.0]),
            (4, sw, nw, [0.0, 1.0], [0.0, 0.0]),
            (5, ne, se, [1.0, 0.0], [1.0, 1.0]),
        ];
        for (face, ha, hb, a, b) in sides {
            if !visible[face] {
                continue;
            }
            let (tu, tv) = tile_origin(self.world_tile(at, face).index);
            let (u0, u1) = ((tu / 256.0) as f32, ((tu + 16.0 - EDGE) / 256.0) as f32);
            let top = |h: f32| (tv as f32 + (1.0 - h) * 16.0) / 256.0;
            let bottom = ((tv + 16.0 - EDGE) / 256.0) as f32;
            let [dx, dy, dz] = STEP[face];
            let color = gray(SHADE[face] * self.light(at, at.x + dx, at.y + dy, at.z + dz));
            self.quad(
                at,
                [[a[0], level(ha), a[1]], [b[0], level(hb), b[1]], [b[0], 0.0, b[1]], [a[0], 0.0, a[1]]],
                [[u0, top(ha)], [u1, top(hb)], [u1, bottom], [u0, bottom]],
                color,
            );
        }
    }

    // ---- composite blocks ----

    fn bed(&mut self, at: At) {
        let bounds = widen([0.0, 0.0, 0.0, 1.0, 0.5625, 1.0]);
        let dir = usize::from(at.meta & 3);
        let head = at.meta & 8 != 0;
        let own = self.own_light(at);

        // underside, raised to the bottom of the mattress
        let mut raised = bounds;
        raised[1] = 0.1875;
        self.face(at, 0, &raised, self.world_tile(at, 0), Turn::None, 0.0, [gray(SHADE[0] * own); 4]);

        // top, turned so the pillow is at the head
        let (tu, tv) = tile_origin(self.world_tile(at, 1).index);
        let (u0, u1) = ((tu / 256.0) as f32, ((tu + 16.0 - EDGE) / 256.0) as f32);
        let (v0, v1) = ((tv / 256.0) as f32, ((tv + 16.0 - EDGE) / 256.0) as f32);
        let ring = [[u0, v1], [u0, v0], [u1, v0], [u1, v1]];
        let turn = [3, 0, 1, 2][dir];
        let uv = [0, 1, 2, 3].map(|i| ring[(i + turn) % 4]);
        let y = bounds[4];
        let color = gray(self.light(at, at.x, at.y + 1, at.z));
        self.quad(at, [[1.0, y, 1.0], [1.0, y, 0.0], [0.0, y, 0.0], [0.0, y, 1.0]], uv, color);

        // sides, except the one that meets the other half
        let joint = info::BED_FACE[if head { dir ^ 2 } else { dir }];
        let mirrored = [5, 3, 4, 2][dir];
        for face in 2..6 {
            if face == usize::from(joint) || !self.face_visible(at, face, &bounds) {
                continue;
            }
            let color = gray(SHADE[face] * self.flat_light(at, face, &bounds));
            let tile = Tile { mirrored: face == mirrored, ..self.tile(at, face) };
            self.face(at, face, &bounds, tile, Turn::None, 0.0, [color; 4]);
        }
    }

    /// Rotation of every face so that the side texture points along `dir`.
    fn piston_turns(dir: u8) -> [Turn; 6] {
        use Turn::{Half, None, Quarter, ThreeQuarter};
        match dir {
            0 => [None, None, Half, Half, Half, Half],
            2 => [None, None, None, None, ThreeQuarter, ThreeQuarter],
            3 => [Half, Half, None, None, Quarter, Quarter],
            4 => [ThreeQuarter, ThreeQuarter, ThreeQuarter, ThreeQuarter, None, None],
            5 => [Quarter, Quarter, Quarter, Quarter, None, None],
            _ => [None; 6],
        }
    }

    fn piston(&mut self, at: At, force_open: bool) {
        let dir = at.meta & 7;
        let bounds = if force_open || at.meta & 8 != 0 {
            match dir {
                0 => [0.0, 0.25, 0.0, 1.0, 1.0, 1.0],
                1 => [0.0, 0.0, 0.0, 1.0, 0.75, 1.0],
                2 => [0.0, 0.0, 0.25, 1.0, 1.0, 1.0],
                3 => [0.0, 0.0, 0.0, 1.0, 1.0, 0.75],
                4 => [0.25, 0.0, 0.0, 1.0, 1.0, 1.0],
                5 => [0.0, 0.0, 0.0, 0.75, 1.0, 1.0],
                _ => FULL,
            }
        } else {
            FULL
        };
        // an open piston shows its inside, which is stored in the open bit
        let at = At { meta: if force_open { at.meta | 8 } else { at.meta }, ..at };
        self.turned_cube(at, bounds, Self::piston_turns(dir));
    }

    fn piston_head(&mut self, at: At, long_arm: bool) {
        let dir = at.meta & 7;
        let plate = match dir {
            0 => [0.0, 0.0, 0.0, 1.0, 0.25, 1.0],
            1 => [0.0, 0.75, 0.0, 1.0, 1.0, 1.0],
            2 => [0.0, 0.0, 0.0, 1.0, 1.0, 0.25],
            3 => [0.0, 0.0, 0.75, 1.0, 1.0, 1.0],
            4 => [0.0, 0.0, 0.0, 0.25, 1.0, 1.0],
            5 => [0.75, 0.0, 0.0, 1.0, 1.0, 1.0],
            _ => return,
        };
        self.turned_cube(at, plate, Self::piston_turns(dir));

        let light = self.own_light(at);
        let length = if long_arm { 1.0 } else { 0.5 };
        let (from, to) = if dir & 1 == 0 { (0.25, 0.25 + length) } else { (0.75 - length, 0.75) };
        let axis = face_axis(dir as usize);
        let (p, q) = (0.375, 0.625);
        // four strips around the arm: two corners in the plane across it, and a shade
        type Strip = ([f64; 2], [f64; 2], f32);
        let strips: [Strip; 4] = match axis {
            1 => [([p, q], [q, q], 0.8), ([q, p], [p, p], 0.8), ([p, p], [p, q], 0.6), ([q, q], [q, p], 0.6)],
            2 => [([p, q], [p, p], 0.6), ([q, p], [q, q], 0.6), ([p, p], [q, p], 0.5), ([q, q], [p, q], 1.0)],
            _ => [([p, q], [p, p], 0.5), ([q, p], [q, q], 1.0), ([p, p], [q, p], 0.6), ([q, q], [p, q], 0.6)],
        };
        let place = |along: f64, [a, b]: [f64; 2]| match axis {
            0 => [along, a, b],
            1 => [a, along, b],
            _ => [a, b, along],
        };
        let (tu, tv) = tile_origin(self.tile_override.unwrap_or(PISTON_ARM));
        let far = ((tu + length * 16.0 - EDGE) / 256.0) as f32;
        let (near, v0) = ((tu / 256.0) as f32, (tv / 256.0) as f32);
        let v1 = ((tv + 4.0 - EDGE) / 256.0) as f32;
        for (a, b, shade) in strips {
            self.quad(
                at,
                [place(to, a), place(from, a), place(from, b), place(to, b)],
                [[far, v0], [near, v0], [near, v1], [far, v1]],
                gray(light * shade),
            );
        }
    }

    fn lever(&mut self, at: At) {
        let mount = at.meta & 7;
        let thrown = at.meta & 8 != 0;
        let (l, w, h) = (0.25f32, 0.1875f32, 0.1875f32);
        let base = match mount {
            5 => [0.5 - w, 0.0, 0.5 - l, 0.5 + w, h, 0.5 + l],
            6 => [0.5 - l, 0.0, 0.5 - w, 0.5 + l, h, 0.5 + w],
            4 => [0.5 - w, 0.5 - l, 1.0 - h, 0.5 + w, 0.5 + l, 1.0],
            3 => [0.5 - w, 0.5 - l, 0.0, 0.5 + w, 0.5 + l, h],
            2 => [1.0 - h, 0.5 - l, 0.5 - w, 1.0, 0.5 + l, 0.5 + w],
            1 => [0.0, 0.5 - l, 0.5 - w, h, 0.5 + l, 0.5 + w],
            _ => cube_bounds(self.view, at),
        };
        let handle = self.sheet_tile(at, 0);
        let outer = self.tile_override;
        self.tile_override = outer.or(Some(COBBLESTONE));
        self.cube(at, base);
        self.tile_override = outer;

        let color = gray(self.glow_or_light(at));
        let half = f64::from(0.0625f32);
        let swing = if thrown { 0.698_131_74 } else { -0.698_131_74f32 };
        let lean = if thrown { -0.0625 } else { 0.0625 };
        const QUARTER: f32 = 1.570_796_4;
        let corner = |i: usize| {
            let x = if matches!(i % 4, 1 | 2) { half } else { -half };
            let z = if i % 4 >= 2 { half } else { -half };
            let mut p = [x, if i >= 4 { 0.625 } else { 0.0 }, z + lean];
            p = turn_x(p, swing);
            match mount {
                6 => p = turn_y(p, QUARTER),
                1..=4 | 0 => {
                    p[1] -= 0.375;
                    p = turn_x(p, QUARTER);
                    p = match mount {
                        3 => turn_y(p, std::f32::consts::PI),
                        2 => turn_y(p, QUARTER),
                        1 => turn_y(p, -QUARTER),
                        _ => p,
                    };
                }
                _ => {}
            }
            [p[0] + 0.5, p[1] + if mount < 5 { 0.5 } else { 0.125 }, p[2] + 0.5]
        };
        let corners: [[f64; 3]; 8] = std::array::from_fn(corner);

        let (u, v) = (f32::from(handle & 15) * 16.0, f32::from(handle & 0xf0));
        let end = [(u + 7.0) / 256.0, (u + 9.0 - 0.01) / 256.0, (v + 6.0) / 256.0, (v + 8.0 - 0.01) / 256.0];
        let side = [end[0], end[1], end[2], (v + 16.0 - 0.01) / 256.0];
        let faces = [[0, 1, 2, 3], [7, 6, 5, 4], [1, 0, 4, 5], [2, 1, 5, 6], [3, 2, 6, 7], [0, 3, 7, 4]];
        for (i, face) in faces.into_iter().enumerate() {
            let [u0, u1, v0, v1] = if i < 2 { end } else { side };
            self.quad(at, face.map(|c| corners[c]), [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], color);
        }
    }
}

fn face_axis(face: usize) -> usize {
    [1, 1, 2, 2, 0, 0][face]
}

/// Adds up the light around a corner. The result is cut to a byte later, so even the last bit of rounding shows,
/// and that depends on the order. `far` tells on which side of the two edge axes the corner lies.
fn sum_in_order(normal: usize, far: (bool, bool), [center, a, b, corner]: [f32; 4]) -> f32 {
    let far = if normal == 2 { (far.0, !far.1) } else { far };
    match (normal, far) {
        (0, (true, true)) => center + a + b + corner,
        (0, (false, true)) => a + center + corner + b,
        (0, (false, false)) => corner + b + a + center,
        (0, (true, false)) => b + corner + center + a,
        (_, (false, true)) => corner + a + b + center,
        (_, (false, false)) => a + corner + center + b,
        (_, (true, false)) => center + b + a + corner,
        (_, (true, true)) => b + center + corner + a,
    }
}

fn turn_x([x, y, z]: [f64; 3], angle: f32) -> [f64; 3] {
    let (c, s) = (f64::from(cos(angle)), f64::from(sin(angle)));
    [x, y * c + z * s, z * c - y * s]
}

fn turn_y([x, y, z]: [f64; 3], angle: f32) -> [f64; 3] {
    let (c, s) = (f64::from(cos(angle)), f64::from(sin(angle)));
    [x * c + z * s, y, z * c - x * s]
}

/// The position hash behind tall grass offsets and colours.
fn scramble(seed: i64) -> i64 {
    seed.wrapping_mul(seed).wrapping_mul(42317861).wrapping_add(seed.wrapping_mul(11))
}

/// Tall grass takes its colour from a column up to 31 blocks away.
pub fn tall_grass_sample(x: i32, y: i32, z: i32) -> (i32, i32) {
    let h = scramble(i64::from(x.wrapping_mul(3129871).wrapping_add(z.wrapping_mul(6129781)).wrapping_add(y)));
    ((h >> 14 & 31) as i32, (h >> 24 & 31) as i32)
}

/// Direction a fluid surface flows in, as a texture angle. `None` when it is still.
pub fn flow_angle(view: &impl BlockView, kind: Fluid, x: i32, y: i32, z: i32) -> Option<f32> {
    let [fx, _, fz] = flow(view, kind, x, y, z);
    (fx != 0.0 || fz != 0.0).then(|| (fz.atan2(fx) - std::f64::consts::FRAC_PI_2) as f32)
}

fn flow(view: &impl BlockView, kind: Fluid, x: i32, y: i32, z: i32) -> [f64; 3] {
    const ICE: u8 = 79;
    let depth = |x: i32, y: i32, z: i32| {
        (info::fluid(view.id(x, y, z)) == Some(kind)).then(|| match view.meta(x, y, z) {
            m if m >= 8 => 0,
            m => i32::from(m),
        })
    };
    let here = depth(x, y, z).unwrap_or(-1);
    let mut sum = [0.0f64; 3];
    for (dx, dz) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
        let (nx, nz) = (x + dx, z + dz);
        let drop = match depth(nx, y, nz) {
            Some(d) => d - here,
            None if info::blocks_movement(view.id(nx, y, nz)) => continue,
            None => match depth(nx, y - 1, nz) {
                Some(d) => d - (here - 8),
                None => continue,
            },
        };
        sum[0] += f64::from(dx * drop);
        sum[2] += f64::from(dz * drop);
    }
    if view.meta(x, y, z) >= 8 {
        // falling next to a wall: pull the surface straight down
        let wall = |dx: i32, dy: i32, dz: i32| {
            let id = view.id(x + dx, y + dy, z + dz);
            info::fluid(id) != Some(kind) && id != ICE && info::material_solid(id)
        };
        let sides = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        if sides.iter().any(|&(dx, dz)| wall(dx, 0, dz) || wall(dx, 1, dz)) {
            sum = normalize(sum);
            sum[1] -= 6.0;
        }
    }
    normalize(sum)
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let len = f64::from((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() as f32);
    if len < 1e-4 {
        [0.0; 3]
    } else {
        v.map(|c| c / len)
    }
}

/// Box of a block that is drawn as a cube.
fn cube_bounds(view: &impl BlockView, at: At) -> [f32; 6] {
    let top = |h: f32| [0.0, 0.0, 0.0, 1.0, h, 1.0];
    let edge = 0.0625f32;
    match at.id {
        44 => top(0.5),
        60 => top(0.9375),
        70 | 72 => {
            let h = if at.meta == 1 { 0.03125 } else { 0.0625 };
            [edge, 0.0, edge, 1.0 - edge, h, 1.0 - edge]
        }
        77 => {
            let depth = if at.meta & 8 != 0 { 0.0625 } else { 0.125 };
            let (low, high, half) = (0.375, 0.625, 0.1875);
            match at.meta & 7 {
                1 => [0.0, low, 0.5 - half, depth, high, 0.5 + half],
                2 => [1.0 - depth, low, 0.5 - half, 1.0, high, 0.5 + half],
                3 => [0.5 - half, low, 0.0, 0.5 + half, high, depth],
                4 => [0.5 - half, low, 1.0 - depth, 0.5 + half, high, 1.0],
                _ => FULL,
            }
        }
        78 => top((2 * (1 + i32::from(at.meta & 7))) as f32 / 16.0),
        90 => {
            const PORTAL: u8 = 90;
            let along_x =
                view.id(at.x - 1, at.y, at.z) == PORTAL || view.id(at.x + 1, at.y, at.z) == PORTAL;
            if along_x {
                [0.0, 0.0, 0.375, 1.0, 1.0, 0.625]
            } else {
                [0.375, 0.0, 0.0, 0.625, 1.0, 1.0]
            }
        }
        92 => {
            let eaten = (1 + i32::from(at.meta) * 2) as f32 / 16.0;
            [eaten, 0.0, edge, 1.0 - edge, 0.5, 1.0 - edge]
        }
        96 => {
            let t = 0.1875f32;
            match (at.meta & 4 != 0, at.meta & 3) {
                (false, _) => top(t),
                (true, 0) => [0.0, 0.0, 1.0 - t, 1.0, 1.0, 1.0],
                (true, 1) => [0.0, 0.0, 0.0, 1.0, 1.0, t],
                (true, 2) => [1.0 - t, 0.0, 0.0, 1.0, 1.0, 1.0],
                (true, _) => [0.0, 0.0, 0.0, t, 1.0, 1.0],
            }
        }
        _ => FULL,
    }
}
