//! Beta 1.7.3 overworld generation: climate, biomes and the unpopulated chunk
//! (shape, then surface, then caves). Features are placed later by [`crate::populate`].

use crate::caves::MapGenCaves;
use crate::java_random::JavaRandom;
use crate::noise::{OctaveNoise, OctaveSimplexNoise};

const STONE: u8 = 1;
const GRASS: u8 = 2;
const DIRT: u8 = 3;
const BEDROCK: u8 = 7;
const WATER: u8 = 9;
const SAND: u8 = 12;
const GRAVEL: u8 = 13;
const SANDSTONE: u8 = 24;
const ICE: u8 = 79;

pub const SEA_LEVEL: i32 = 64;
const CHUNK_BLOCKS: usize = 16 * 16 * 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BetaBiome {
    Rainforest,
    Swampland,
    SeasonalForest,
    Forest,
    Savanna,
    Shrubland,
    Taiga,
    Desert,
    Plains,
    /// Defined by Beta but never chosen by the climate table.
    IceDesert,
    Tundra,
    /// The Sky dimension's only biome. The climate table never returns it.
    Sky,
}

impl BetaBiome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rainforest => "Rainforest",
            Self::Swampland => "Swampland",
            Self::SeasonalForest => "Seasonal Forest",
            Self::Forest => "Forest",
            Self::Savanna => "Savanna",
            Self::Shrubland => "Shrubland",
            Self::Taiga => "Taiga",
            Self::Desert => "Desert",
            Self::Plains => "Plains",
            Self::IceDesert => "Ice Desert",
            Self::Tundra => "Tundra",
            Self::Sky => "Sky",
        }
    }

    /// Surface block and the block below it.
    pub fn top_filler(self) -> (u8, u8) {
        match self {
            Self::Desert | Self::IceDesert => (SAND, SAND),
            _ => (GRASS, DIRT),
        }
    }

    pub fn has_snow(self) -> bool {
        matches!(self, Self::Taiga | Self::IceDesert | Self::Tundra)
    }

    /// False for the two deserts and for snowy biomes.
    pub fn has_rain(self) -> bool {
        !self.has_snow() && !matches!(self, Self::Desert | Self::Sky)
    }
}

/// Biome rule on exact climate values.
pub fn biome_from_climate(temp: f32, hum: f32) -> BetaBiome {
    let hum = hum * temp;
    if temp < 0.1 {
        BetaBiome::Tundra
    } else if hum < 0.2 {
        if temp < 0.5 {
            BetaBiome::Tundra
        } else if temp < 0.95 {
            BetaBiome::Savanna
        } else {
            BetaBiome::Desert
        }
    } else if hum > 0.5 && temp < 0.7 {
        BetaBiome::Swampland
    } else if temp < 0.5 {
        BetaBiome::Taiga
    } else if temp < 0.97 {
        if hum < 0.35 {
            BetaBiome::Shrubland
        } else {
            BetaBiome::Forest
        }
    } else if hum < 0.45 {
        BetaBiome::Plains
    } else if hum < 0.9 {
        BetaBiome::SeasonalForest
    } else {
        BetaBiome::Rainforest
    }
}

/// Biome as the world sees it: Beta rounds the climate down to a 64x64 table first.
pub fn biome_from_climate_64(temp: f64, hum: f64) -> BetaBiome {
    let quantize = |v: f64| (v * 63.0) as i32 as f32 / 63.0;
    biome_from_climate(quantize(temp), quantize(hum))
}

/// Climate of a rectangle, ordered x, then z.
#[derive(Debug, Clone)]
pub struct Climate {
    pub temps: Vec<f64>,
    pub hums: Vec<f64>,
    pub biomes: Vec<BetaBiome>,
}

#[derive(Debug, Clone)]
pub struct BiomeSource {
    temperature: OctaveSimplexNoise,
    humidity: OctaveSimplexNoise,
    detail: OctaveSimplexNoise,
}

