//! Beta 1.7.3 overworld population: lakes, dungeons, ores, trees, plants, springs, snow.
//!
//! Population of chunk (cx, cz) writes into the 2x2 chunk square that starts there, mostly offset
//! by 8 blocks. Run it once per chunk, when (cx, cz), (cx+1, cz), (cx, cz+1) and (cx+1, cz+1) are
//! all loaded. See [`crate::world::World::load_chunk`] for the exact order Beta uses.

use crate::big_tree;
use crate::java_random::JavaRandom;
use crate::math_helper::{cos, sin};
use crate::worldgen::{BetaBiome, OverworldGenerator};

const STONE: u8 = 1;
const GRASS: u8 = 2;
const DIRT: u8 = 3;
const COBBLESTONE: u8 = 4;
const SAPLING: u8 = 6;
const WATER_FLOWING: u8 = 8;
const WATER: u8 = 9;
const LAVA_FLOWING: u8 = 10;
const LAVA: u8 = 11;
const SAND: u8 = 12;
const LOG: u8 = 17;
const LEAVES: u8 = 18;
const TALL_GRASS: u8 = 31;
const DEAD_BUSH: u8 = 32;
const DANDELION: u8 = 37;
const ROSE: u8 = 38;
const BROWN_MUSHROOM: u8 = 39;
const RED_MUSHROOM: u8 = 40;
const MOSSY_COBBLESTONE: u8 = 48;
const SPAWNER: u8 = 52;
const CHEST: u8 = 54;
const FARMLAND: u8 = 60;
const SNOW_LAYER: u8 = 78;
const ICE: u8 = 79;
const CACTUS: u8 = 81;
const CLAY: u8 = 82;
const REEDS: u8 = 83;
const PUMPKIN: u8 = 86;

