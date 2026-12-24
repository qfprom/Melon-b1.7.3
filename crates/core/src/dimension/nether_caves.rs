//! Tunnels through the Nether.

use crate::java_random::JavaRandom;
use crate::math_helper::{cos, sin};
use std::f32::consts::PI;

use super::blocks::*;

/// Chunks around the target whose tunnels can reach it.
const REACH: i32 = 8;

fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// Odd multiplier drawn from the world seed.
pub(super) fn odd_long(rand: &mut JavaRandom) -> i64 {
    (rand.next_long() / 2).wrapping_mul(2).wrapping_add(1)
}

/// Direction, size and progress of one tunnel.
struct Tunnel {
    pos: [f64; 3],
    width: f32,
    yaw: f32,
    pitch: f32,
    step: i32,
    length: i32,
    squash: f64,
}

pub fn carve(world_seed: i64, cx: i32, cz: i32, blocks: &mut [u8]) {
    let mut rand = JavaRandom::new(world_seed);
    let mx = odd_long(&mut rand);
    let mz = odd_long(&mut rand);
    let mut carver = Carver { rand, cx, cz, blocks };
    for ox in cx - REACH..=cx + REACH {
        for oz in cz - REACH..=cz + REACH {
            let mixed = (ox as i64).wrapping_mul(mx).wrapping_add((oz as i64).wrapping_mul(mz));
            carver.rand.set_seed(mixed ^ world_seed);
            carver.start_from(ox, oz);
        }
    }
}

struct Carver<'a> {
    rand: JavaRandom,
    cx: i32,
    cz: i32,
    blocks: &'a mut [u8],
}

