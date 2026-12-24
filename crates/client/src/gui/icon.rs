//! Item icons as slots show them: flat sprites, small lit blocks, counts and durability bars.

use super::canvas::{rgb, Canvas, Corner, WHITE};
use super::data::{self, Block};
use super::font::Font;
use super::model::Stack;

const TERRAIN: &str = "/terrain.png";
const ITEMS: &str = "/gui/items.png";

/// Whether slots show this block as a lit cube rather than a sprite.
fn is_solid_icon(b: &Block) -> bool {
    matches!(b.render, 0 | 10 | 11 | 13 | 16)
}

/// Draws an item icon with its top left corner at `x`, `y`.
pub fn draw_icon(c: &mut Canvas, id: i32, damage: i32, x: i32, y: i32) {
    draw_icon_tinted(c, id, damage, x, y, true);
}

/// With `tint` off the canvas colour stays, which achievements use to darken locked icons.
pub fn draw_icon_tinted(c: &mut Canvas, id: i32, damage: i32, x: i32, y: i32, tint: bool) {
    let Some(item) = data::item(id) else { return };
    let solid = if id < 256 { data::block(id).filter(|b| is_solid_icon(b)) } else { None };
    if let Some(b) = solid {
        c.push();
        c.translate((x - 2) as f32, (y + 3) as f32, -3.0);
        c.scale(10.0, 10.0, 10.0);
        c.translate(1.0, 0.5, 1.0);
        c.scale(1.0, 1.0, -1.0);
        c.rotate(210.0, 1.0, 0.0, 0.0);
        c.rotate(45.0, 0.0, 1.0, 0.0);
        c.rotate(-90.0, 0.0, 1.0, 0.0);
        if tint {
            c.color = rgb(b.color(damage));
        }
        block_model(c, b, damage);
        c.pop();
    } else if item.icon(damage) >= 0 {
        let icon = item.icon(damage);
        c.set_lit(false);
        if tint {
            c.color = rgb(item.color(damage));
        }
        let sheet = if id < 256 { TERRAIN } else { ITEMS };
        c.tex_scaled(sheet, x, y, icon % 16 * 16, icon / 16 * 16, 16, 16, 0.0, 1.0 / 256.0);
        c.set_lit(true);
    }
    c.cull = true;
}

/// The boxes that make up a block's shape.
fn boxes(b: &Block) -> Vec<[f64; 6]> {
    match b.render {
        // Stairs.
        10 => vec![[0.0, 0.0, 0.0, 1.0, 1.0, 0.5], [0.0, 0.0, 0.5, 1.0, 0.5, 1.0]],
        // Fence.
        11 => vec![
            [0.375, 0.0, 0.0, 0.625, 1.0, 0.25],
            [0.375, 0.0, 0.75, 0.625, 1.0, 1.0],
            [0.4375, 0.8125, -0.125, 0.5625, 0.9375, 1.125],
            [0.4375, 0.3125, -0.125, 0.5625, 0.4375, 1.125],
        ],
        _ => vec![b.bounds],
    }
}

/// Face normals after Beta packs them into signed bytes: +1 along x wraps to -1, and the sign of a negative
/// component spills into the ones above it. The driver doubles the bytes to 16 bits, see `entity_render::canvas`.
const NORMALS: [[f32; 3]; 6] = {
    const SPILL: f32 = -1.0 / 32767.0;
    const UP: f32 = 0x7f7f as f32 / 32767.0;
    const DOWN: f32 = -0x7e7f as f32 / 32767.0;
    const WEST: f32 = -0x7f80 as f32 / 32767.0;
    [[0.0, DOWN, SPILL], [0.0, UP, 0.0], [0.0, 0.0, DOWN], [0.0, 0.0, UP], [WEST, SPILL, SPILL], [WEST, SPILL, SPILL]]
};

fn block_model(c: &mut Canvas, b: &Block, damage: i32) {
    let textures = match b.render {
        0 => b.face_textures(damage),
        16 => b.face_textures(1),
        _ => b.plain,
    };
    // Cactus sides sit one pixel inside the block.
    let inset = if b.render == 13 { 0.0625 } else { 0.0 };
    c.push();
    c.translate(-0.5, -0.5, -0.5);
    for bounds in boxes(b) {
        for (face, &t) in textures.iter().enumerate() {
            c.quad_lit(TERRAIN, face_quad(face, &bounds, t, inset), NORMALS[face]);
        }
    }
    c.pop();
}