const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// Block facts that generation depends on, for every Beta block ID.
pub mod props {
    /// Material is solid. For every Beta material this equals "blocks movement".
    pub fn is_solid(id: u8) -> bool {
        id <= 96 && !matches!(id, 0 | 6 | 8..=11 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
    }

    pub fn is_liquid(id: u8) -> bool {
        matches!(id, 8..=11)
    }

    pub fn is_water(id: u8) -> bool {
        matches!(id, 8 | 9)
    }

    pub fn is_lava(id: u8) -> bool {
        matches!(id, 10 | 11)
    }

    /// Full opaque cube, as recorded when the game starts. Leaves count, whatever the graphics setting.
    pub fn is_opaque_cube(id: u8) -> bool {
        matches!(id, 1..=5 | 7 | 12..=19 | 21..=25 | 35 | 41 | 42 | 45..=49 | 54 | 56..=58 | 61 | 62 | 73 | 74 | 80 | 82 | 84 | 86..=89 | 91 | 95)
    }
}

/// What population needs from a world. Coordinates outside y 0..128 read as air.
pub trait GenWorld {
    // Reading a block or its light may first make the chunk it is in, hence `&mut`.
    fn block_id(&mut self, x: i32, y: i32, z: i32) -> u8;
    fn block_meta(&mut self, x: i32, y: i32, z: i32) -> u8;
    /// Sets a block without neighbour updates. Added/removed hooks and light updates still run.
    fn set_block_raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool;
    /// Same, then notifies the six neighbours.
    fn set_block_notify(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool;
    fn sky_light(&self, x: i32, y: i32, z: i32) -> u8;
    /// Highest of sky and block light, without the time-of-day reduction. Clamps y to 0..=127.
    fn full_light(&mut self, x: i32, y: i32, z: i32) -> u8;
    fn can_see_sky(&mut self, x: i32, y: i32, z: i32) -> bool;
    /// Light height map: lowest y with nothing light-blocking at or above it.
    fn height(&self, x: i32, z: i32) -> i32;
    /// True while population runs. Sand and gravel then fall at once instead of becoming entities.
    fn set_instant_fall(&mut self, on: bool);
    /// Runs block `id`'s tick at a position while every tick it schedules runs at once, so a
    /// spring flows out completely. `rand` serves the first tick only; nested ticks use the world's.
    fn tick_immediately(&mut self, id: u8, x: i32, y: i32, z: i32, rand: &mut JavaRandom);
    #[allow(clippy::too_many_arguments)]
    fn set_chest_slot(&mut self, x: i32, y: i32, z: i32, slot: i32, item: i16, count: i8, damage: i16);
    fn set_spawner_mob(&mut self, x: i32, y: i32, z: i32, mob: &'static str);
    /// The random numbers of the world itself.
    fn world_rand(&mut self) -> &mut JavaRandom;

    fn is_air(&mut self, x: i32, y: i32, z: i32) -> bool {
        self.block_id(x, y, z) == 0
    }

    /// Raw set by ID only: a block that already has this ID keeps its metadata.
    fn place(&mut self, x: i32, y: i32, z: i32, id: u8) {
        if self.block_id(x, y, z) != id {
            self.set_block_raw(x, y, z, id, 0);
        }
    }

    /// [`GenWorld::place`] with neighbour updates.
    fn place_notify(&mut self, x: i32, y: i32, z: i32, id: u8) {
        if self.block_id(x, y, z) != id {
            self.set_block_notify(x, y, z, id, 0);
        }
    }

    /// First y above the highest solid or liquid block, or -1 for an empty column.
    fn surface_height(&mut self, x: i32, z: i32) -> i32 {
        let found = (1..128).rev().find(|&y| {
            let id = self.block_id(x, y, z);
            props::is_solid(id) || props::is_liquid(id)
        });
        found.map_or(-1, |y| y + 1)
    }
}

/// Whether a plant, cactus or reed may stay at a position. Other blocks always may.
pub fn plant_can_stay<W: GenWorld + ?Sized>(w: &mut W, id: u8, x: i32, y: i32, z: i32) -> bool {
    let below = w.block_id(x, y - 1, z);
    let mut lit = || w.full_light(x, y, z) >= 8 || w.can_see_sky(x, y, z);
    match id {
        SAPLING | TALL_GRASS | DANDELION | ROSE => matches!(below, GRASS | DIRT | FARMLAND) && lit(),
        DEAD_BUSH => below == SAND && lit(),
        BROWN_MUSHROOM | RED_MUSHROOM => (0..128).contains(&y) && w.full_light(x, y, z) < 13 && props::is_opaque_cube(below),
        CACTUS => matches!(below, CACTUS | SAND) && !SIDES.iter().any(|&(dx, dz)| props::is_solid(w.block_id(x + dx, y, z + dz))),
        REEDS => below == REEDS || matches!(below, GRASS | DIRT) && water_beside(w, x, y - 1, z),
        _ => true,
    }
}

fn water_beside<W: GenWorld + ?Sized>(w: &mut W, x: i32, y: i32, z: i32) -> bool {
    SIDES.iter().any(|&(dx, dz)| props::is_water(w.block_id(x + dx, y, z + dz)))
}

/// Block origin of the chunk being populated.
struct Spot {
    x: i32,
    z: i32,
}

impl Spot {
    /// Position in the 16x16 area centred on the corner shared by the four chunks.
    fn centred(&self, r: &mut JavaRandom, y: impl FnOnce(&mut JavaRandom) -> i32) -> (i32, i32, i32) {
        let (x, y, z) = self.vein(r, y);
        (x + 8, y, z + 8)
    }

    /// Position inside the chunk. Veins add their own offset of 8.
    fn vein(&self, r: &mut JavaRandom, y: impl FnOnce(&mut JavaRandom) -> i32) -> (i32, i32, i32) {
        let x = self.x + r.next_i32_bound(16);
        let y = y(r);
        (x, y, self.z + r.next_i32_bound(16))
    }
}

fn any_height(r: &mut JavaRandom) -> i32 {
    r.next_i32_bound(128)
}

/// Random height that favours low values.
fn low_height(r: &mut JavaRandom) -> i32 {
    let top = r.next_i32_bound(120) + 8;
    r.next_i32_bound(top)
}

/// Block, vein size, veins per chunk, height limit. Lapis follows separately.
const VEINS: [(u8, i32, i32, i32); 7] =
    [(3, 32, 20, 128), (13, 32, 10, 128), (16, 16, 20, 128), (15, 8, 20, 64), (14, 8, 2, 32), (73, 7, 8, 16), (56, 7, 1, 16)];
const LAPIS_ORE: u8 = 21;

/// What a dimension's generator supplies for populating one chunk.
pub struct Site {
    pub seed: i64,
    pub cx: i32,
    pub cz: i32,
    /// Biome at block (cx * 16 + 16, cz * 16 + 16).
    pub biome: BetaBiome,
    pub tree_noise: f64,
    /// 16x16 temperatures from block (cx * 16 + 8, cz * 16 + 8), index `x * 16 + z`.
    pub snow_temps: Vec<f64>,
}

/// Populates overworld chunk (cx, cz).
pub fn populate<W: GenWorld + ?Sized>(gen: &OverworldGenerator, w: &mut W, cx: i32, cz: i32) {
    let site = Site {
        seed: gen.seed,
        cx,
        cz,
        biome: gen.biomes.biome_at(cx * 16 + 16, cz * 16 + 16),
        tree_noise: gen.tree_noise(cx, cz),
        snow_temps: gen.biomes.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16),
    };
    populate_site(w, &site);
}

/// Runs all features for one chunk. The order of every random draw matches Beta.
/// The Sky dimension uses the same sequence, with [`BetaBiome::Sky`] and its own noise.
pub fn populate_site<W: GenWorld + ?Sized>(w: &mut W, site: &Site) {
    use BetaBiome::*;
    w.set_instant_fall(true);
    let &Site { seed, cx, cz, biome, tree_noise, .. } = site;
    let at = Spot { x: cx * 16, z: cz * 16 };
    let mut rand = JavaRandom::new(seed);
    let r = &mut rand;
    let xm = (r.next_long() / 2).wrapping_mul(2).wrapping_add(1);
    let zm = (r.next_long() / 2).wrapping_mul(2).wrapping_add(1);
    r.set_seed((cx as i64).wrapping_mul(xm).wrapping_add((cz as i64).wrapping_mul(zm)) ^ seed);

    if r.next_i32_bound(4) == 0 {
        let (x, y, z) = at.centred(r, any_height);
        lake(w, r, WATER, x, y, z);
    }
    if r.next_i32_bound(8) == 0 {
        let (x, y, z) = at.centred(r, low_height);
        if y < 64 || r.next_i32_bound(10) == 0 {
            lake(w, r, LAVA, x, y, z);
        }
    }
    for _ in 0..8 {
        let (x, y, z) = at.centred(r, any_height);
        dungeon(w, r, x, y, z);
    }

    for _ in 0..10 {
        let (x, y, z) = at.vein(r, any_height);
        clay(w, r, x, y, z);
    }
    for (id, size, count, max_y) in VEINS {
        for _ in 0..count {
            let (x, y, z) = at.vein(r, |r| r.next_i32_bound(max_y));
            vein(w, r, id, size, x, y, z);
        }
    }
    let (x, y, z) = at.vein(r, |r| r.next_i32_bound(16) + r.next_i32_bound(16));
    vein(w, r, LAPIS_ORE, 6, x, y, z);

    let density = ((tree_noise / 8.0 + r.next_f64() * 4.0 + 4.0) / 3.0) as i32;
    let extra = (r.next_i32_bound(10) == 0) as i32;
    let trees = extra
        + match biome {
            Forest | Rainforest | Taiga => density + 5,
            SeasonalForest => density + 2,
            Desert | Tundra | Plains => -20,
            _ => 0,
        };
    for _ in 0..trees {
        let x = at.x + r.next_i32_bound(16) + 8;
        let z = at.z + r.next_i32_bound(16) + 8;
        let kind = TreeKind::pick(biome, r);
        let y = w.height(x, z);
        kind.grow(w, &mut Dice::Land(r), x, y, z);
    }

    let dandelions = match biome {
        Forest | Taiga | Sky => 2,
        SeasonalForest => 4,
        Plains => 3,
        _ => 0,
    };
    for _ in 0..dandelions {
        let (x, y, z) = at.centred(r, any_height);
        flowers(w, r, DANDELION, x, y, z);
    }
    let grass = match biome {
        Forest | SeasonalForest => 2,
        Rainforest | Plains => 10,
        Taiga => 1,
        _ => 0,
    };
    for _ in 0..grass {
        let fern = biome == Rainforest && r.next_i32_bound(3) != 0;
        let (x, y, z) = at.centred(r, any_height);
        ground_cover(w, r, TALL_GRASS, 1 + fern as u8, 128, x, y, z);
    }
    let desert = biome == Desert;
    for _ in 0..if desert { 2 } else { 0 } {
        let (x, y, z) = at.centred(r, any_height);
        ground_cover(w, r, DEAD_BUSH, 0, 4, x, y, z);
    }
    for (id, chance) in [(ROSE, 2), (BROWN_MUSHROOM, 4), (RED_MUSHROOM, 8)] {
        if r.next_i32_bound(chance) == 0 {
            let (x, y, z) = at.centred(r, any_height);
            flowers(w, r, id, x, y, z);
        }
    }
    for _ in 0..10 {
        let (x, y, z) = at.centred(r, any_height);
        reeds(w, r, x, y, z);
    }
    if r.next_i32_bound(32) == 0 {
        let (x, y, z) = at.centred(r, any_height);
        pumpkins(w, r, x, y, z);
    }
    for _ in 0..if desert { 10 } else { 0 } {
        let (x, y, z) = at.centred(r, any_height);
        cacti(w, r, x, y, z);
    }

    for _ in 0..50 {
        let (x, y, z) = at.centred(r, low_height);
        spring(w, r, WATER_FLOWING, x, y, z);
    }
    for _ in 0..20 {
        let (x, y, z) = at.centred(r, |r| {
            let a = r.next_i32_bound(112) + 8;
            let b = r.next_i32_bound(a) + 8;
            r.next_i32_bound(b)
        });
        spring(w, r, LAVA_FLOWING, x, y, z);
    }

    snow(w, &site.snow_temps, at.x + 8, at.z + 8);
    w.set_instant_fall(false);
}

/// Snow layers on a 16x16 area. `temps` has index `x * 16 + z`.
pub fn snow<W: GenWorld + ?Sized>(w: &mut W, temps: &[f64], x0: i32, z0: i32) {
    for (i, &temp) in temps.iter().enumerate() {
        let (x, z) = (x0 + i as i32 / 16, z0 + i as i32 % 16);
        let y = w.surface_height(x, z);
        let cold = temp - (y - 64) as f64 / 64.0 * 0.3 < 0.5;
        if !cold || !(1..128).contains(&y) || !w.is_air(x, y, z) {
            continue;
        }
        let below = w.block_id(x, y - 1, z);
        if props::is_solid(below) && below != ICE {
            w.place_notify(x, y, z, SNOW_LAYER);
        }
    }
}

pub fn lake<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, liquid: u8, x: i32, mut y: i32, z: i32) -> bool {
    const SIZE: i32 = 16;
    const HEIGHT: i32 = 8;
    let (x, z) = (x - 8, z - 8);
    while y > 0 && w.is_air(x, y, z) {
        y -= 1;
    }
    y -= 4;

    let mut hole = [false; (SIZE * SIZE * HEIGHT) as usize];
    let index = |i: i32, j: i32, k: i32| ((i * SIZE + k) * HEIGHT + j) as usize;
    for _ in 0..r.next_i32_bound(4) + 4 {
        let sx = r.next_f64() * 6.0 + 3.0;
        let sy = r.next_f64() * 4.0 + 2.0;
        let sz = r.next_f64() * 6.0 + 3.0;
        let px = r.next_f64() * (16.0 - sx - 2.0) + 1.0 + sx / 2.0;
        let py = r.next_f64() * (8.0 - sy - 4.0) + 2.0 + sy / 2.0;
        let pz = r.next_f64() * (16.0 - sz - 2.0) + 1.0 + sz / 2.0;
        for i in 1..SIZE - 1 {
            for k in 1..SIZE - 1 {
                for j in 1..HEIGHT - 1 {
                    let dx = (i as f64 - px) / (sx / 2.0);
                    let dy = (j as f64 - py) / (sy / 2.0);
                    let dz = (k as f64 - pz) / (sz / 2.0);
                    if dx * dx + dy * dy + dz * dz < 1.0 {
                        hole[index(i, j, k)] = true;
                    }
                }
            }
        }
    }
    let shell = |i: i32, j: i32, k: i32| {
        !hole[index(i, j, k)]
            && (i < SIZE - 1 && hole[index(i + 1, j, k)]
                || i > 0 && hole[index(i - 1, j, k)]
                || k < SIZE - 1 && hole[index(i, j, k + 1)]
                || k > 0 && hole[index(i, j, k - 1)]
                || j < HEIGHT - 1 && hole[index(i, j + 1, k)]
                || j > 0 && hole[index(i, j - 1, k)])
    };
    let cells = || (0..SIZE).flat_map(|i| (0..SIZE).flat_map(move |k| (0..HEIGHT).map(move |j| (i, j, k))));

    for (i, j, k) in cells() {
        if shell(i, j, k) {
            let id = w.block_id(x + i, y + j, z + k);
            let leaks = if j >= 4 { props::is_liquid(id) } else { !props::is_solid(id) && id != liquid };
            if leaks {
                return false;
            }
        }
    }
    for (i, j, k) in cells() {
        if hole[index(i, j, k)] {
            w.place(x + i, y + j, z + k, if j >= 4 { 0 } else { liquid });
        }
    }
    for (i, j, k) in cells() {
        if j >= 4 && hole[index(i, j, k)] && w.block_id(x + i, y + j - 1, z + k) == DIRT && w.sky_light(x + i, y + j, z + k) > 0 {
            w.place(x + i, y + j - 1, z + k, GRASS);
        }
    }
    if props::is_lava(liquid) {
        for (i, j, k) in cells() {
            if shell(i, j, k) && (j < 4 || r.next_i32_bound(2) != 0) && props::is_solid(w.block_id(x + i, y + j, z + k)) {
                w.place(x + i, y + j, z + k, STONE);
            }
        }
    }
    true
}

pub fn dungeon<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    const HEIGHT: i32 = 3;
    let rx = r.next_i32_bound(2) + 2;
    let rz = r.next_i32_bound(2) + 2;
    let (x0, x1, z0, z1) = (x - rx - 1, x + rx + 1, z - rz - 1, z + rz + 1);

