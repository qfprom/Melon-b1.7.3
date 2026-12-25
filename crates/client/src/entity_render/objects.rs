//! Everything that moves but is not alive: dropped items, projectiles, vehicles, paintings, TNT, lightning.

use super::canvas::{packed_normal, Canvas, Paint};
use super::item::{block_face, block_look, cell, draw_block, Stack, ITEM_SHEET, TERRAIN};
use super::living::{fire, relative, shadow};
use super::part::{parts, BoxDef};
use super::tables::{BOAT, MINECART, PAINTINGS};
use super::{block, Span, Surroundings, View};
use crate::render::batch::Blend;
use crate::render::util::quantize;
use melon_core::java_random::JavaRandom;
use melon_core::math_helper::{cos, sin};
use std::f32::consts::PI;

const SNOWBALL: i32 = 332;
const TNT: i32 = 46;
const CHEST: i32 = 54;
const FURNACE: i32 = 61;
const STONE_SLAB: i32 = 44;

/// What all of these share. Copy the fields straight from the entity.
#[derive(Copy, Clone, Debug)]
pub struct Body {
    pub pos: Span<[f64; 3]>,
    pub yaw: Span<f32>,
    pub pitch: Span<f32>,
    /// Brightness at the entity, 0 to 1.
    pub light: f32,
    pub burning: bool,
    pub width: f32,
    pub height: f32,
    /// Distance from the bottom of the bounding box up to `pos`.
    pub feet: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            pos: Span::default(),
            yaw: Span::default(),
            pitch: Span::default(),
            light: 1.0,
            burning: false,
            width: 0.6,
            height: 1.8,
            feet: 0.0,
        }
    }
}

impl Body {
    /// Draws at the entity's place, then restores the canvas.
    fn place(&self, c: &mut Canvas, view: &View, f: impl FnOnce(&mut Canvas)) {
        let at = relative(self.pos, view);
        c.scoped(|c| {
            c.paint = Paint::default();
            c.grey(self.light);
            c.translate(at[0] as f32, at[1] as f32, at[2] as f32);
            f(c);
        });
    }
    fn flames(&self, c: &mut Canvas, view: &View) {
        if self.burning {
            fire(c, view, self.pos, self.width, self.height, self.feet);
        }
    }
}

/// A camera-facing square from a texture rectangle `[u0, v0, u1, v1]`, `drop` below its centre line.
fn billboard(c: &mut Canvas, view: &View, uv: [f32; 4], drop: f32, tilt: bool) {
    let [u0, v0, u1, v1] = uv;
    c.turn_y(180.0 - view.yaw);
    if tilt {
        c.turn_x(-view.pitch);
    }
    let (y0, y1) = (-drop, 1.0 - drop);
    c.quad([[-0.5, y0, 0.0, u0, v1], [0.5, y0, 0.0, u1, v1], [0.5, y1, 0.0, u1, v0], [-0.5, y1, 0.0, u0, v0]], packed_normal([0.0, 1.0, 0.0]));
}

#[derive(Copy, Clone, Debug, Default)]
pub struct DroppedItem {
    pub body: Body,
    pub stack: Stack,
    pub age: i32,
    /// Random start of the bob and spin cycle.
    pub phase: f32,
}

/// Bobs and spins. Stacks above 1, 5 and 20 items show 2, 3 and 4 copies.
pub fn dropped_item(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &DroppedItem) {
    let mut rand = JavaRandom::new(187);
    let mut scatter = |spread: f32| -> [f32; 3] { std::array::from_fn(|_| (rand.next_f32() * 2.0 - 1.0) * spread) };
    let copies = 1 + [1, 5, 20].iter().filter(|&&n| e.stack.count > n).count();
    let time = e.age as f32 + view.partial;
    e.body.place(c, view, |c| {
        c.translate(0.0, sin(time / 10.0 + e.phase) * 0.1 + 0.1, 0.0);
        c.paint.rescale = true;
        c.texture(e.stack.sheet());
        if let Some(look) = e.stack.block() {
            c.turn_y((time / 20.0 + e.phase) * 57.295_776);
            let size = if look.cube || look.id == STONE_SLAB || look.shape == 16 { 0.25 } else { 0.5 };
            c.scale_all(size);
            for i in 0..copies {
                c.push();
                if i > 0 {
                    let [x, y, z] = scatter(0.2).map(|v| v / size);
                    c.translate(x, y, z);
                }
                draw_block(c, look, e.body.light);
                c.pop();
            }
        } else {
            let look = e.stack.look();
            c.scale_all(0.5);
            c.tint(look.color, e.body.light);
            for i in 0..copies {
                c.push();
                if i > 0 {
                    let [x, y, z] = scatter(0.3);
                    c.translate(x, y, z);
                }
                billboard(c, view, cell(look.icon, 16.0), 0.25, false);
                c.pop();
            }
        }
    });
    shadow(c, view, world, e.body.pos, e.body.height / 2.0, 0.15, 0.75);
    e.body.flames(c, view);
}

