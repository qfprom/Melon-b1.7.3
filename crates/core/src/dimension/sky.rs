//! Sky dimension: floating islands with the overworld's features. Unreachable in normal play.

use super::blocks::*;
use super::nether::{chunk_seed, index, mix};
use crate::block::glue::LiveWorld;
use crate::caves::MapGenCaves;
use crate::java_random::JavaRandom;
use crate::noise::{Grid, OctaveNoise};
use crate::populate::{populate_site, Site};
use crate::world::{Chunk, Climate, Generator, World};
use crate::worldgen::BetaBiome;

pub struct SkyGenerator {
    seed: i64,
    low: OctaveNoise,
    high: OctaveNoise,
    blend: OctaveNoise,
    depth: OctaveNoise,
    trees: OctaveNoise,
}

/// The temperature everywhere. Snow falls below 0.5, which high ground just reaches.
const TEMPERATURE: f64 = 0.5;

/// Density samples per chunk: 3x3 columns 8 blocks apart, 33 levels 4 blocks apart.
const COLS: usize = 3;
const LEVELS: usize = 33;

impl SkyGenerator {
    pub fn new(seed: i64) -> Self {
        let mut r = JavaRandom::new(seed);
        let low = OctaveNoise::new(&mut r, 16);
        let high = OctaveNoise::new(&mut r, 16);
        let blend = OctaveNoise::new(&mut r, 8);
        OctaveNoise::new(&mut r, 4); // beach noise, sampled by the real generator but never used
        let depth = OctaveNoise::new(&mut r, 4);
        // Two more that the real generator samples but never uses.
        OctaveNoise::new(&mut r, 10);
        OctaveNoise::new(&mut r, 16);
        let trees = OctaveNoise::new(&mut r, 8);
        Self { seed, low, high, blend, depth, trees }
    }

    /// Block ids of one chunk before populate, laid out as in [`super::NetherGenerator::generate`].
    pub fn generate(&self, cx: i32, cz: i32) -> Vec<u8> {
        let mut blocks = self.shape(cx, cz);
        self.surface(cx, cz, &mut blocks);
        MapGenCaves::new().generate(self.seed, cx, cz, &mut blocks);
        blocks
    }

    fn density(&self, cx: i32, cz: i32) -> Vec<f64> {
        let (h, v) = (684.412 * 2.0, 684.412);
        let grid = |sx: f64, sy: f64| Grid {
            origin: [(cx * 2) as f64, 0.0, (cz * 2) as f64],
            size: [COLS, LEVELS, COLS],
            scale: [sx, sy, sx],
        };
        let blend = self.blend.sample(&grid(h / 80.0, v / 160.0));
        let low = self.low.sample(&grid(h, v));
        let high = self.high.sample(&grid(h, v));
        let fade = |d: f64, f: f32| d * (1.0 - f as f64) + -30.0 * f as f64;
        (0..blend.len())
            .map(|i| {
                let y = i % LEVELS;
                let (a, b) = (low[i] / 512.0, high[i] / 512.0);
                let t = (blend[i] / 10.0 + 1.0) / 2.0;
                let mut d = if t < 0.0 {
                    a
                } else if t > 1.0 {
                    b
                } else {
                    mix(t, a, b)
                } - 8.0;
                if y > 1 {
                    d = fade(d, (y - 1) as f32 / 31.0);
                }
                if y < 8 {
                    d = fade(d, (8 - y) as f32 / 7.0);
                }
                d
            })
            .collect()
    }

    fn shape(&self, cx: i32, cz: i32) -> Vec<u8> {
        let density = self.density(cx, cz);
        let at = |i: usize, k: usize, l: usize| density[(i * COLS + k) * LEVELS + l];
        let mut blocks = vec![AIR; 32768];
        for i in 0..COLS - 1 {
            for k in 0..COLS - 1 {
                for l in 0..LEVELS - 1 {
                    let corners = [(i, k), (i, k + 1), (i + 1, k), (i + 1, k + 1)];
                    let mut v = corners.map(|(i, k)| at(i, k, l));
                    let rise: [f64; 4] = std::array::from_fn(|c| (at(corners[c].0, corners[c].1, l + 1) - v[c]) * 0.25);
                    for dy in 0..4 {
                        let (mut a, mut b) = (v[0], v[1]);
                        let (step_a, step_b) = ((v[2] - v[0]) * 0.125, (v[3] - v[1]) * 0.125);
                        for dx in 0..8 {
                            let mut d = a;
                            let step = (b - a) * 0.125;
                            for dz in 0..8 {
                                if d > 0.0 {
                                    blocks[index(i * 8 + dx, l * 4 + dy, k * 8 + dz)] = STONE;
                                }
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

    /// Grass over dirt on every top surface.
    fn surface(&self, cx: i32, cz: i32, blocks: &mut [u8]) {
        const S: f64 = 0.0625;
        let mut rand = JavaRandom::new(chunk_seed(cx, cz));
        let origin = [(cx * 16) as f64, (cz * 16) as f64, 0.0];
        let depth = self.depth.sample(&Grid { origin, size: [16, 16, 1], scale: [S; 3] });
        for z in 0..16 {
            for x in 0..16 {
                let layer = (depth[z + x * 16] / 3.0 + 3.0 + rand.next_f64() * 0.25) as i32;
                let (top, fill) = if layer > 0 { (GRASS, DIRT) } else { (AIR, STONE) };
                let mut left = -1;
                for y in (0..128).rev() {
                    let b = &mut blocks[index(x, y, z)];
                    if *b == AIR {
                        left = -1;
                    } else if left == -1 {
                        left = layer;
                        *b = top;
                    } else if left > 0 {
                        left -= 1;
                        *b = fill;
                    }
                }
            }
        }
    }
}

impl Generator for SkyGenerator {
    fn generate(&self, cx: i32, cz: i32) -> Chunk {
        Chunk::from_blocks(cx, cz, SkyGenerator::generate(self, cx, cz))
    }

    fn populate(&self, world: &mut World, cx: i32, cz: i32) {
        let site = Site {
            seed: self.seed,
            cx,
            cz,
            biome: BetaBiome::Sky,
            tree_noise: self.trees.noise2((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5),
            snow_temps: vec![TEMPERATURE; 256],
        };
        populate_site(&mut LiveWorld(world), &site);
    }

    /// It neither rains nor snows.
    fn climate(&self, _x: i32, _z: i32) -> Climate {
        Climate::default()
    }
}