    let mut openings = 0;
    for bx in x0..=x1 {
        for by in y - 1..=y + HEIGHT + 1 {
            for bz in z0..=z1 {
                let floor_or_roof = by == y - 1 || by == y + HEIGHT + 1;
                if floor_or_roof && !props::is_solid(w.block_id(bx, by, bz)) {
                    return false;
                }
                let wall = bx == x0 || bx == x1 || bz == z0 || bz == z1;
                if wall && by == y && w.is_air(bx, by, bz) && w.is_air(bx, by + 1, bz) {
                    openings += 1;
                }
            }
        }
    }
    if !(1..=5).contains(&openings) {
        return false;
    }

    for bx in x0..=x1 {
        for by in (y - 1..=y + HEIGHT).rev() {
            for bz in z0..=z1 {
                let inside = bx != x0 && bx != x1 && bz != z0 && bz != z1 && by != y - 1;
                if inside || by >= 0 && !props::is_solid(w.block_id(bx, by - 1, bz)) {
                    w.place_notify(bx, by, bz, 0);
                } else if props::is_solid(w.block_id(bx, by, bz)) {
                    let mossy = by == y - 1 && r.next_i32_bound(4) != 0;
                    w.place_notify(bx, by, bz, if mossy { MOSSY_COBBLESTONE } else { COBBLESTONE });
                }
            }
        }
    }

