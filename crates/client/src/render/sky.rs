//! Sky dome, sunrise glow, sun, moon, stars, the dark plane below, and clouds.

use super::anaglyph::mix;
use super::batch::{Blend, State, Vertex};
use super::canvas::{blended, push_quad, world_state, Canvas, NO_ALPHA_TEST};
use super::environment::{Dimension, Environment};
use super::mat::{Mat, IDENTITY};
use super::util::{cos, floor, quantize, sin};
use melon_core::java_random::JavaRandom;
use std::f32::consts::PI;

const WHITE: [f32; 4] = [1.0; 4];
/// Texture coordinates of an untextured vertex.
const NO_UV: [[f32; 2]; 4] = [[0.0; 2]; 4];

/// Geometry that never changes.
pub struct Sky {
    above: Vec<Vertex>,
    below: Vec<Vertex>,
    stars: Vec<Vertex>,
}

impl Default for Sky {
    fn default() -> Self {
        Self { above: plane(16.0, false), below: plane(-16.0, true), stars: stars() }
    }
}

/// A 768 block wide sheet of 64 block tiles around the viewer, visible from one side.
fn plane(y: f32, from_above: bool) -> Vec<Vertex> {
    const TILE: i32 = 64;
    const REACH: i32 = 6;
    let mut out = Vec::new();
    for ix in -REACH..=REACH {
        for iz in -REACH..=REACH {
            let (x0, z0) = ((ix * TILE) as f32, (iz * TILE) as f32);
            let (x1, z1) = (x0 + TILE as f32, z0 + TILE as f32);
            let ring = if from_above {
                [[x1, y, z0], [x0, y, z0], [x0, y, z1], [x1, y, z1]]
            } else {
                [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]]
            };
            push_quad(&mut out, ring, NO_UV, WHITE);
        }
    }
    out
}

/// The same star field in every world: small squares scattered over a sphere, each turned at random.
fn stars() -> Vec<Vertex> {
    const TRIES: usize = 1500;
    const DISTANCE: f64 = 100.0;
    let mut rand = JavaRandom::new(10842);
    let mut out = Vec::new();
    for _ in 0..TRIES {
        let dir: [f64; 3] = std::array::from_fn(|_| f64::from(rand.next_f32() * 2.0 - 1.0));
        let size = f64::from(0.25 + rand.next_f32() * 0.25);
        let len2 = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
        if !(len2 < 1.0 && len2 > 0.01) {
            continue;
        }
        let scale = 1.0 / len2.sqrt();
        let [x, y, z] = dir.map(|v| v * scale);
        let (sin_yaw, cos_yaw) = x.atan2(z).sin_cos();
        let (sin_tilt, cos_tilt) = (x * x + z * z).sqrt().atan2(y).sin_cos();
        let (sin_roll, cos_roll) = (rand.next_f64() * std::f64::consts::PI * 2.0).sin_cos();
        let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)].map(|(a, b): (f64, f64)| {
            // roll in the square's plane, then lean and turn it towards the viewer
            let (a, b) = (a * size, b * size);
            let (up, side) = (a * cos_roll - b * sin_roll, b * cos_roll + a * sin_roll);
            let (rise, out) = (up * sin_tilt, -up * cos_tilt);
            [
                (x * DISTANCE + (out * sin_yaw - side * cos_yaw)) as f32,
                (y * DISTANCE + rise) as f32,
                (z * DISTANCE + (side * sin_yaw + out * cos_yaw)) as f32,
            ]
        });
        push_quad(&mut out, corners, NO_UV, WHITE);
    }
    out
}

