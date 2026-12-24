//! Beta 1.7.3 cave carving, applied to one chunk's raw block array after the surface pass.

use crate::java_random::JavaRandom;
use crate::math_helper::{cos, sin};

/// Caves that start up to this many chunks away can reach into the target chunk.
const RANGE: i32 = 8;

const STONE: u8 = 1;
const GRASS: u8 = 2;
const DIRT: u8 = 3;
const LAVA_FLOWING: u8 = 10;

#[derive(Debug, Clone, Default)]
pub struct MapGenCaves;

/// State of one tunnel (or room) while it advances.
struct Tunnel {
    x: f64,
    y: f64,
    z: f64,
    radius: f32,
    yaw: f32,
    pitch: f32,
    /// Vertical squash. Rooms are half as tall as wide.
    height_ratio: f64,
}

struct Carver<'a> {
    rand: JavaRandom,
    cx: i32,
    cz: i32,
    blocks: &'a mut [u8],
}

impl MapGenCaves {
    pub fn new() -> Self {
        Self
    }

    /// Carves every cave that crosses chunk (cx, cz) out of `blocks` (index x<<11 | z<<7 | y).
    pub fn generate(&self, world_seed: i64, cx: i32, cz: i32, blocks: &mut [u8]) {
        let mut carver = Carver { rand: JavaRandom::new(world_seed), cx, cz, blocks };
        let xm = (carver.rand.next_long() / 2).wrapping_mul(2).wrapping_add(1);
        let zm = (carver.rand.next_long() / 2).wrapping_mul(2).wrapping_add(1);
        for sx in cx - RANGE..=cx + RANGE {
            for sz in cz - RANGE..=cz + RANGE {
                let mix = (sx as i64).wrapping_mul(xm).wrapping_add((sz as i64).wrapping_mul(zm));
                carver.rand.set_seed(mix ^ world_seed);
                carver.start_from(sx, sz);
            }
        }
    }
}

