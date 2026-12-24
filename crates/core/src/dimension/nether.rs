//! Nether terrain and populate.

use super::blocks::*;
use super::nether_caves;
use super::space::{mushroom_can_stay, EditSpace};
use crate::java_random::JavaRandom;
use crate::noise::{Grid, OctaveNoise};

/// Generates Nether chunks for one world seed.
///
/// `generate` reseeds the generator per chunk, `populate` does not: it carries on from whatever chunk was
/// generated or populated last. Features therefore depend on the order of calls, as in the real game.
pub struct NetherGenerator {
    seed: i64,
    rand: JavaRandom,
    low: OctaveNoise,
    high: OctaveNoise,
    blend: OctaveNoise,
    patches: OctaveNoise,
    depth: OctaveNoise,
}

/// Density samples per chunk: 5x5 columns 4 blocks apart, 17 levels 8 blocks apart.
const COLS: usize = 5;
const LEVELS: usize = 17;
const LAVA_LEVEL: usize = 32;

/// Block index inside a chunk array, the layout used by saves and packets.
#[inline]
pub(super) fn index(x: usize, y: usize, z: usize) -> usize {
    x << 11 | z << 7 | y
}

/// Seed of a chunk's own random sequence.
pub(super) fn chunk_seed(cx: i32, cz: i32) -> i64 {
    (cx as i64).wrapping_mul(341873128712).wrapping_add((cz as i64).wrapping_mul(132897987541))
}

pub(super) fn mix(t: f64, a: f64, b: f64) -> f64 {
    a + (b - a) * t
}

impl NetherGenerator {
    pub fn new(seed: i64) -> Self {
        let mut r = JavaRandom::new(seed);
        let low = OctaveNoise::new(&mut r, 16);
        let high = OctaveNoise::new(&mut r, 16);
        let blend = OctaveNoise::new(&mut r, 8);
        let patches = OctaveNoise::new(&mut r, 4);
        let depth = OctaveNoise::new(&mut r, 4);
        // Two further noises exist in the real generator. Their samples never reach the terrain, but creating
        // them moves the generator, which a populate before any generate would see.
        OctaveNoise::new(&mut r, 10);
        OctaveNoise::new(&mut r, 16);
        Self { seed, rand: r, low, high, blend, patches, depth }
    }

    /// The generator that `populate` carries on with. Someone who generates chunks ahead of time has to put
    /// it where the real order of calls would have left it.
    pub fn rand(&mut self) -> &mut JavaRandom {
        &mut self.rand
    }

    /// Terrain, surface and tunnels of one chunk: 32768 ids, y fastest, then z, then x. Metadata, both light
    /// arrays and the height map of a fresh Nether chunk are all zero.
    pub fn generate(&mut self, cx: i32, cz: i32) -> Vec<u8> {
        self.rand.set_seed(chunk_seed(cx, cz));
        let mut blocks = self.shape(cx, cz);
        self.surface(cx, cz, &mut blocks);
        nether_caves::carve(self.seed, cx, cz, &mut blocks);
        blocks
    }

    fn density(&self, cx: i32, cz: i32) -> Vec<f64> {
        let (h, v) = (684.412, 2053.236);
        let grid = |sx: f64, sy: f64| Grid {
            origin: [(cx * 4) as f64, 0.0, (cz * 4) as f64],
            size: [COLS, LEVELS, COLS],
            scale: [sx, sy, sx],
        };
        let blend = self.blend.sample(&grid(h / 80.0, v / 60.0));
        let low = self.low.sample(&grid(h, v));
        let high = self.high.sample(&grid(h, v));
        // Three waves over the height, closed off at floor and ceiling.
        let profile: [f64; LEVELS] = std::array::from_fn(|y| {
            let wave = (y as f64 * std::f64::consts::PI * 6.0 / LEVELS as f64).cos() * 2.0;
            let near = 4.0 - y.min(LEVELS - 1 - y) as f64;
            if near > 0.0 {
                wave - near * near * near * 10.0
            } else {
                wave
            }
        });
        (0..blend.len())
            .map(|i| {
                let y = i % LEVELS;
                let (a, b) = (low[i] / 512.0, high[i] / 512.0);
                let t = (blend[i] / 10.0 + 1.0) / 2.0;
                let d = if t < 0.0 {
                    a
                } else if t > 1.0 {
                    b
                } else {
                    mix(t, a, b)
                } - profile[y];
                if y > LEVELS - 4 {
                    let fade = ((y - (LEVELS - 4)) as f32 / 3.0) as f64;
                    d * (1.0 - fade) + -10.0 * fade
                } else {
                    d
                }
            })
            .collect()
    }

