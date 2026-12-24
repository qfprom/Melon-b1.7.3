//! Falling rain and snow, and the splashes and sound rain makes on the ground.

use super::batch::{Blend, State, Vertex};
use super::block_info::{self as info, Fluid};
use super::canvas::{blended, push_quad, Canvas};
use super::environment::Dimension;
use super::mat::IDENTITY;
use super::particles::Particles;
use super::source::{brightness, cell, rain_floor, Precipitation, Sound, WorldSource, HEIGHT};
use super::util::{floor, Gauss};
use melon_core::java_random::JavaRandom;

/// Every column has its own fixed look.
fn column_seed(x: i32, z: i32) -> i32 {
    let (x2, z2) = (x.wrapping_mul(x), z.wrapping_mul(z));
    x2.wrapping_mul(3121)
        .wrapping_add(x.wrapping_mul(45238971))
        .wrapping_add(z2.wrapping_mul(418711))
        .wrapping_add(z.wrapping_mul(13761))
}

fn precipitation(w: &dyn WorldSource, x: i32, z: i32) -> Precipitation {
    match w.dimension() {
        Dimension::Overworld => w.climate(x, z).precipitation(),
        _ => Precipitation::None,
    }
}

/// Draws the sheets of rain and snow around the viewer. `pos` is the position at this tick, `eye` the
/// interpolated one; `ticks` counts rendered world ticks.
pub fn draw(c: &mut impl Canvas, w: &dyn WorldSource, pos: [f64; 3], eye: [f64; 3], ticks: i32, partial: f32, fancy: bool) {
    let strength = w.rain(partial);
    if strength <= 0.0 {
        return;
    }
    let reach = if fancy { 10 } else { 5 };
    let (cx, cy, cz) = (floor(pos[0]), floor(pos[1]), floor(pos[2]));
    let columns: Vec<(i32, i32, Precipitation)> = (cx - reach..=cx + reach)
        .flat_map(|x| (cz - reach..=cz + reach).map(move |z| (x, z)))
        .map(|(x, z)| (x, z, precipitation(w, x, z)))
        .collect();
    let state = State { cull: false, alpha_ref: 0.01, ..blended(Blend::Alpha) };

    for (kind, texture) in
        [(Precipitation::Snow, "environment/snow.png"), (Precipitation::Rain, "environment/rain.png")]
    {
        let mut verts: Vec<Vertex> = Vec::new();
        for &(x, z, falls) in &columns {
            if falls != kind {
                continue;
            }
            let ground = rain_floor(w, x, z);
            let ground = if kind == Precipitation::Snow { ground.max(0) } else { ground };
            let (low, high) = ((cy - reach).max(ground), (cy + reach).max(ground));
            if low == high {
                continue;
            }
            let (dx, dz) = (f64::from(x as f32 + 0.5) - pos[0], f64::from(z as f32 + 0.5) - pos[2]);
            let away = (dx * dx + dz * dz).sqrt() as f32 / reach as f32;
            let seed = column_seed(x, z);
            let (light, alpha, shift) = if kind == Precipitation::Snow {
                let mut rand = Gauss::new(i64::from(seed));
                let clock = ticks as f32 + partial;
                let fall = ((ticks & 511) as f32 + partial) / 512.0;
                let u = rand.next_f32() + clock * 0.01 * rand.next() as f32;
                let v = rand.next_f32() + clock * rand.next() as f32 * 0.001;
                let light = brightness(w, x, ground.max(floor(eye[1])), z);
                (light, (1.0 - away * away) * 0.3 + 0.5, [u, fall, v])
            } else {
                let mut rand = JavaRandom::new(i64::from(seed));
                let phase = ticks.wrapping_add(seed) & 31;
                let fall = (phase as f32 + partial) / 32.0 * (3.0 + rand.next_f32());
                let light = brightness(w, x, HEIGHT, z) * 0.85 + 0.15;
                (light, (1.0 - away * away) * 0.5 + 0.5, [0.0, fall, 0.0])
            };
            let color = [light, light, light, alpha * strength];
            let v_at = |y: i32| y as f32 / 4.0 + shift[1] + shift[2];
            let place = |x: f64, y: i32, z: f64| {
                [(x - eye[0]) as f32, (f64::from(y) - eye[1]) as f32, (z - eye[2]) as f32]
            };
            let (fx, fz) = (f64::from(x), f64::from(z));
            // two crossed sheets
            for (a, b) in [((0.0, 0.5), (1.0, 0.5)), ((0.5, 0.0), (0.5, 1.0))] {
                push_quad(
                    &mut verts,
                    [
                        place(fx + a.0, low, fz + a.1),
                        place(fx + b.0, low, fz + b.1),
                        place(fx + b.0, high, fz + b.1),
                        place(fx + a.0, high, fz + a.1),
                    ],
                    [
                        [shift[0], v_at(low)],
                        [1.0 + shift[0], v_at(low)],
                        [1.0 + shift[0], v_at(high)],
                        [shift[0], v_at(high)],
                    ],
                    color,
                );
            }
        }
        c.triangles(texture, &verts, &IDENTITY, &state);
    }
}