/// One face of a box: 0 bottom, 1 top, 2 north, 3 south, 4 west, 5 east.
fn face_quad(face: usize, b: &[f64; 6], texture: i32, inset: f64) -> [Corner; 4] {
    let [x0, y0, z0, x1, y1, z1] = *b;
    let (tx, ty) = ((texture & 15) as f64 * 16.0, (texture & 240) as f64);
    // Texture range along one axis: the box extent, or the whole tile when the box leaves the block.
    let span = |base: f64, lo: f64, hi: f64| {
        if lo < 0.0 || hi > 1.0 {
            (base / 256.0, (base + 15.99) / 256.0)
        } else {
            ((base + lo * 16.0) / 256.0, (base + hi * 16.0 - 0.01) / 256.0)
        }
    };
    let (u0, u1) = if face < 4 { span(tx, x0, x1) } else { span(tx, z0, z1) };
    let (v0, v1) = if face < 2 { span(ty, z0, z1) } else { span(ty, 1.0 - y1, 1.0 - y0) };
    let p = |x: f64, y: f64, z: f64, u: f64, v: f64| ([x as f32, y as f32, z as f32], [u as f32, v as f32]);
    match face {
        0 => [p(x0, y0, z1, u0, v1), p(x0, y0, z0, u0, v0), p(x1, y0, z0, u1, v0), p(x1, y0, z1, u1, v1)],
        1 => [p(x1, y1, z1, u1, v1), p(x1, y1, z0, u1, v0), p(x0, y1, z0, u0, v0), p(x0, y1, z1, u0, v1)],
        2 => {
            let z = z0 + inset;
            [p(x0, y1, z, u1, v0), p(x1, y1, z, u0, v0), p(x1, y0, z, u0, v1), p(x0, y0, z, u1, v1)]
        }
        3 => {
            let z = z1 - inset;
            [p(x0, y1, z, u0, v0), p(x0, y0, z, u0, v1), p(x1, y0, z, u1, v1), p(x1, y1, z, u1, v0)]
        }
        4 => {
            let x = x0 + inset;
            [p(x, y1, z1, u1, v0), p(x, y1, z0, u0, v0), p(x, y0, z0, u0, v1), p(x, y0, z1, u1, v1)]
        }
        _ => {
            let x = x1 - inset;
            [p(x, y0, z1, u0, v1), p(x, y0, z0, u1, v1), p(x, y1, z0, u1, v0), p(x, y1, z1, u0, v0)]
        }
    }
}

/// Stack count and durability bar over an icon.
pub fn draw_overlay(c: &mut Canvas, font: &Font, s: &Stack, x: i32, y: i32) {
    if s.count > 1 {
        let text = s.count.to_string();
        c.set_lit(false);
        c.depth = false;
        font.draw_shadow(c, &text, x + 17 - font.width(&text), y + 9, 0xffffff);
        c.set_lit(true);
        c.depth = true;
    }
    let max = data::item(s.id).map_or(0, |i| i.max_damage);
    if max > 0 && s.damage > 0 {
        let part = |full: f64| (full - s.damage as f64 * full / max as f64 + 0.5).floor() as i32;
        let (length, health) = (part(13.0), part(255.0));
        c.set_lit(false);
        c.depth = false;
        bar(c, x + 2, y + 13, 13, 2, 0);
        bar(c, x + 2, y + 13, 12, 1, ((255 - health) / 4) << 16 | 0x3f00);
        bar(c, x + 2, y + 13, length, 1, (255 - health) << 16 | health << 8);
        c.set_lit(true);
        c.depth = true;
        c.color = WHITE;
    }
}

/// Untextured opaque rectangle, wound like the durability and progress bars.
pub fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, color: i32) {
    let (x0, y0, x1, y1) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
    let p = |x, y| ([x, y, 0.0], [0.0; 2]);
    c.quad("", [p(x0, y0), p(x0, y1), p(x1, y1), p(x1, y0)], rgb(color as u32));
}