    /// Fills the density grid in by adding steps, in the order that keeps rounding identical.
    fn shape(&self, cx: i32, cz: i32) -> Vec<u8> {
        let density = self.density(cx, cz);
        let at = |i: usize, k: usize, l: usize| density[(i * COLS + k) * LEVELS + l];
        let mut blocks = vec![AIR; 32768];
        for i in 0..COLS - 1 {
            for k in 0..COLS - 1 {
                for l in 0..LEVELS - 1 {
                    let corners = [(i, k), (i, k + 1), (i + 1, k), (i + 1, k + 1)];
                    let mut v = corners.map(|(i, k)| at(i, k, l));
                    let rise: [f64; 4] = std::array::from_fn(|c| {
                        let (i, k) = corners[c];
                        (at(i, k, l + 1) - v[c]) * 0.125
                    });
                    for dy in 0..8 {
                        let y = l * 8 + dy;
                        let (mut a, mut b) = (v[0], v[1]);
                        let (step_a, step_b) = ((v[2] - v[0]) * 0.25, (v[3] - v[1]) * 0.25);
                        for dx in 0..4 {
                            let mut d = a;
                            let step = (b - a) * 0.25;
                            for dz in 0..4 {
                                blocks[index(i * 4 + dx, y, k * 4 + dz)] = if d > 0.0 {
                                    NETHERRACK
                                } else if y < LAVA_LEVEL {
                                    LAVA
                                } else {
                                    AIR
                                };
                                d += step;
                            }
                            a += step_a;
                            b += step_b;
                        }
                        for c in 0..4 {
                            v[c] += rise[c];
                        }
                    }
                }
            }
        }
        blocks
    }