    for _ in 0..2 {
        for _ in 0..3 {
            let cx = x + r.next_i32_bound(rx * 2 + 1) - rx;
            let cz = z + r.next_i32_bound(rz * 2 + 1) - rz;
            let walls = SIDES.iter().filter(|&&(dx, dz)| props::is_solid(w.block_id(cx + dx, y, cz + dz))).count();
            if !w.is_air(cx, y, cz) || walls != 1 {
                continue;
            }
            w.place_notify(cx, y, cz, CHEST);
            for _ in 0..8 {
                if let Some((item, count, damage)) = dungeon_loot(r) {
                    let slot = r.next_i32_bound(27);
                    w.set_chest_slot(cx, y, cz, slot, item, count as i8, damage);
                }
            }
            break;
        }
    }

    w.place_notify(x, y, z, SPAWNER);
    let mob = match r.next_i32_bound(4) {
        0 => "Skeleton",
        1 | 2 => "Zombie",
        _ => "Spider",
    };
    w.set_spawner_mob(x, y, z, mob);
    true
}

/// One loot roll: item ID, count, damage.
fn dungeon_loot(r: &mut JavaRandom) -> Option<(i16, i32, i16)> {
    let some = |r: &mut JavaRandom, id| Some((id, r.next_i32_bound(4) + 1, 0));
    match r.next_i32_bound(11) {
        0 => Some((329, 1, 0)),
        1 => some(r, 265),
        2 => Some((297, 1, 0)),
        3 => some(r, 296),
        4 => some(r, 289),
        5 => some(r, 287),
        6 => Some((325, 1, 0)),
        7 => (r.next_i32_bound(100) == 0).then_some((322, 1, 0)),
        8 if r.next_i32_bound(2) == 0 => some(r, 331),
        9 if r.next_i32_bound(10) == 0 => Some((2256 + r.next_i32_bound(2) as i16, 1, 0)),
        10 => Some((351, 1, 3)),
        _ => None,
    }
}