impl Carver<'_> {
    fn start_from(&mut self, sx: i32, sz: i32) {
        let r = &mut self.rand;
        let a = r.next_i32_bound(40) + 1;
        let b = r.next_i32_bound(a) + 1;
        let mut systems = r.next_i32_bound(b);
        if r.next_i32_bound(15) != 0 {
            systems = 0;
        }
        for _ in 0..systems {
            let x = (sx * 16 + self.rand.next_i32_bound(16)) as f64;
            let top = self.rand.next_i32_bound(120) + 8;
            let y = self.rand.next_i32_bound(top) as f64;
            let z = (sz * 16 + self.rand.next_i32_bound(16)) as f64;
            let mut tunnels = 1;
            if self.rand.next_i32_bound(4) == 0 {
                let radius = 1.0 + self.rand.next_f32() * 6.0;
                self.carve(Tunnel { x, y, z, radius, yaw: 0.0, pitch: 0.0, height_ratio: 0.5 }, -1, -1);
                tunnels += self.rand.next_i32_bound(4);
            }
            for _ in 0..tunnels {
                let yaw = self.rand.next_f32() * 3.1415927f32 * 2.0;
                let pitch = (self.rand.next_f32() - 0.5) * 2.0 / 8.0;
                let radius = self.rand.next_f32() * 2.0 + self.rand.next_f32();
                self.carve(Tunnel { x, y, z, radius, yaw, pitch, height_ratio: 1.0 }, 0, 0);
            }
        }
    }

    /// Walks a tunnel from `step` to `length`. `step == -1` means a single round room;
    /// `length <= 0` picks a random length.
    fn carve(&mut self, mut t: Tunnel, mut step: i32, mut length: i32) {
        let center_x = (self.cx * 16 + 8) as f64;
        let center_z = (self.cz * 16 + 8) as f64;
        let mut yaw_drift = 0.0f32;
        let mut pitch_drift = 0.0f32;
        let mut rand = JavaRandom::new(self.rand.next_long());
        if length <= 0 {
            let max = RANGE * 16 - 16;
            length = max - rand.next_i32_bound(max / 4);
        }
        let room = step == -1;
        if room {
            step = length / 2;
        }
        let split_at = rand.next_i32_bound(length / 2) + length / 4;
        let steep = rand.next_i32_bound(6) == 0;

        while step < length {
            let half_width = 1.5 + (sin(step as f32 * 3.1415927f32 / length as f32) * t.radius * 1.0) as f64;
            let half_height = half_width * t.height_ratio;
            let flat = cos(t.pitch);
            t.x += (cos(t.yaw) * flat) as f64;
            t.y += sin(t.pitch) as f64;
            t.z += (sin(t.yaw) * flat) as f64;
            t.pitch *= if steep { 0.92 } else { 0.7 };
            t.pitch += pitch_drift * 0.1;
            t.yaw += yaw_drift * 0.1;
            pitch_drift *= 0.9;
            yaw_drift *= 0.75;
            pitch_drift += (rand.next_f32() - rand.next_f32()) * rand.next_f32() * 2.0;
            yaw_drift += (rand.next_f32() - rand.next_f32()) * rand.next_f32() * 4.0;

            if !room && step == split_at && t.radius > 1.0 {
                for turn in [-1.5707964f32, 1.5707964f32] {
                    let radius = rand.next_f32() * 0.5 + 0.5;
                    let branch = Tunnel { x: t.x, y: t.y, z: t.z, radius, yaw: t.yaw + turn, pitch: t.pitch / 3.0, height_ratio: 1.0 };
                    self.carve(branch, step, length);
                }
                return;
            }
            if room || rand.next_i32_bound(4) != 0 {
                let dx = t.x - center_x;
                let dz = t.z - center_z;
                let left = (length - step) as f64;
                let reach = (t.radius + 2.0 + 16.0) as f64;
                if dx * dx + dz * dz - left * left > reach * reach {
                    return;
                }
                let margin = 16.0 + half_width * 2.0;
                let near = t.x >= center_x - 16.0 - half_width * 2.0
                    && t.z >= center_z - 16.0 - half_width * 2.0
                    && t.x <= center_x + margin
                    && t.z <= center_z + margin;
                if near && self.hollow(&t, half_width, half_height) && room {
                    return;
                }
            }
            step += 1;
        }
    }

    /// Removes one ellipsoid. Returns false when water in the shell cancels it.
    fn hollow(&mut self, t: &Tunnel, half_width: f64, half_height: f64) -> bool {
        let floor = |v: f64| v.floor() as i32;
        let (ox, oz) = (self.cx * 16, self.cz * 16);
        let x0 = (floor(t.x - half_width) - ox - 1).max(0);
        let x1 = (floor(t.x + half_width) - ox + 1).min(16);
        let y0 = (floor(t.y - half_height) - 1).max(1);
        let y1 = (floor(t.y + half_height) + 1).min(120);
        let z0 = (floor(t.z - half_width) - oz - 1).max(0);
        let z1 = (floor(t.z + half_width) - oz + 1).min(16);

        for x in x0..x1 {
            for z in z0..z1 {
                let edge_column = x == x0 || x == x1 - 1 || z == z0 || z == z1 - 1;
                let mut y = y1 + 1;
                while y >= y0 - 1 {
                    if (0..128).contains(&y) {
                        if matches!(self.blocks[index(x, y, z)], 8 | 9) {
                            return false;
                        }
                        if y != y0 - 1 && !edge_column {
                            y = y0;
                        }
                    }
                    y -= 1;
                }
            }
        }

        for x in x0..x1 {
            let nx = ((x + ox) as f64 + 0.5 - t.x) / half_width;
            for z in z0..z1 {
                let nz = ((z + oz) as f64 + 0.5 - t.z) / half_width;
                if nx * nx + nz * nz >= 1.0 {
                    continue;
                }
                let mut had_grass = false;
                for y in (y0..y1).rev() {
                    let ny = (y as f64 + 0.5 - t.y) / half_height;
                    if ny <= -0.7 || nx * nx + ny * ny + nz * nz >= 1.0 {
                        continue;
                    }
                    // Beta tests the cell at y but edits the one above it.
                    let i = index(x, y + 1, z);
                    let id = self.blocks[i];
                    had_grass |= id == GRASS;
                    if !matches!(id, STONE | DIRT | GRASS) {
                        continue;
                    }
                    if y < 10 {
                        self.blocks[i] = LAVA_FLOWING;
                    } else {
                        self.blocks[i] = 0;
                        if had_grass && self.blocks[i - 1] == DIRT {
                            self.blocks[i - 1] = GRASS;
                        }
                    }
                }
            }
        }
        true
    }
}

fn index(x: i32, y: i32, z: i32) -> usize {
    ((x * 16 + z) * 128 + y) as usize
}