    /// Bedrock at both ends, soul sand and gravel around lava level.
    fn surface(&mut self, cx: i32, cz: i32, blocks: &mut [u8]) {
        const S: f64 = 0.03125;
        const SHORE: usize = 64;
        let (ox, oz) = ((cx * 16) as f64, (cz * 16) as f64);
        // Two of the three maps are cut from the noise volume with their second axis along Y.
        let sand = self.patches.sample(&Grid { origin: [ox, oz, 0.0], size: [16, 16, 1], scale: [S, S, 1.0] });
        let gravel = self.patches.sample(&Grid { origin: [ox, 109.0134, oz], size: [16, 1, 16], scale: [S, 1.0, S] });
        let depth = self.depth.sample(&Grid { origin: [ox, oz, 0.0], size: [16, 16, 1], scale: [S * 2.0; 3] });
        let r = &mut self.rand;
        for z in 0..16 {
            for x in 0..16 {
                // The maps are stored x first but read z first, so patches are mirrored across the diagonal.
                let n = z + x * 16;
                let sandy = sand[n] + r.next_f64() * 0.2 > 0.0;
                let gravelly = gravel[n] + r.next_f64() * 0.2 > 0.0;
                let layer = (depth[n] / 3.0 + 3.0 + r.next_f64() * 0.25) as i32;
                let mut left = -1;
                let (mut top, mut fill) = (NETHERRACK, NETHERRACK);
                for y in (0..128usize).rev() {
                    let b = &mut blocks[index(x, y, z)];
                    if y as i32 >= 127 - r.next_i32_bound(5) || y as i32 <= r.next_i32_bound(5) {
                        *b = BEDROCK;
                        continue;
                    }
                    match *b {
                        AIR => left = -1,
                        NETHERRACK if left == -1 => {
                            if layer <= 0 {
                                (top, fill) = (AIR, NETHERRACK);
                            } else if (SHORE - 4..=SHORE + 1).contains(&y) {
                                (top, fill) = match (sandy, gravelly) {
                                    (true, _) => (SOUL_SAND, SOUL_SAND),
                                    (false, true) => (GRAVEL, NETHERRACK),
                                    _ => (NETHERRACK, NETHERRACK),
                                };
                            }
                            if y < SHORE && top == AIR {
                                top = LAVA;
                            }
                            left = layer;
                            *b = if y >= SHORE - 1 { top } else { fill };
                        }
                        NETHERRACK if left > 0 => {
                            left -= 1;
                            *b = fill;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Adds springs, fire, glowstone and mushrooms around the corner shared with (cx+1, cz+1). Those three
    /// neighbours must be loaded.
    pub fn populate(&mut self, w: &mut impl EditSpace, cx: i32, cz: i32) {
        let r = &mut self.rand;
        let spot = |r: &mut JavaRandom, height: i32, floor: i32| {
            let x = cx * 16 + r.next_i32_bound(16) + 8;
            let y = r.next_i32_bound(height) + floor;
            let z = cz * 16 + r.next_i32_bound(16) + 8;
            (x, y, z)
        };
        for _ in 0..8 {
            let at = spot(r, 120, 4);
            lava_spring(w, r, at);
        }
        let fires = nested(r) + 1;
        for _ in 0..fires {
            let at = spot(r, 120, 4);
            fire_patch(w, r, at);
        }
        // Two glowstone passes: a few clusters off the floor and ceiling, then ten anywhere.
        let clusters = nested(r);
        for _ in 0..clusters {
            let at = spot(r, 120, 4);
            glowstone_cluster(w, r, at);
        }
        for _ in 0..10 {
            let at = spot(r, 128, 0);
            glowstone_cluster(w, r, at);
        }
        for id in [BROWN_MUSHROOM, RED_MUSHROOM] {
            r.next_i32_bound(1); // a one in one chance, still drawn
            let at = spot(r, 128, 0);
            mushroom_patch(w, r, at, id);
        }
    }
}

/// Chunks to populate, in order, right after chunk (cx, cz) was loaded. A chunk is due once it and its
/// neighbours at +x, +z and +x+z are loaded. Skip those already populated, and mark each one before
/// populating it.
pub fn due_after_load(cx: i32, cz: i32, loaded: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    [(cx, cz), (cx - 1, cz), (cx, cz - 1), (cx - 1, cz - 1)]
        .into_iter()
        .filter(|&(x, z)| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|&(dx, dz)| loaded(x + dx, z + dz)))
        .collect()
}

fn nested(r: &mut JavaRandom) -> i32 {
    let bound = r.next_i32_bound(10) + 1;
    r.next_i32_bound(bound)
}

/// Offset scattered evenly around zero, up to `n - 1` each way.
fn spread(r: &mut JavaRandom, n: i32) -> i32 {
    r.next_i32_bound(n) - r.next_i32_bound(n)
}

fn scatter(r: &mut JavaRandom, (x, y, z): (i32, i32, i32)) -> (i32, i32, i32) {
    (x + spread(r, 8), y + spread(r, 4), z + spread(r, 8))
}

/// Lava source in a netherrack pocket that is open on one side. It flows out at once.
fn lava_spring(w: &mut impl EditSpace, r: &mut JavaRandom, (x, y, z): (i32, i32, i32)) {
    if w.id(x, y + 1, z) != NETHERRACK || !matches!(w.id(x, y, z), AIR | NETHERRACK) {
        return;
    }
    let around = [(-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0)];
    let count = |id| around.iter().filter(|&&(dx, dy, dz)| w.id(x + dx, y + dy, z + dz) == id).count();
    if count(NETHERRACK) == 4 && count(AIR) == 1 {
        w.set(x, y, z, FLOWING_LAVA);
        w.flow_now(x, y, z, FLOWING_LAVA, r);
    }
}

fn fire_patch(w: &mut impl EditSpace, r: &mut JavaRandom, at: (i32, i32, i32)) {
    for _ in 0..64 {
        let (x, y, z) = scatter(r, at);
        if w.id(x, y, z) == AIR && w.id(x, y - 1, z) == NETHERRACK {
            w.set(x, y, z, FIRE);
        }
    }
}

/// Grows down from the ceiling by adding blocks that touch exactly one block already placed.
fn glowstone_cluster(w: &mut impl EditSpace, r: &mut JavaRandom, (x, y, z): (i32, i32, i32)) {
    if w.id(x, y, z) != AIR || w.id(x, y + 1, z) != NETHERRACK {
        return;
    }
    w.set(x, y, z, GLOWSTONE);
    for _ in 0..1500 {
        let (px, py, pz) = (x + spread(r, 8), y - r.next_i32_bound(12), z + spread(r, 8));
        if w.id(px, py, pz) != AIR {
            continue;
        }
        let touching = [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)]
            .iter()
            .filter(|&&(dx, dy, dz)| w.id(px + dx, py + dy, pz + dz) == GLOWSTONE)
            .count();
        if touching == 1 {
            w.set(px, py, pz, GLOWSTONE);
        }
    }
}

fn mushroom_patch(w: &mut impl EditSpace, r: &mut JavaRandom, at: (i32, i32, i32), id: u8) {
    for _ in 0..64 {
        let (x, y, z) = scatter(r, at);
        if w.id(x, y, z) == AIR && mushroom_can_stay(w, x, y, z) {
            w.set_quiet(x, y, z, id);
        }
    }
}