impl Sky {
    /// Draws the sky behind everything. The fog must already be the sky's own (see `frame`).
    /// `sky` comes mixed already when `anaglyph` is on.
    pub fn draw(&self, c: &mut impl Canvas, env: &Environment, sky: [f32; 3], anaglyph: bool) {
        if env.dimension == Dimension::Nether {
            return;
        }
        let backdrop = State { depth_write: false, ..world_state() };
        let [r, g, b] = sky;
        c.triangles("", &self.above, &IDENTITY, &State { color: [r, g, b, 1.0], ..backdrop });

        let glow = State { alpha_ref: NO_ALPHA_TEST, fog: false, ..backdrop };
        if let Some(color) = env.sunrise() {
            let flip = if env.sun_angle() > 0.5 { 180.0 } else { 0.0 };
            let (projection, view) = c.camera();
            c.set_camera(&projection, &Mat(view).rotate(90.0, 1.0, 0.0, 0.0).rotate(flip, 0.0, 0.0, 1.0).0);
            c.triangles("", &sunrise_fan(color, anaglyph), &IDENTITY, &State { blend: Blend::Alpha, ..glow });
            c.set_camera(&projection, &view);
        }

        let clear = 1.0 - env.rain;
        let turn = Mat::identity().rotate(env.sun_angle() * 360.0, 1.0, 0.0, 0.0);
        let shine = State { blend: Blend::Additive, color: [1.0, 1.0, 1.0, clear], ..glow };
        let mut disc = |texture: &str, size: f32, y: f32| {
            // the moon hangs upside down below
            let s = if y > 0.0 { 1.0 } else { -1.0 };
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            let uv = corners.map(|(x, z)| [if x * s > 0.0 { 1.0 } else { 0.0 }, if z * s > 0.0 { 1.0 } else { 0.0 }]);
            let mut quad = Vec::with_capacity(6);
            push_quad(&mut quad, corners.map(|(x, z)| [x * size, y, z * s * size]), uv, WHITE);
            c.triangles(texture, &quad, &turn.0, &shine);
        };
        disc("terrain/sun.png", 30.0, 100.0);
        disc("terrain/moon.png", 20.0, -100.0);
        let stars = env.star_brightness() * clear;
        if stars > 0.0 {
            c.triangles("", &self.stars, &turn.0, &State { color: [stars; 4], ..shine });
        }

        let dark = if env.dimension == Dimension::Sky {
            sky
        } else {
            [r * 0.2 + 0.04, g * 0.2 + 0.04, b * 0.6 + 0.1]
        };
        c.triangles("", &self.below, &IDENTITY, &State { color: [dark[0], dark[1], dark[2], 1.0], ..backdrop });
    }
}

/// A cone opening towards the sun, fading out at its rim. Only the tip is mixed for 3D glasses.
fn sunrise_fan(color: [f32; 4], anaglyph: bool) -> Vec<Vertex> {
    const STEPS: i32 = 16;
    let edge = [color[0], color[1], color[2]];
    let vertex = |pos: [f32; 3], [r, g, b]: [f32; 3], alpha: f32| Vertex {
        pos,
        uv: [0.0; 2],
        color: quantize([r, g, b, alpha]),
    };
    let rim = |i: i32| {
        let angle = i as f32 * PI * 2.0 / STEPS as f32;
        let (s, c) = (sin(angle), cos(angle));
        vertex([s * 120.0, c * 120.0, -c * 40.0 * color[3]], edge, 0.0)
    };
    let tip = vertex([0.0, 100.0, 0.0], if anaglyph { mix(edge) } else { edge }, color[3]);
    (0..STEPS).flat_map(|i| [tip, rim(i), rim(i + 1)]).collect()
}

/// Clouds, drifting west one block every 33 ticks. `ticks` counts since the client started.
pub fn draw_clouds(c: &mut impl Canvas, env: &Environment, eye: [f64; 3], ticks: i32, fancy: bool, anaglyph: bool) {
    if env.dimension == Dimension::Nether {
        return;
    }
    let drift = f64::from((ticks as f32 + env.partial) * 0.03);
    let above = env.dimension.cloud_height() - eye[1] as f32 + 0.33;
    let state = State { cull: false, ..blended(Blend::Alpha) };
    const TEXTURE: &str = "environment/clouds.png";
    let color = env.cloud_color();
    let color = if anaglyph { mix(color) } else { color };
    if !fancy {
        let verts = flat_clouds(color, eye[0] + drift, eye[2], above);
        c.triangles(TEXTURE, &verts, &IDENTITY, &state);
        return;
    }
    let verts = solid_clouds(
        color,
        (eye[0] + drift) / f64::from(CLOUD_SCALE),
        eye[2] / f64::from(CLOUD_SCALE) + f64::from(0.33f32),
        above,
    );
    let scale = Mat::identity().scale(CLOUD_SCALE, 1.0, CLOUD_SCALE);
    // depth first, so clouds never show through each other
    c.triangles(TEXTURE, &verts, &scale.0, &State { color_write: false, ..state });
    c.triangles(TEXTURE, &verts, &scale.0, &state);
}