/// Snowballs (item 332), eggs (344) and other things thrown as their icon.
pub fn thrown_item(c: &mut Canvas, view: &View, e: &Body, item: i32) {
    icon_billboard(c, view, e, item, 0.5);
}

/// A ghast's fireball looks like a big snowball.
pub fn fireball(c: &mut Canvas, view: &View, e: &Body) {
    icon_billboard(c, view, e, SNOWBALL, 2.0);
}

fn icon_billboard(c: &mut Canvas, view: &View, e: &Body, item: i32, size: f32) {
    e.place(c, view, |c| {
        c.paint.rescale = true;
        c.scale_all(size);
        c.texture(ITEM_SHEET);
        billboard(c, view, cell(Stack::new(item, 0).look().icon, 16.0), 0.25, true);
    });
    e.flames(c, view);
}

/// `shake` counts down after the arrow hits something. Arrows without a direction yet stay hidden.
pub fn arrow(c: &mut Canvas, view: &View, e: &Body, shake: i32) {
    if e.yaw.0 != 0.0 || e.pitch.0 != 0.0 {
        e.place(c, view, |c| {
            const S: f32 = 0.05625;
            c.texture("item/arrows.png");
            c.turn_y(e.yaw.at(view.partial) - 90.0);
            c.turn_z(e.pitch.at(view.partial));
            c.paint.rescale = true;
            let t = shake as f32 - view.partial;
            if t > 0.0 {
                c.turn_z(-sin(t * 3.0) * t);
            }
            c.turn_x(45.0);
            c.scale_all(S);
            c.translate(-4.0, 0.0, 0.0);
            let (u, v0, v1) = (5.0 / 32.0, 5.0 / 32.0, 10.0 / 32.0);
            for front in [true, false] {
                let y = if front { -2.0 } else { 2.0 };
                c.quad([[-7.0, y, -2.0, 0.0, v0], [-7.0, y, 2.0, u, v0], [-7.0, -y, 2.0, u, v1], [-7.0, -y, -2.0, 0.0, v1]], [if front { S } else { -S }, 0.0, 0.0]);
            }
            for _ in 0..4 {
                c.turn_x(90.0);
                c.quad([[-8.0, -2.0, 0.0, 0.0, 0.0], [8.0, -2.0, 0.0, 0.5, 0.0], [8.0, 2.0, 0.0, 0.5, v0], [-8.0, 2.0, 0.0, 0.0, v0]], [0.0, 0.0, S]);
            }
        });
    }
    e.flames(c, view);
}

/// The player a fishing line leads to.
#[derive(Copy, Clone, Debug, Default)]
pub struct Angler {
    pub pos: Span<[f64; 3]>,
    pub yaw: Span<f32>,
    pub pitch: Span<f32>,
    pub body_yaw: Span<f32>,
    /// Attack swing at the drawn instant.
    pub swing: f32,
}

impl Angler {
    /// Where the line leaves the rod.
    fn rod_tip(&self, view: &View) -> [f64; 3] {
        let p = view.partial;
        let here = self.pos.at(p);
        if view.third_person {
            let yaw = self.body_yaw.at(p) * PI / 180.0;
            let (s, k) = (sin(yaw) as f64, cos(yaw) as f64);
            return [here[0] - k * 0.35 - s * 0.85, here[1] - 0.45, here[2] - s * 0.35 + k * 0.85];
        }
        let turn = |a: f64, b: f64, angle: f32| {
            let (s, k) = (sin(angle) as f64, cos(angle) as f64);
            (a * k + b * s, b * k - a * s)
        };
        let hit = sin(self.swing.sqrt() * PI);
        let [mut x, mut y, mut z] = [-0.5, 0.03, 0.8];
        (y, z) = turn(y, z, -self.pitch.at(p) * PI / 180.0);
        (x, z) = turn(x, z, -self.yaw.at(p) * PI / 180.0);
        (x, z) = turn(x, z, hit * 0.5);
        (y, z) = turn(y, z, -hit * 0.7);
        [here[0] + x, here[1] + y, here[2] + z]
    }
}

