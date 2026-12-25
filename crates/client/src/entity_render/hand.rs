//! First person: the arm, the held item or map, and overlays right in front of the eyes. Drawn in eye space.

use super::canvas::Canvas;
use super::item::{cell, draw_held, Stack, TERRAIN};
use super::part::parts;
use super::pose::{self, biped, Motion};
use super::tables::{BIPED, MAP_COLORS};
use super::text::Font;
use super::Span;
use crate::render::anaglyph::mix_bytes;
use crate::render::batch::Blend;
use melon_core::math_helper::{cos, sin};
use std::f32::consts::PI;

pub const MAP: i32 = 358;
const FISHING_ROD: i32 = 346;
const FIRE_CELL: i32 = 31;
/// Name the map picture is registered under, with [`map_pixels`] as its content.
pub const MAP_TEXTURE: &str = "dynamic/map";
const REACH: f32 = 0.8;

#[derive(Clone, Debug)]
pub struct Hand {
    pub item: Option<Stack>,
    /// How far the item is raised, 0 while switching to 1.
    pub raised: Span<f32>,
    pub swing: Span<f32>,
    /// View angles at the drawn instant.
    pub yaw: f32,
    pub pitch: f32,
    /// World brightness at the player's position, and the entity's own brightness, which solid blocks use.
    pub light: f32,
    pub entity_light: f32,
    pub skin: String,
    /// A fishing line is out.
    pub fishing: bool,
    /// The arm is still in the pose of a rider, see [`super::living::ArmorPoses`].
    pub riding: bool,
    /// Needed while a map is held.
    pub map: Option<MapView>,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            item: None,
            raised: Span::still(1.0),
            swing: Span::default(),
            yaw: 0.0,
            pitch: 0.0,
            light: 1.0,
            entity_light: 1.0,
            skin: "mob/char.png".into(),
            fishing: false,
            riding: false,
            map: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MapView {
    /// Saved map name, such as `map_0`.
    pub name: String,
    pub markers: Vec<MapMarker>,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MapMarker {
    pub icon: u8,
    /// Half texels from the map centre.
    pub x: i8,
    pub z: i8,
    /// Sixteenths of a turn.
    pub turn: i8,
}

/// Converts saved map colours to a 128x128 RGBA picture. Unexplored cells show a faint checker pattern.
/// With `anaglyph` the colours come mixed for 3D glasses. Beta mixes them once more when it uploads the picture,
/// and so does `Renderer::set_texture`.
pub fn map_pixels(colors: &[u8], anaglyph: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(colors.len() * 4);
    for (i, &c) in colors.iter().enumerate() {
        let group = c as usize / 4;
        if group == 0 {
            out.extend([0, 0, 0, ((i + i / 128 & 1) * 8 + 16) as u8]);
        } else {
            let shade = [180, 220, 255, 220][c as usize & 3];
            let rgb = MAP_COLORS[group & 15];
            let shaded = [16, 8, 0].map(|s| ((rgb >> s & 255) * shade / 255) as u8);
            out.extend(if anaglyph { mix_bytes(shaded) } else { shaded });
            out.push(255);
        }
    }
    out
}

/// Draws the held item or empty hand. The caller clears depth and applies view bobbing first.
pub fn draw(c: &mut Canvas, partial: f32, h: &Hand, font: &Font) {
    let raised = h.raised.at(partial);
    let mut delta = h.swing.1 - h.swing.0;
    if delta < 0.0 {
        delta += 1.0;
    }
    let swing = h.swing.0 + delta * partial;
    let sweep = [sin(swing * PI), sin(swing.sqrt() * PI), sin(swing.sqrt() * PI * 2.0), sin(swing * swing * PI)];
    c.scoped(|c| {
        c.push();
        c.turn_x(h.pitch);
        c.turn_y(h.yaw);
        c.place_lights();
        c.pop();
        match h.item {
            None => c.grey(h.light),
            Some(s) => c.tint(s.look().color, h.light),
        }
        match h.item {
            Some(s) if s.id == MAP => held_map(c, h, raised, sweep, font),
            Some(s) => {
                let [push, wide, dip, twist] = sweep;
                c.translate(-wide * 0.4, dip * 0.2, -push * 0.2);
                c.translate(0.7 * REACH, -0.65 * REACH - (1.0 - raised) * 0.6, -0.9 * REACH);
                c.turn_y(45.0);
                c.paint.rescale = true;
                c.turn_y(-twist * 20.0);
                c.turn_z(-wide * 20.0);
                c.turn_x(-wide * 80.0);
                c.scale_all(0.4);
                if s.look().flip {
                    c.turn_y(180.0);
                }
                let cast = s.id == FISHING_ROD && h.fishing;
                draw_held(c, s, if cast { 16 } else { 0 }, h.entity_light);
            }
            None => {
                let [push, wide, dip, twist] = sweep;
                c.translate(-wide * 0.3, dip * 0.4, -push * 0.4);
                c.translate(0.8 * REACH, -0.75 * REACH - (1.0 - raised) * 0.6, -0.9 * REACH);
                c.turn_y(45.0);
                c.paint.rescale = true;
                c.turn_y(wide * 70.0);
                c.turn_z(-twist * 20.0);
                c.translate(-1.0, 3.6, 3.5);
                c.turn_z(120.0);
                c.turn_x(200.0);
                c.turn_y(-135.0);
                c.translate(5.6, 0.0, 0.0);
                bare_arm(c, h);
            }
        }
    });
}

fn bare_arm(c: &mut Canvas, h: &Hand) {
    let mut p = parts(BIPED);
    pose::biped(&mut p, &Motion { riding: h.riding, ..Motion::default() });
    c.texture(&h.skin);
    p[biped::ARM_R].draw(c);
}

/// The map between two hands. It comes up to eye level as the player looks down.
fn held_map(c: &mut Canvas, h: &Hand, raised: f32, [push, wide, dip, twist]: [f32; 4], font: &Font) {
    c.translate(-wide * 0.4, dip * 0.2, -push * 0.2);
    let look = (1.0 - h.pitch / 45.0 + 0.1).clamp(0.0, 1.0);
    let look = -cos(look * PI) * 0.5 + 0.5;
    c.translate(0.0, 0.0 - (1.0 - raised) * 1.2 - look * 0.5 + 0.04, -0.9 * REACH);
    c.turn_y(90.0);
    c.turn_z(look * -85.0);
    c.paint.rescale = true;
    for side in [-1.0, 1.0] {
        c.push();
        c.translate(0.0, -0.6, 1.1 * side);
        c.turn_x(-45.0 * side);
        c.turn_z(-90.0);
        c.turn_z(59.0);
        c.turn_y(-65.0 * side);
        bare_arm(c, h);
        c.pop();
    }
    c.turn_y(-twist * 20.0);
    c.turn_z(-wide * 20.0);
    c.turn_x(-wide * 80.0);
    c.scale_all(0.38);
    c.turn_y(90.0);
    c.turn_z(180.0);
    c.translate(-1.0, -1.0, 0.0);
    c.scale_all(1.0 / 64.0);

    const FACING: [f32; 3] = [0.0, 0.0, -1.0];
    let square = |lo: f32, hi: f32, z: f32| [[lo, hi, z, 0.0, 1.0], [hi, hi, z, 1.0, 1.0], [hi, lo, z, 1.0, 0.0], [lo, lo, z, 0.0, 0.0]];
    c.texture("misc/mapbg.png");
    c.quad(square(-7.0, 135.0, 0.0), FACING);
    let Some(map) = &h.map else { return };
    c.texture(MAP_TEXTURE);
    c.paint.blend = Blend::Alpha;
    c.paint.alpha_test = false;
    c.quad(square(0.0, 128.0, -0.01), FACING);
    c.paint.blend = Blend::None;
    c.paint.alpha_test = true;
    c.texture("misc/mapicons.png");
    for m in &map.markers {
        c.push();
        c.translate(m.x as f32 / 2.0 + 64.0, m.z as f32 / 2.0 + 64.0, -0.02);
        c.turn_z((m.turn as i32 * 360) as f32 / 16.0);
        c.scale(4.0, 4.0, 3.0);
        c.translate(-0.125, 0.125, 0.0);
        let (u, v) = ((m.icon % 4) as f32 / 4.0, (m.icon / 4) as f32 / 4.0);
        let (u1, v1) = (u + 0.25, v + 0.25);
        c.quad([[-1.0, 1.0, 0.0, u, v], [1.0, 1.0, 0.0, u1, v], [1.0, -1.0, 0.0, u1, v1], [-1.0, -1.0, 0.0, u, v1]], FACING);
        c.pop();
    }
    c.translate(0.0, 0.0, -0.04);
    font.draw_in_world(c, &map.name, 0, 0, 0xff00_0000, FACING);
}

fn overlay(c: &mut Canvas, f: impl FnOnce(&mut Canvas)) {
    c.scoped(|c| {
        c.paint.lit = false;
        c.paint.alpha_test = false;
        f(c);
    });
}

/// A square just in front of the eyes. `uv` is `[u0, v0, u1, v1]`, mirrored horizontally.
fn screen_quad(c: &mut Canvas, half: f32, [u0, v0, u1, v1]: [f32; 4]) {
    const Z: f32 = -0.5;
    c.quad([[-half, -half, Z, u1, v1], [half, -half, Z, u0, v1], [half, half, Z, u0, v0], [-half, half, Z, u1, v0]], [0.0, 0.0, 1.0]);
}

/// Flames at the lower edge of the view while burning.
pub fn fire_overlay(c: &mut Canvas) {
    overlay(c, |c| {
        c.texture(TERRAIN);
        c.paint.color = [1.0, 1.0, 1.0, 0.9];
        c.paint.blend = Blend::Alpha;
        for (i, side) in [(0, -1.0), (1, 1.0)] {
            c.push();
            c.translate(-side * 0.24, -0.3, 0.0);
            c.turn_y(side * 10.0);
            screen_quad(c, 0.5, cell(FIRE_CELL + i * 16, 15.99));
            c.pop();
        }
    });
}

/// The view from inside a solid block. `tex` is the terrain cell of its north face. Beta uses the cell number as a
/// texel offset, so this always samples the sheet's top left corner.
pub fn block_overlay(c: &mut Canvas, tex: i32) {
    const SHRINK: f32 = 1.0 / 128.0;
    overlay(c, |c| {
        c.texture(TERRAIN);
        c.paint.color = [0.1, 0.1, 0.1, 0.5];
        let (x, y) = ((tex % 16) as f32, (tex / 16) as f32);
        let uv = [x / 256.0 - SHRINK, y / 256.0 - SHRINK, (x + 15.99) / 256.0 + SHRINK, (y + 15.99) / 256.0 + SHRINK];
        screen_quad(c, 1.0, uv);
    });
}

/// Tinted water over the whole view; the pattern shifts as the player looks around.
pub fn water_overlay(c: &mut Canvas, light: f32, yaw: f32, pitch: f32) {
    overlay(c, |c| {
        c.texture("misc/water.png");
        c.paint.color = [light, light, light, 0.5];
        c.paint.blend = Blend::Alpha;
        let (u, v) = (-yaw / 64.0, pitch / 64.0);
        screen_quad(c, 1.0, [u, v, 4.0 + u, 4.0 + v]);
    });
}