impl BiomeSource {
    pub fn new(seed: i64) -> Self {
        let noise = |factor: i64, octaves| OctaveSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(factor)), octaves);
        Self { temperature: noise(9871, 4), humidity: noise(39811, 4), detail: noise(543321, 2) }
    }

    fn sample(noise: &OctaveSimplexNoise, x: i32, z: i32, w: i32, d: i32, scale: f64, lacunarity: f64) -> Vec<f64> {
        let mut out = vec![0.0; (w * d) as usize];
        noise.fill_2d(&mut out, x as f64, z as f64, w, d, scale, scale, lacunarity);
        out
    }

    /// Small-scale variation shared by temperature and humidity.
    fn variation(&self, x: i32, z: i32, w: i32, d: i32) -> Vec<f64> {
        let mut v = Self::sample(&self.detail, x, z, w, d, 0.25, 0.5882352941176471);
        v.iter_mut().for_each(|v| *v = *v * 1.1 + 0.5);
        v
    }

    fn finish_temps(raw: &mut [f64], variation: &[f64]) {
        for (t, v) in raw.iter_mut().zip(variation) {
            let base = (*t * 0.15 + 0.7) * (1.0 - 0.01) + v * 0.01;
            *t = (1.0 - (1.0 - base) * (1.0 - base)).clamp(0.0, 1.0);
        }
    }

    pub fn get_temperatures(&self, x: i32, z: i32, w: i32, d: i32) -> Vec<f64> {
        let mut t = Self::sample(&self.temperature, x, z, w, d, 0.02500000037252903, 0.25);
        Self::finish_temps(&mut t, &self.variation(x, z, w, d));
        t
    }

    // SWARM-STUB: added by the client integrator for the renderer.
    /// The plain temperature noise of one column, which the sky colour comes from.
    pub fn sky_noise(&self, x: i32, z: i32) -> f64 { Self::sample(&self.temperature, x, z, 1, 1, 0.02500000037252903, 0.5)[0] }

    pub fn climate(&self, x: i32, z: i32, w: i32, d: i32) -> Climate {
        let variation = self.variation(x, z, w, d);
        let mut temps = Self::sample(&self.temperature, x, z, w, d, 0.02500000037252903, 0.25);
        let mut hums = Self::sample(&self.humidity, x, z, w, d, 0.05000000074505806, 0.3333333333333333);
        Self::finish_temps(&mut temps, &variation);
        for (h, v) in hums.iter_mut().zip(&variation) {
            *h = ((*h * 0.15 + 0.5) * (1.0 - 0.002) + v * 0.002).clamp(0.0, 1.0);
        }
        let biomes = temps.iter().zip(&hums).map(|(&t, &h)| biome_from_climate_64(t, h)).collect();
        Climate { temps, hums, biomes }
    }

    pub fn biome_at(&self, x: i32, z: i32) -> BetaBiome {
        self.climate(x, z, 1, 1).biomes[0]
    }
}

/// Terrain noise and the stages that build an unpopulated chunk.
/// Block arrays are indexed `x << 11 | z << 7 | y`.
#[derive(Debug, Clone)]
pub struct OverworldGenerator {
    pub seed: i64,
    pub biomes: BiomeSource,
    low: OctaveNoise,
    high: OctaveNoise,
    selector: OctaveNoise,
    beach: OctaveNoise,
    soil_depth: OctaveNoise,
    scale: OctaveNoise,
    depth: OctaveNoise,
    trees: OctaveNoise,
    caves: MapGenCaves,
}

/// Density grid: one sample per 4 blocks sideways and per 8 blocks up.
const GRID_XZ: usize = 5;
const GRID_Y: usize = 17;

impl OverworldGenerator {
    pub fn new(seed: i64) -> Self {
        let mut r = JavaRandom::new(seed);
        let mut noise = |octaves| OctaveNoise::new(&mut r, octaves);
        // Field order is the seeding order. Do not reorder.
        Self {
            seed,
            low: noise(16),
            high: noise(16),
            selector: noise(8),
            beach: noise(4),
            soil_depth: noise(4),
            scale: noise(10),
            depth: noise(16),
            trees: noise(8),
            biomes: BiomeSource::new(seed),
            caves: MapGenCaves::new(),
        }
    }