/// The bobber, and the line sagging from it to the rod.
pub fn fishing_hook(c: &mut Canvas, view: &View, e: &Body, angler: Option<&Angler>) {
    e.place(c, view, |c| {
        c.paint.rescale = true;
        c.scale_all(0.5);
        c.texture("particles.png");
        billboard(c, view, [1.0 / 16.0, 2.0 / 16.0, 2.0 / 16.0, 3.0 / 16.0], 0.5, true);
    });
    if let Some(angler) = angler {
        let (from, at, tip) = (e.pos.at(view.partial), relative(e.pos, view), angler.rod_tip(view));
        let d: [f64; 3] = std::array::from_fn(|i| (tip[i] - from[i] - if i == 1 { 0.25 } else { 0.0 }) as f32 as f64);
        let points = (0..=16).map(|i| {
            let t = i as f32 / 16.0;
            let sag = (t * t + t) as f64 * 0.5;
            [(at[0] + d[0] * t as f64) as f32, (at[1] + d[1] * sag + 0.25) as f32, (at[2] + d[2] * t as f64) as f32]
        });
        c.line_strip(points, [0.0, 0.0, 0.0, 1.0]);
    }
    e.flames(c, view);
}

/// Primed TNT swells just before it explodes and flashes white.
pub fn primed_tnt(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &Body, fuse: i32) {
    let look = block_look(TNT, 0).expect("tnt look");
    e.place(c, view, |c| {
        let left = fuse as f32 - view.partial + 1.0;
        if left < 10.0 {
            c.scale_all(1.0 + (1.0 - left / 10.0).clamp(0.0, 1.0).powi(4) * 0.3);
        }
        c.texture(TERRAIN);
        draw_block(c, look, e.light);
        if fuse / 5 % 2 == 0 {
            // Beta blends with SRC_ALPHA, DST_ALPHA; the frame buffer has no alpha, so that adds.
            c.texture("");
            c.paint.lit = false;
            c.paint.blend = Blend::Additive;
            draw_block(c, look, 1.0);
        }
    });
    shadow(c, view, world, e.pos, 0.0, 0.5, 1.0);
    e.flames(c, view);
}

/// Sand and gravel in the air. Each face takes the light of the cell it faces.
pub fn falling_block(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &Body, id: i32) {
    const SIDES: [([i32; 3], f32); 6] =
        [([0, -1, 0], 0.5), ([0, 1, 0], 1.0), ([0, 0, -1], 0.8), ([0, 0, 1], 0.8), ([-1, 0, 0], 0.6), ([1, 0, 0], 0.6)];
    if let Some(look) = block_look(id, 0) {
        let [x, y, z] = e.pos.1.map(block);
        let own = world.brightness(x, y, z);
        e.place(c, view, |c| {
            c.texture(TERRAIN);
            c.paint.lit = false;
            c.translate(-0.5, -0.5, -0.5);
            for (face, (d, shade)) in SIDES.iter().enumerate() {
                c.grey(shade * world.brightness(x + d[0], y + d[1], z + d[2]).max(own));
                c.paint.color = quantize(c.paint.color);
                c.quad(block_face(face, &look.bounds, look.tex[face]), [0.0; 3]);
            }
        });
    }
    shadow(c, view, world, e.pos, 0.0, 0.5, 1.0);
    e.flames(c, view);
}

/// Rocking after a hit.
#[derive(Copy, Clone, Debug, Default)]
pub struct Rocking {
    /// Ticks left.
    pub time: i32,
    pub damage: i32,
    /// 1 or -1.
    pub direction: i32,
}

impl Rocking {
    fn apply(&self, c: &mut Canvas, partial: f32) {
        let (time, damage) = (self.time as f32 - partial, (self.damage as f32 - partial).max(0.0));
        if time > 0.0 {
            c.turn_x(sin(time) * time * damage / 10.0 * self.direction as f32);
        }
    }
}

fn vehicle_model(c: &mut Canvas, texture: &str, defs: &'static [BoxDef]) {
    c.texture(texture);
    c.scale(-1.0, -1.0, 1.0);
    for part in parts(defs) {
        part.draw(c);
    }
}