const CLOUD_SCALE: f32 = 12.0;
const CLOUD_ALPHA: f32 = 0.8;

/// Keeps cloud coordinates small: the texture repeats every 2048 units.
fn wrap(v: f64) -> f64 {
    v - f64::from(floor(v / 2048.0) * 2048)
}

fn shade(c: [f32; 3], f: f32) -> [f32; 4] {
    quantize([c[0] * f, c[1] * f, c[2] * f, CLOUD_ALPHA])
}

fn flat_clouds(color: [f32; 3], x: f64, z: f64, y: f32) -> Vec<Vertex> {
    const TILE: i32 = 32;
    const REACH: i32 = 8;
    const TEXEL: f32 = 1.0 / 2048.0;
    let (u, v) = ((wrap(x) * f64::from(TEXEL)) as f32, (wrap(z) * f64::from(TEXEL)) as f32);
    let color = shade(color, 1.0);
    let mut out = Vec::new();
    for ix in -REACH..REACH {
        for iz in -REACH..REACH {
            let (x0, z0) = ((ix * TILE) as f32, (iz * TILE) as f32);
            let (x1, z1) = (x0 + TILE as f32, z0 + TILE as f32);
            let ring = [[x0, y, z1], [x1, y, z1], [x1, y, z0], [x0, y, z0]];
            push_quad(&mut out, ring, ring.map(|p| [p[0] * TEXEL + u, p[2] * TEXEL + v]), color);
        }
    }
    out
}

fn solid_clouds(color: [f32; 3], x: f64, z: f64, bottom: f32) -> Vec<Vertex> {
    const TILE: i32 = 8;
    const THICKNESS: f32 = 4.0;
    const TEXEL: f32 = 1.0 / 256.0;
    /// Keeps opposite walls from sharing a plane.
    const GAP: f32 = 1.0 / 1024.0;
    let (x, z) = (wrap(x), wrap(z));
    let (u, v) = (floor(x) as f32 * TEXEL, floor(z) as f32 * TEXEL);
    let (dx, dz) = ((x - f64::from(floor(x))) as f32, (z - f64::from(floor(z))) as f32);
    let top = bottom + THICKNESS;
    let mut out = Vec::new();
    for ix in -2..=3 {
        for iz in -2..=3 {
            let (tx, tz) = ((ix * TILE) as f32, (iz * TILE) as f32);
            let (px, pz) = (tx - dx, tz - dz);
            let size = TILE as f32;
            let uv = |a: f32, b: f32| [(tx + a) * TEXEL + u, (tz + b) * TEXEL + v];
            let ring = [(0.0, size), (size, size), (size, 0.0), (0.0, 0.0)];
            let mut sheet = |y: f32, f: f32| {
                push_quad(&mut out, ring.map(|(a, b)| [px + a, y, pz + b]), ring.map(|(a, b)| uv(a, b)), shade(color, f));
            };
            if bottom > -THICKNESS - 1.0 {
                sheet(bottom, 0.7);
            }
            if bottom <= THICKNESS + 1.0 {
                sheet(top - GAP, 1.0);
            }
            // one wall per texel, facing the viewer's half of the sky only
            let steps = (0..TILE).map(|i| i as f32);
            let mut wall_x = |i: f32, at: f32| {
                let p = [[at, bottom, pz + size], [at, top, pz + size], [at, top, pz], [at, bottom, pz]];
                let (a, b) = (uv(i + 0.5, size), uv(i + 0.5, 0.0));
                push_quad(&mut out, p, [a, a, b, b], shade(color, 0.9));
            };
            if ix > -1 {
                steps.clone().for_each(|i| wall_x(i, px + i + 0.0));
            }
            if ix <= 1 {
                steps.clone().for_each(|i| wall_x(i, px + i + 1.0 - GAP));
            }
            let mut wall_z = |i: f32, at: f32| {
                let p = [[px, top, at], [px + size, top, at], [px + size, bottom, at], [px, bottom, at]];
                let (a, b) = (uv(0.0, i + 0.5), uv(size, i + 0.5));
                push_quad(&mut out, p, [a, b, b, a], shade(color, 0.8));
            };
            if iz > -1 {
                steps.clone().for_each(|i| wall_z(i, pz + i + 0.0));
            }
            if iz <= 1 {
                steps.clone().for_each(|i| wall_z(i, pz + i + 1.0 - GAP));
            }
        }
    }
    out
}