    /// Tree density around chunk (cx, cz).
    pub fn tree_noise(&self, cx: i32, cz: i32) -> f64 {
        self.trees.noise2((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5)
    }

    /// Complete unpopulated chunk.
    pub fn generate_chunk(&self, cx: i32, cz: i32) -> Vec<u8> {
        let climate = self.biomes.climate(cx * 16, cz * 16, 16, 16);
        let mut blocks = self.generate_shape(cx, cz, &climate);
        self.generate_surface(cx, cz, &mut blocks, &climate);
        self.carve_caves(cx, cz, &mut blocks);
        blocks
    }

    pub fn carve_caves(&self, cx: i32, cz: i32, blocks: &mut [u8]) {
        self.caves.generate(self.seed, cx, cz, blocks);
    }

    /// Density samples for a chunk, ordered x, z, y. Positive means solid.
    pub fn generate_density(&self, cx: i32, cz: i32, climate: &Climate) -> Vec<f64> {
        const COORD_SCALE: f64 = 684.412;
        let (n, h) = (GRID_XZ as i32, GRID_Y as i32);
        let (gx, gz) = (cx * 4, cz * 4);
        let mut scale = [0.0; GRID_XZ * GRID_XZ];
        let mut depth = [0.0; GRID_XZ * GRID_XZ];
        self.scale.fill_2d(&mut scale, gx, gz, n, n, 1.121, 1.121, 0.5);
        self.depth.fill_2d(&mut depth, gx, gz, n, n, 200.0, 200.0, 0.5);
        let volume = |noise: &OctaveNoise, sx: f64, sy: f64| {
            let mut out = vec![0.0; GRID_XZ * GRID_XZ * GRID_Y];
            noise.fill_3d(&mut out, gx as f64, 0.0, gz as f64, n, h, n, sx, sy, sx);
            out
        };
        let selector = volume(&self.selector, COORD_SCALE / 80.0, COORD_SCALE / 160.0);
        let low = volume(&self.low, COORD_SCALE, COORD_SCALE);
        let high = volume(&self.high, COORD_SCALE, COORD_SCALE);

        let mut out = Vec::with_capacity(low.len());
        for ix in 0..GRID_XZ {
            for iz in 0..GRID_XZ {
                let column = ix * GRID_XZ + iz;
                // Climate is sampled every 3 blocks here, although the grid step is 4.
                let climate_at = (ix * 3 + 1) * 16 + iz * 3 + 1;
                let dryness = 1.0 - climate.hums[climate_at] * climate.temps[climate_at];
                let dryness2 = dryness * dryness;
                let wetness = 1.0 - dryness2 * dryness2;

                let mut stretch = ((scale[column] + 256.0) / 512.0 * wetness).min(1.0);
                let mut base = depth[column] / 8000.0;
                if base < 0.0 {
                    base = -base * 0.3;
                }
                base = base * 3.0 - 2.0;
                if base < 0.0 {
                    base = (base / 2.0).max(-1.0) / 1.4 / 2.0;
                    stretch = 0.0;
                } else {
                    base = base.min(1.0) / 8.0;
                }
                let stretch = stretch.max(0.0) + 0.5;
                let base = base * GRID_Y as f64 / 16.0;
                let middle = GRID_Y as f64 / 2.0 + base * 4.0;

                for iy in 0..GRID_Y {
                    let i = column * GRID_Y + iy;
                    let mut falloff = (iy as f64 - middle) * 12.0 / stretch;
                    if falloff < 0.0 {
                        falloff *= 4.0;
                    }
                    let a = low[i] / 512.0;
                    let b = high[i] / 512.0;
                    let t = (selector[i] / 10.0 + 1.0) / 2.0;
                    let mut d = if t < 0.0 {
                        a
                    } else if t > 1.0 {
                        b
                    } else {
                        a + (b - a) * t
                    };
                    d -= falloff;
                    if iy > GRID_Y - 4 {
                        let fade = ((iy - (GRID_Y - 4)) as f32 / 3.0) as f64;
                        d = d * (1.0 - fade) + -10.0 * fade;
                    }
                    out.push(d);
                }
            }
        }
        out
    }

    /// Stone, sea water and sea ice.
    pub fn generate_shape(&self, cx: i32, cz: i32, climate: &Climate) -> Vec<u8> {
        let density = self.generate_density(cx, cz, climate);
        let at = |x: usize, z: usize, y: usize| density[(x * GRID_XZ + z) * GRID_Y + y];
        let mut blocks = vec![0u8; CHUNK_BLOCKS];
        for gx in 0..4 {
            for gz in 0..4 {
                for gy in 0..16 {
                    let corner = |dx, dz| {
                        let low = at(gx + dx, gz + dz, gy);
                        (low, (at(gx + dx, gz + dz, gy + 1) - low) * 0.125)
                    };
                    // Beta interpolates by repeated addition, so rounding depends on this order.
                    let (mut d00, s00) = corner(0, 0);
                    let (mut d01, s01) = corner(0, 1);
                    let (mut d10, s10) = corner(1, 0);
                    let (mut d11, s11) = corner(1, 1);
                    for sy in 0..8 {
                        let y = gy * 8 + sy;
                        let (mut near, near_step) = (d00, (d10 - d00) * 0.25);
                        let (mut far, far_step) = (d01, (d11 - d01) * 0.25);
                        for sx in 0..4 {
                            let x = gx * 4 + sx;
                            let mut d = near;
                            let step = (far - near) * 0.25;
                            for sz in 0..4 {
                                let z = gz * 4 + sz;
                                blocks[x << 11 | z << 7 | y] = if d > 0.0 {
                                    STONE
                                } else if y as i32 >= SEA_LEVEL {
                                    0
                                } else if y as i32 == SEA_LEVEL - 1 && climate.temps[x * 16 + z] < 0.5 {
                                    ICE
                                } else {
                                    WATER
                                };
                                d += step;
                            }
                            near += near_step;
                            far += far_step;
                        }
                        d00 += s00;
                        d01 += s01;
                        d10 += s10;
                        d11 += s11;
                    }
                }
            }
        }
        blocks
    }

    /// Bedrock, soil, beaches and sandstone.
    pub fn generate_surface(&self, cx: i32, cz: i32, blocks: &mut [u8], climate: &Climate) {
        const S: f64 = 0.03125;
        let mut rand = JavaRandom::new((cx as i64).wrapping_mul(341873128712).wrapping_add((cz as i64).wrapping_mul(132897987541)));
        let (wx, wz) = ((cx * 16) as f64, (cz * 16) as f64);
        let (mut sand, mut gravel, mut depth) = ([0.0; 256], [0.0; 256], [0.0; 256]);
        // Sand and depth pass z in the noise's y slot. Gravel uses the flat variant.
        self.beach.fill_3d(&mut sand, wx, wz, 0.0, 16, 16, 1, S, S, 1.0);
        self.beach.fill_3d(&mut gravel, wx, 109.0134, wz, 16, 1, 16, S, 1.0, S);
        self.soil_depth.fill_3d(&mut depth, wx, wz, 0.0, 16, 16, 1, S * 2.0, S * 2.0, S * 2.0);

        for z in 0..16usize {
            for x in 0..16usize {
                let column = x * 16 + z;
                let sandy = sand[column] + rand.next_f64() * 0.2 > 0.0;
                let gravelly = gravel[column] + rand.next_f64() * 0.2 > 3.0;
                let soil = (depth[column] / 3.0 + 3.0 + rand.next_f64() * 0.25) as i32;
                let (biome_top, biome_filler) = climate.biomes[column].top_filler();
                let (mut top, mut filler) = (biome_top, biome_filler);
                // -1 above ground, then the soil blocks still to place.
                let mut left = -1;
                for y in (0..128i32).rev() {
                    let block = &mut blocks[column << 7 | y as usize];
                    if y <= rand.next_i32_bound(5) {
                        *block = BEDROCK;
                        continue;
                    }
                    if *block == 0 {
                        left = -1;
                    } else if *block != STONE {
                        continue;
                    } else if left == -1 {
                        if soil <= 0 {
                            top = 0;
                            filler = STONE;
                        } else if (SEA_LEVEL - 4..=SEA_LEVEL + 1).contains(&y) {
                            (top, filler) = (biome_top, biome_filler);
                            if gravelly {
                                (top, filler) = (0, GRAVEL);
                            }
                            if sandy {
                                (top, filler) = (SAND, SAND);
                            }
                        }
                        if y < SEA_LEVEL && top == 0 {
                            top = WATER;
                        }
                        left = soil;
                        *block = if y >= SEA_LEVEL - 1 { top } else { filler };
                    } else if left > 0 {
                        left -= 1;
                        *block = filler;
                        if left == 0 && filler == SAND {
                            left = rand.next_i32_bound(4);
                            filler = SANDSTONE;
                        }
                    }
                }
            }
        }
    }
}