/// Visits the cells of a chain of ellipsoids along a slanted line.
fn for_vein_cells(r: &mut JavaRandom, size: i32, x: i32, y: i32, z: i32, mut visit: impl FnMut(i32, i32, i32)) {
    let angle = r.next_f32() * 3.1415927f32;
    // The horizontal end points use single precision, which rounds far from the origin.
    let (sx, sz) = (sin(angle) * size as f32 / 8.0, cos(angle) * size as f32 / 8.0);
    let (mx, mz) = ((x + 8) as f32, (z + 8) as f32);
    let (xa, xb) = ((mx + sx) as f64, (mx - sx) as f64);
    let (za, zb) = ((mz + sz) as f64, (mz - sz) as f64);
    let ya = (y + r.next_i32_bound(3) + 2) as f64;
    let yb = (y + r.next_i32_bound(3) + 2) as f64;
    let n = size as f64;
    for i in 0..=size {
        let px = xa + (xb - xa) * i as f64 / n;
        let py = ya + (yb - ya) * i as f64 / n;
        let pz = za + (zb - za) * i as f64 / n;
        let bulge = r.next_f64() * n / 16.0;
        let width = (sin(i as f32 * 3.1415927f32 / size as f32) + 1.0) as f64 * bulge + 1.0;
        let half = width / 2.0;
        let range = |c: f64| (c - half).floor() as i32..=(c + half).floor() as i32;
        for bx in range(px) {
            let dx = (bx as f64 + 0.5 - px) / half;
            for by in range(py) {
                let dy = (by as f64 + 0.5 - py) / half;
                for bz in range(pz) {
                    let dz = (bz as f64 + 0.5 - pz) / half;
                    if dx * dx + dy * dy + dz * dz < 1.0 {
                        visit(bx, by, bz);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn vein<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, id: u8, size: i32, x: i32, y: i32, z: i32) {
    for_vein_cells(r, size, x, y, z, |x, y, z| {
        if w.block_id(x, y, z) == STONE {
            w.place(x, y, z, id);
        }
    });
}

pub fn clay<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, x: i32, y: i32, z: i32) {
    if !props::is_water(w.block_id(x, y, z)) {
        return;
    }
    for_vein_cells(r, 32, x, y, z, |x, y, z| {
        if w.block_id(x, y, z) == SAND {
            w.place(x, y, z, CLAY);
        }
    });
}

/// Where a tree draws from. In a live world, setting a block can draw from the same numbers as the tree, so those
/// stay in the world and are drawn there one at a time.
pub enum Dice<'a> {
    /// The random numbers that make the land.
    Land(&'a mut JavaRandom),
    /// The random numbers of the world the tree grows in.
    World,
}

impl Dice<'_> {
    fn source<'b, W: GenWorld + ?Sized>(&'b mut self, w: &'b mut W) -> &'b mut JavaRandom {
        match self { Self::Land(r) => r, Self::World => w.world_rand() }
    }
    fn roll<W: GenWorld + ?Sized>(&mut self, w: &mut W, bound: i32) -> i32 { self.source(w).next_i32_bound(bound) }
    pub fn seed<W: GenWorld + ?Sized>(&mut self, w: &mut W) -> i64 { self.source(w).next_long() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKind {
    Oak,
    BigOak,
    Birch,
    Spruce,
    Pine,
}

impl TreeKind {
    /// Biome's tree choice, consuming the same random draws as Beta.
    pub fn pick(biome: BetaBiome, r: &mut JavaRandom) -> Self {
        let mut one_in = |n| r.next_i32_bound(n) == 0;
        match biome {
            BetaBiome::Forest if one_in(5) => Self::Birch,
            BetaBiome::Forest if one_in(3) => Self::BigOak,
            BetaBiome::Forest => Self::Oak,
            BetaBiome::Taiga if one_in(3) => Self::Pine,
            BetaBiome::Taiga => Self::Spruce,
            BetaBiome::Rainforest if one_in(3) => Self::BigOak,
            BetaBiome::Rainforest => Self::Oak,
            _ if one_in(10) => Self::BigOak,
            _ => Self::Oak,
        }
    }

    /// Tries to grow the tree with its lowest log at (x, y, z).
    pub fn grow<W: GenWorld + ?Sized>(self, w: &mut W, r: &mut Dice, x: i32, y: i32, z: i32) -> bool {
        match self {
            Self::Oak => broadleaf(w, r, 4, 0, x, y, z),
            Self::Birch => broadleaf(w, r, 5, 2, x, y, z),
            Self::BigOak => {
                let seed = r.seed(w);
                big_tree::generate(w, seed, x, y, z)
            }
            Self::Spruce => spruce(w, r, x, y, z),
            Self::Pine => pine(w, r, x, y, z),
        }
    }
}

/// Checks the space for a tree and turns the block below it into dirt.
/// `radius(dy)` is the clearance needed at height `dy` above the base.
fn prepare_tree<W: GenWorld + ?Sized>(w: &mut W, x: i32, y: i32, z: i32, height: i32, radius: impl Fn(i32) -> i32) -> bool {
    if y < 1 || y + height + 1 > 128 {
        return false;
    }
    for dy in 0..=height + 1 {
        let (by, rad) = (y + dy, radius(dy));
        for bx in x - rad..=x + rad {
            for bz in z - rad..=z + rad {
                if by >= 128 || !matches!(w.block_id(bx, by, bz), 0 | LEAVES) {
                    return false;
                }
            }
        }
    }
    if !matches!(w.block_id(x, y - 1, z), GRASS | DIRT) || y >= 128 - height - 1 {
        return false;
    }
    w.place(x, y - 1, z, DIRT);
    true
}

/// Square leaf layer. `corner` decides whether a corner cell gets a leaf.
fn leaf_layer<W: GenWorld + ?Sized>(w: &mut W, (x, y, z): (i32, i32, i32), radius: i32, meta: u8, mut corner: impl FnMut(&mut W) -> bool) {
    for bx in x - radius..=x + radius {
        for bz in z - radius..=z + radius {
            let is_corner = (bx - x).abs() == radius && (bz - z).abs() == radius;
            if is_corner && !corner(w) {
                continue;
            }
            if !props::is_opaque_cube(w.block_id(bx, y, bz)) {
                w.set_block_raw(bx, y, bz, LEAVES, meta);
            }
        }
    }
}

fn trunk<W: GenWorld + ?Sized>(w: &mut W, x: i32, y: i32, z: i32, height: i32, meta: u8) {
    for by in y..y + height {
        if matches!(w.block_id(x, by, z), 0 | LEAVES) {
            w.set_block_raw(x, by, z, LOG, meta);
        }
    }
}

/// Oak and birch: they differ only in height and wood type.
fn broadleaf<W: GenWorld + ?Sized>(w: &mut W, r: &mut Dice, min_height: i32, wood: u8, x: i32, y: i32, z: i32) -> bool {
    let height = r.roll(w, 3) + min_height;
    let clearance = |dy: i32| match dy {
        dy if dy >= height - 1 => 2,
        0 => 0,
        _ => 1,
    };
    if !prepare_tree(w, x, y, z, height, clearance) {
        return false;
    }
    for down in (0..=3).rev() {
        let radius = 1 + down / 2;
        leaf_layer(w, (x, y + height - down, z), radius, wood, |w| r.roll(w, 2) != 0 && down != 0);
    }
    trunk(w, x, y, z, height, wood);
    true
}

/// Tall conifer with leaves only near the top.
fn pine<W: GenWorld + ?Sized>(w: &mut W, r: &mut Dice, x: i32, y: i32, z: i32) -> bool {
    let height = r.roll(w, 5) + 7;
    let bare = height - r.roll(w, 2) - 3;
    let max_radius = 1 + r.roll(w, height - bare + 1);
    if !prepare_tree(w, x, y, z, height, |dy| if dy < bare { 0 } else { max_radius }) {
        return false;
    }
    let mut radius = 0;
    for dy in (bare..=height).rev() {
        leaf_layer(w, (x, y + dy, z), radius, 1, |_| radius <= 0);
        if radius >= 1 && dy == bare + 1 {
            radius -= 1;
        } else if radius < max_radius {
            radius += 1;
        }
    }
    trunk(w, x, y, z, height - 1, 1);
    true
}

/// Conifer with a sawtooth outline down to near the ground.
fn spruce<W: GenWorld + ?Sized>(w: &mut W, r: &mut Dice, x: i32, y: i32, z: i32) -> bool {
    let height = r.roll(w, 4) + 6;
    let bare = 1 + r.roll(w, 2);
    let max_radius = 2 + r.roll(w, 2);
    if !prepare_tree(w, x, y, z, height, |dy| if dy < bare { 0 } else { max_radius }) {
        return false;
    }
    let mut radius = r.roll(w, 2);
    let mut limit = 1;
    let mut restart = 0;
    for down in 0..=height - bare {
        leaf_layer(w, (x, y + height - down, z), radius, 1, |_| radius <= 0);
        if radius >= limit {
            radius = restart;
            restart = 1;
            limit = (limit + 1).min(max_radius);
        } else {
            radius += 1;
        }
    }
    let gap = r.roll(w, 3);
    trunk(w, x, y, z, height - gap, 1);
    true
}

/// Position up to 7 blocks away sideways and 3 blocks away vertically.
fn scatter(r: &mut JavaRandom, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    let mut off = |n| r.next_i32_bound(n) - r.next_i32_bound(n);
    let dx = off(8);
    let dy = off(4);
    (x + dx, y + dy, z + off(8))
}

/// Dandelions, roses and mushrooms.
pub fn flowers<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, id: u8, x: i32, y: i32, z: i32) {
    for _ in 0..64 {
        let (x, y, z) = scatter(r, x, y, z);
        if w.is_air(x, y, z) && plant_can_stay(w, id, x, y, z) {
            w.place(x, y, z, id);
        }
    }
}

/// Tall grass, ferns and dead bushes: drop to the ground first, then scatter.
#[allow(clippy::too_many_arguments)]
pub fn ground_cover<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, id: u8, meta: u8, tries: i32, x: i32, mut y: i32, z: i32) {
    while y > 0 && matches!(w.block_id(x, y, z), 0 | LEAVES) {
        y -= 1;
    }
    for _ in 0..tries {
        let (x, y, z) = scatter(r, x, y, z);
        if w.is_air(x, y, z) && plant_can_stay(w, id, x, y, z) {
            w.set_block_raw(x, y, z, id, meta);
        }
    }
}

pub fn reeds<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, x: i32, y: i32, z: i32) {
    for _ in 0..20 {
        let bx = x + r.next_i32_bound(4) - r.next_i32_bound(4);
        let bz = z + r.next_i32_bound(4) - r.next_i32_bound(4);
        if w.is_air(bx, y, bz) && water_beside(w, bx, y - 1, bz) {
            stack(w, r, REEDS, 2, bx, y, bz);
        }
    }
}

pub fn cacti<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, x: i32, y: i32, z: i32) {
    for _ in 0..10 {
        let (x, y, z) = scatter(r, x, y, z);
        if w.is_air(x, y, z) {
            stack(w, r, CACTUS, 1, x, y, z);
        }
    }
}

fn stack<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, id: u8, min: i32, x: i32, y: i32, z: i32) {
    let extra = r.next_i32_bound(3) + 1;
    let height = min + r.next_i32_bound(extra);
    for by in y..y + height {
        if plant_can_stay(w, id, x, by, z) {
            w.place(x, by, z, id);
        }
    }
}

pub fn pumpkins<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, x: i32, y: i32, z: i32) {
    for _ in 0..64 {
        let (x, y, z) = scatter(r, x, y, z);
        if w.is_air(x, y, z) && w.block_id(x, y - 1, z) == GRASS {
            w.set_block_raw(x, y, z, PUMPKIN, r.next_i32_bound(4) as u8);
        }
    }
}

/// Single liquid source in a stone wall with exactly one open side.
pub fn spring<W: GenWorld + ?Sized>(w: &mut W, r: &mut JavaRandom, liquid: u8, x: i32, y: i32, z: i32) {
    if w.block_id(x, y + 1, z) != STONE || w.block_id(x, y - 1, z) != STONE || !matches!(w.block_id(x, y, z), 0 | STONE) {
        return;
    }
    let mut count = |id: u8| SIDES.iter().filter(|&&(dx, dz)| w.block_id(x + dx, y, z + dz) == id).count();
    if count(STONE) == 3 && count(0) == 1 {
        w.place_notify(x, y, z, liquid);
        w.tick_immediately(liquid, x, y, z, r);
    }
}