impl Carver<'_> {
    fn start_from(&mut self, ox: i32, oz: i32) {
        let r = &mut self.rand;
        let a = r.next_i32_bound(10) + 1;
        let b = r.next_i32_bound(a) + 1;
        let mut count = r.next_i32_bound(b);
        if r.next_i32_bound(5) != 0 {
            count = 0;
        }
        for _ in 0..count {
            let x = ox.wrapping_mul(16).wrapping_add(self.rand.next_i32_bound(16)) as f64;
            let y = self.rand.next_i32_bound(128) as f64;
            let z = oz.wrapping_mul(16).wrapping_add(self.rand.next_i32_bound(16)) as f64;
            let mut branches = 1;
            if self.rand.next_i32_bound(4) == 0 {
                let width = 1.0 + self.rand.next_f32() * 6.0;
                self.dig(Tunnel { pos: [x, y, z], width, yaw: 0.0, pitch: 0.0, step: -1, length: -1, squash: 0.5 });
                branches += self.rand.next_i32_bound(4);
            }
            for _ in 0..branches {
                let yaw = self.rand.next_f32() * PI * 2.0;
                let pitch = (self.rand.next_f32() - 0.5) * 2.0 / 8.0;
                let width = self.rand.next_f32() * 2.0 + self.rand.next_f32();
                self.dig(Tunnel { pos: [x, y, z], width: width * 2.0, yaw, pitch, step: 0, length: 0, squash: 0.5 });
            }
        }
    }

    /// Follows one tunnel. `step` of -1 makes a single round room instead.
    fn dig(&mut self, t: Tunnel) {
        let Tunnel { pos: [mut x, mut y, mut z], width, mut yaw, mut pitch, mut step, mut length, squash } = t;
        let mid_x = (self.cx * 16 + 8) as f64;
        let mid_z = (self.cz * 16 + 8) as f64;
        let (mut yaw_drift, mut pitch_drift) = (0.0f32, 0.0f32);
        let mut rand = JavaRandom::new(self.rand.next_long());
        if length <= 0 {
            let longest = REACH * 16 - 16;
            length = longest - rand.next_i32_bound(longest / 4);
        }
        let room = step == -1;
        if room {
            step = length / 2;
        }
        let fork = rand.next_i32_bound(length / 2) + length / 4;
        let steep = rand.next_i32_bound(6) == 0;
        while step < length {
            let radius = 1.5 + (sin(step as f32 * PI / length as f32) * width) as f64;
            let half_height = radius * squash;
            let level = cos(pitch);
            x += (cos(yaw) * level) as f64;
            y += sin(pitch) as f64;
            z += (sin(yaw) * level) as f64;
            pitch *= if steep { 0.92 } else { 0.7 };
            pitch += pitch_drift * 0.1;
            yaw += yaw_drift * 0.1;
            pitch_drift *= 0.9;
            yaw_drift *= 0.75;
            pitch_drift += (rand.next_f32() - rand.next_f32()) * rand.next_f32() * 2.0;
            yaw_drift += (rand.next_f32() - rand.next_f32()) * rand.next_f32() * 4.0;
            if !room && step == fork && width > 1.0 {
                for side in [-1.5707964f32, 1.5707964] {
                    let width = rand.next_f32() * 0.5 + 0.5;
                    let (yaw, pitch) = (yaw + side, pitch / 3.0);
                    self.dig(Tunnel { pos: [x, y, z], width, yaw, pitch, step, length, squash: 1.0 });
                }
                return;
            }
            let here = step;
            step += 1;
            if !room && rand.next_i32_bound(4) == 0 {
                continue;
            }
            let (dx, dz) = (x - mid_x, z - mid_z);
            let left = (length - here) as f64;
            let limit = (width + 2.0 + 16.0) as f64;
            if dx * dx + dz * dz - left * left > limit * limit {
                return;
            }
            let span = 16.0 + radius * 2.0;
            if x < mid_x - span || z < mid_z - span || x > mid_x + span || z > mid_z + span {
                continue;
            }
            if self.hollow([x, y, z], radius, half_height) && room {
                break;
            }
        }
    }

    /// Clears an ellipsoid. Returns false, changing nothing, when its shell touches lava.
    fn hollow(&mut self, [x, y, z]: [f64; 3], radius: f64, half_height: f64) -> bool {
        let (bx, bz) = (self.cx * 16, self.cz * 16);
        let x0 = (floor(x - radius) - bx - 1).max(0);
        let x1 = (floor(x + radius) - bx + 1).min(16);
        let y0 = (floor(y - half_height) - 1).max(1);
        let y1 = (floor(y + half_height) + 1).min(120);
        let z0 = (floor(z - radius) - bz - 1).max(0);
        let z1 = (floor(z + radius) - bz + 1).min(16);
        for lx in x0..x1 {
            for lz in z0..z1 {
                let wall = lx == x0 || lx == x1 - 1 || lz == z0 || lz == z1 - 1;
                let mut ly = y1 + 1;
                while ly >= y0 - 1 {
                    if (0..128).contains(&ly) && is_lava(self.blocks[column(lx, lz) + ly as usize]) {
                        return false;
                    }
                    // Inside the walls only the top and bottom layers matter.
                    if ly != y0 - 1 && !wall {
                        ly = y0;
                    }
                    ly -= 1;
                }
            }
        }
        for lx in x0..x1 {
            let ex = ((lx + bx) as f64 + 0.5 - x) / radius;
            for lz in z0..z1 {
                let ez = ((lz + bz) as f64 + 0.5 - z) / radius;
                for ly in (y0..y1).rev() {
                    let ey = (ly as f64 + 0.5 - y) / half_height;
                    if ey > -0.7 && ex * ex + ey * ey + ez * ez < 1.0 {
                        // The block cleared sits one above the point tested.
                        let b = &mut self.blocks[column(lx, lz) + ly as usize + 1];
                        if matches!(*b, NETHERRACK | DIRT | GRASS) {
                            *b = AIR;
                        }
                    }
                }
            }
        }
        true
    }
}

fn column(lx: i32, lz: i32) -> usize {
    ((lx * 16 + lz) * 128) as usize
}