pub fn boat(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &Body, rocking: Rocking) {
    e.place(c, view, |c| {
        c.turn_y(180.0 - e.yaw.at(view.partial));
        rocking.apply(c, view.partial);
        vehicle_model(c, "item/boat.png", BOAT);
    });
    shadow(c, view, world, e.pos, 0.0, 0.5, 1.0);
    e.flames(c, view);
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum CartKind {
    #[default]
    Empty,
    Chest,
    Furnace,
}

/// The track under a cart: the snapped position at the cart's interpolated place, and the track 0.3 ahead and behind
/// where it continues.
#[derive(Copy, Clone, Debug)]
pub struct Track {
    pub here: [f64; 3],
    pub ahead: Option<[f64; 3]>,
    pub behind: Option<[f64; 3]>,
}

/// On a track the cart follows its slope and direction instead of its own angles.
pub fn minecart(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &Body, kind: CartKind, rocking: Rocking, track: Option<&Track>) {
    let p = view.partial;
    let (mut yaw, mut pitch) = (e.yaw.at(p), e.pitch.at(p));
    let mut snap = [0.0f64; 3];
    if let Some(t) = track {
        let at = e.pos.at(p);
        let (a, b) = (t.ahead.unwrap_or(t.here), t.behind.unwrap_or(t.here));
        snap = [t.here[0] - at[0], (a[1] + b[1]) / 2.0 - at[1], t.here[2] - at[2]];
        let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len != 0.0 {
            let d = if len < 1e-4 { [0.0; 3] } else { d.map(|v| v / len) };
            yaw = (d[2].atan2(d[0]) * 180.0 / std::f64::consts::PI) as f32;
            pitch = (d[1].atan() * 73.0) as f32;
        }
    }
    e.place(c, view, |c| {
        c.translate(snap[0] as f32, snap[1] as f32, snap[2] as f32);
        c.turn_y(180.0 - yaw);
        c.turn_z(-pitch);
        rocking.apply(c, p);
        let load = match kind {
            CartKind::Empty => None,
            CartKind::Chest => block_look(CHEST, 0),
            CartKind::Furnace => block_look(FURNACE, 0),
        };
        if let Some(look) = load {
            c.push();
            c.texture(TERRAIN);
            c.scale_all(0.75);
            c.translate(0.0, 0.3125, 0.0);
            c.turn_y(90.0);
            draw_block(c, look, e.light);
            c.pop();
        }
        // The floor panel of the empty cart sits a tenth of a texel lower than the sides.
        c.texture("item/cart.png");
        c.scale(-1.0, -1.0, 1.0);
        for (i, mut part) in parts(MINECART).into_iter().enumerate() {
            if i == 5 {
                part.pivot[1] = 4.1;
            }
            part.draw(c);
        }
    });
    shadow(c, view, world, e.pos, 0.0, 0.5, 1.0);
    e.flames(c, view);
}

/// `art` indexes [`PAINTINGS`]; `direction` is the wall: 0 to 3 for south, west, north, east facing steps.
/// Every 16x16 piece takes the light in front of it.
pub fn painting(c: &mut Canvas, view: &View, world: &dyn Surroundings, e: &Body, art: usize, direction: i32) {
    const FRONT: f32 = -0.5;
    const BACK: f32 = 0.5;
    // Back and rim come from the plank patch right of the art, sampled along texel edges for the rim.
    const WOOD: [f32; 4] = [0.75, 0.0, 0.8125, 0.0625];
    const RIM: f32 = 0.001953125;
    let (_, [w, h, tx, ty]) = PAINTINGS[art];
    let [px, py, pz] = e.pos.1;
    e.place(c, view, |c| {
        c.turn_y(e.yaw.at(view.partial));
        c.paint.rescale = true;
        c.texture("art/kz.png");
        c.scale_all(1.0 / 16.0);
        for i in 0..w / 16 {
            for j in 0..h / 16 {
                let (x0, y0) = (-w as f32 / 2.0 + (i * 16) as f32, -h as f32 / 2.0 + (j * 16) as f32);
                let (x1, y1) = (x0 + 16.0, y0 + 16.0);
                let (along, up) = (((x0 + x1) / 2.0 / 16.0) as f64, ((y0 + y1) / 2.0 / 16.0) as f64);
                let (lx, lz) = match direction {
                    0 => (px + along, pz),
                    1 => (px, pz - along),
                    2 => (px - along, pz),
                    _ => (px, pz + along),
                };
                c.grey(world.brightness(block(lx), block(py + up), block(lz)));
                let u = |n: i32| (tx + w - n * 16) as f32 / 256.0;
                let v = |n: i32| (ty + h - n * 16) as f32 / 256.0;
                let (u0, u1, v0, v1) = (u(i + 1), u(i), v(j + 1), v(j));
                let [wu0, wv0, wu1, wv1] = WOOD;
                let n = packed_normal;
                c.quad([[x1, y0, FRONT, u0, v1], [x0, y0, FRONT, u1, v1], [x0, y1, FRONT, u1, v0], [x1, y1, FRONT, u0, v0]], n([0.0, 0.0, -1.0]));
                c.quad([[x1, y1, BACK, wu0, wv0], [x0, y1, BACK, wu1, wv0], [x0, y0, BACK, wu1, wv1], [x1, y0, BACK, wu0, wv1]], n([0.0, 0.0, 1.0]));
                c.quad([[x1, y1, FRONT, wu0, RIM], [x0, y1, FRONT, wu1, RIM], [x0, y1, BACK, wu1, RIM], [x1, y1, BACK, wu0, RIM]], n([0.0, -1.0, 0.0]));
                c.quad([[x1, y0, BACK, wu0, RIM], [x0, y0, BACK, wu1, RIM], [x0, y0, FRONT, wu1, RIM], [x1, y0, FRONT, wu0, RIM]], n([0.0, 1.0, 0.0]));
                let ru = 0.75 + RIM;
                c.quad([[x1, y1, BACK, ru, wv0], [x1, y0, BACK, ru, wv1], [x1, y0, FRONT, ru, wv1], [x1, y1, FRONT, ru, wv0]], n([-1.0, 0.0, 0.0]));
                c.quad([[x0, y1, FRONT, ru, wv0], [x0, y0, FRONT, ru, wv1], [x0, y0, BACK, ru, wv1], [x0, y1, BACK, ru, wv0]], n([1.0, 0.0, 0.0]));
            }
        }
    });
    e.flames(c, view);
}

/// A bolt 128 blocks tall with two side branches, in four nested shells. The shape depends only on `seed`.
pub fn lightning(c: &mut Canvas, view: &View, e: &Body, seed: i64) {
    let at = relative(e.pos, view);
    let jitter = |r: &mut JavaRandom, range: i32| (r.next_i32_bound(range * 2 + 1) - range) as f64;
    // Offsets of the main bolt at the foot of each segment, walking down from the sky.
    let mut path = [[0.0f64; 2]; 8];
    let mut end = [0.0f64; 2];
    let mut r = JavaRandom::new(seed);
    for step in path.iter_mut().rev() {
        *step = end;
        for v in &mut end {
            *v += jitter(&mut r, 5);
        }
    }
    c.scoped(|c| {
        c.paint = Paint { lit: false, blend: Blend::Additive, color: quantize([0.45, 0.45, 0.5, 0.3]), ..Paint::default() };
        for shell in 0..4 {
            let mut r = JavaRandom::new(seed);
            for branch in 0..3i32 {
                let (top, bottom) = if branch == 0 { (7, 0) } else { (7 - branch, 5 - branch) };
                let mut low: [f64; 2] = std::array::from_fn(|k| path[top as usize][k] - end[k]);
                for seg in (bottom..=top).rev() {
                    let high = low;
                    let range = if branch == 0 { 5 } else { 15 };
                    for v in &mut low {
                        *v += jitter(&mut r, range);
                    }
                    let thick = |n: i32| (0.1 + shell as f64 * 0.2) * if branch == 0 { n as f64 * 0.1 + 1.0 } else { 1.0 };
                    let (wide_high, wide_low) = (thick(seg), thick(seg - 1));
                    let ring = |half: f64, off: [f64; 2], y: i32, k: usize| {
                        let sx = if k == 1 || k == 2 { half } else { -half };
                        let sz = if k == 2 || k == 3 { half } else { -half };
                        [(at[0] + 0.5 + sx + off[0]) as f32, (at[1] + (y * 16) as f64) as f32, (at[2] + 0.5 + sz + off[1]) as f32, 0.0, 0.0]
                    };
                    for k in 0..4 {
                        let k2 = (k + 1) % 4;
                        let (a, b) = (ring(wide_low, low, seg, k), ring(wide_high, high, seg + 1, k));
                        let (a2, b2) = (ring(wide_low, low, seg, k2), ring(wide_high, high, seg + 1, k2));
                        c.quad([b, b2, a2, a], [0.0, 0.0, 1.0]);
                    }
                }
            }
        }
    });
    e.flames(c, view);
}