/// Rain hitting the ground near the viewer.
pub struct Splashes {
    rand: JavaRandom,
    quiet: i32,
}

impl Default for Splashes {
    fn default() -> Self {
        Self { rand: JavaRandom::new(0), quiet: 0 }
    }
}

impl Splashes {
    /// One tick. Adds drops (steam on lava) and returns the sound to play, if any.
    pub fn tick(
        &mut self,
        w: &dyn WorldSource,
        pos: [f64; 3],
        ticks: i32,
        fancy: bool,
        particles: &mut Particles,
    ) -> Option<Sound> {
        const REACH: i32 = 10;
        let strength = w.rain(1.0) / if fancy { 1.0 } else { 2.0 };
        if strength == 0.0 {
            return None;
        }
        self.rand.set_seed(i64::from(ticks).wrapping_mul(312987231));
        let (cx, cy, cz) = (floor(pos[0]), floor(pos[1]), floor(pos[2]));
        let mut heard = [0.0; 3];
        let mut drops = 0;
        for _ in 0..(100.0 * strength * strength) as i32 {
            let x = cx + self.rand.next_i32_bound(REACH) - self.rand.next_i32_bound(REACH);
            let z = cz + self.rand.next_i32_bound(REACH) - self.rand.next_i32_bound(REACH);
            let y = rain_floor(w, x, z);
            if y > cy + REACH || y < cy - REACH || precipitation(w, x, z) != Precipitation::Rain {
                continue;
            }
            let (fx, fz) = (self.rand.next_f32(), self.rand.next_f32());
            let below = cell(w, x, y - 1, z);
            if below.id == 0 {
                continue;
            }
            let bottom = w.selection_box(x, y - 1, z)[1] - f64::from(y - 1);
            let at = [
                f64::from(x as f32 + fx),
                f64::from(y as f32 + 0.1) - bottom,
                f64::from(z as f32 + fz),
            ];
            if info::fluid(below.id) == Some(Fluid::Lava) {
                particles.add_smoke(at, [0.0; 3], 1.0);
                continue;
            }
            drops += 1;
            if self.rand.next_i32_bound(drops) == 0 {
                heard = at;
            }
            particles.add_rain(at);
        }
        if drops == 0 {
            return None;
        }
        let roll = self.rand.next_i32_bound(3);
        self.quiet += 1;
        if roll >= self.quiet - 1 {
            return None;
        }
        self.quiet = 0;
        // muffled when it falls on a roof above the viewer
        let roof = heard[1] > pos[1] + 1.0 && rain_floor(w, cx, cz) > cy;
        let (volume, pitch) = if roof { (0.1, 0.5) } else { (0.2, 1.0) };
        Some(Sound { name: "ambient.weather.rain", pos: heard, volume, pitch })
    }
}
