//! Fixed properties of every block ID. Values were read from the running game (tools/oracle BlocksOracle)
//! and are compared with it again by tools/test_blocks_parity.py.
use super::material::{Material, Push};
use Material as M;
use StepSound as S;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepSound { Stone, Wood, Gravel, Grass, Metal, Glass, Cloth, Sand }

impl StepSound {
    /// Sound of walking on and hitting the block.
    pub const fn step(self) -> &'static str {
        match self {
            S::Stone | S::Metal | S::Glass => "step.stone",
            S::Wood => "step.wood",
            S::Gravel => "step.gravel",
            S::Grass => "step.grass",
            S::Cloth => "step.cloth",
            S::Sand => "step.sand",
        }
    }
    /// Sound of breaking and placing the block.
    pub const fn place(self) -> &'static str {
        match self {
            S::Glass => "random.glass",
            S::Sand => "step.gravel",
            other => other.step(),
        }
    }
    pub const fn volume(self) -> f32 { 1.0 }
    pub const fn pitch(self) -> f32 { if matches!(self, S::Metal) { 1.5 } else { 1.0 } }
}

#[derive(Debug, Clone, Copy)]
pub struct BlockInfo {
    pub id: u8,
    /// Translation key without the "tile." prefix; empty for the two piston helper blocks.
    pub name: &'static str,
    pub material: Material,
    /// Mining hardness; negative means unbreakable.
    pub hardness: f32,
    /// Explosion resistance.
    pub resistance: f32,
    pub slipperiness: f32,
    /// How much light the block takes away, 0..=255.
    pub opacity: u8,
    /// Light the block gives off, 0..=15.
    pub light: u8,
    /// Hides what is behind it, for block placement rules. See also [`super::is_opaque_cube`].
    pub opaque: bool,
    /// Drawn as a plain cube (false for anything with its own shape).
    pub cube: bool,
    /// Beta render type: 0 cube, 1 cross, 2 torch, ... -1 not drawn by the block renderer.
    pub render_type: i8,
    /// Drawn in the second, blended pass.
    pub translucent: bool,
    pub sound: StepSound,
    pub ticks_randomly: bool,
    /// Delay in ticks the block uses when it schedules itself.
    pub tick_rate: u8,
    /// Metadata changes are sent as block changes.
    pub sends_changes: bool,
    pub has_tile_entity: bool,
    pub provides_power: bool,
    pub in_stats: bool,
    /// Chance to catch fire from a neighbouring flame, and chance to be burned away.
    pub catches_fire: u8,
    pub burns_away: u8,
    pub push: Push,
}

impl BlockInfo {
    /// Full cube of an opaque material: conducts power and holds torches.
    pub const fn solid_cube(&self) -> bool { self.cube && self.material.is_opaque() }

    const fn opacity(mut self, v: u8) -> Self { self.opacity = v; self }
    const fn light(mut self, v: u8) -> Self { self.light = v; self }
    const fn not_opaque(mut self) -> Self { self.opaque = false; self }
    const fn not_cube(mut self) -> Self { self.cube = false; self }
    const fn render(mut self, v: i8) -> Self { self.render_type = v; self }
    const fn sound(mut self, v: StepSound) -> Self { self.sound = v; self }
    const fn random_ticks(mut self) -> Self { self.ticks_randomly = true; self }
    const fn rate(mut self, v: u8) -> Self { self.tick_rate = v; self }
    const fn sends_changes(mut self) -> Self { self.sends_changes = true; self }
    const fn tile_entity(mut self) -> Self { self.has_tile_entity = true; self }
    const fn power(mut self) -> Self { self.provides_power = true; self }
    const fn no_stats(mut self) -> Self { self.in_stats = false; self }
    const fn translucent(mut self) -> Self { self.translucent = true; self }
    const fn slippery(mut self, v: f32) -> Self { self.slipperiness = v; self }
    const fn push(mut self, v: Push) -> Self { self.push = v; self }
    const fn burns(mut self, catches: u8, away: u8) -> Self { self.catches_fire = catches; self.burns_away = away; self }
}

const fn row(id: u8, name: &'static str, material: Material, hardness: f32, resistance: f32) -> BlockInfo {
    BlockInfo {
        id, name, material, hardness, resistance, slipperiness: 0.6, opacity: 255, light: 0, opaque: true,
        cube: true, render_type: 0, translucent: false, sound: S::Stone, ticks_randomly: false, tick_rate: 10,
        sends_changes: false, has_tile_entity: false, provides_power: false, in_stats: true,
        catches_fire: 0, burns_away: 0, push: material.push(),
    }
}

/// Number of block IDs that exist, counting air.
pub const BLOCK_COUNT: usize = 97;

static BLOCKS: [BlockInfo; BLOCK_COUNT] = [
    AIR,
    row(1, "stone", M::Stone, 1.5, 6.0),
    row(2, "grass", M::Grass, 0.6, 0.6).sound(S::Grass).random_ticks(),
    row(3, "dirt", M::Ground, 0.5, 0.5).sound(S::Gravel),
    row(4, "stonebrick", M::Stone, 2.0, 6.0),
    row(5, "wood", M::Wood, 2.0, 3.0).sound(S::Wood).sends_changes().burns(5, 20),
    row(6, "sapling", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks().sends_changes(),
    row(7, "bedrock", M::Stone, -1.0, 3600000.0).no_stats(),
    row(8, "water", M::Water, 100.0, 100.0).opacity(3).not_opaque().not_cube().render(4).random_ticks().rate(5).sends_changes().no_stats().translucent(),
    row(9, "water", M::Water, 100.0, 100.0).opacity(3).not_opaque().not_cube().render(4).rate(5).sends_changes().no_stats().translucent(),
    row(10, "lava", M::Lava, 0.0, 0.0).light(15).not_opaque().not_cube().render(4).random_ticks().rate(30).sends_changes().no_stats(),
    row(11, "lava", M::Lava, 100.0, 100.0).light(15).not_opaque().not_cube().render(4).random_ticks().rate(30).sends_changes().no_stats(),
    row(12, "sand", M::Sand, 0.5, 0.5).sound(S::Sand).rate(3),
    row(13, "gravel", M::Sand, 0.6, 0.6).sound(S::Gravel).rate(3),
    row(14, "oreGold", M::Stone, 3.0, 3.0),
    row(15, "oreIron", M::Stone, 3.0, 3.0),
    row(16, "oreCoal", M::Stone, 3.0, 3.0),
    row(17, "log", M::Wood, 2.0, 2.0).sound(S::Wood).sends_changes().burns(5, 5),
    row(18, "leaves", M::Leaves, 0.2, 0.2).opacity(1).sound(S::Grass).random_ticks().sends_changes().no_stats().burns(30, 60),
    row(19, "sponge", M::Sponge, 0.6, 0.6).sound(S::Grass),
    row(20, "glass", M::Glass, 0.3, 0.3).opacity(0).not_opaque().sound(S::Glass),
    row(21, "oreLapis", M::Stone, 3.0, 3.0),
    row(22, "blockLapis", M::Stone, 3.0, 3.0),
    row(23, "dispenser", M::Stone, 3.5, 3.5).rate(4).sends_changes().tile_entity(),
    row(24, "sandStone", M::Stone, 0.8, 0.8),
    row(25, "musicBlock", M::Wood, 0.8, 0.8).sends_changes().tile_entity(),
    row(26, "bed", M::Cloth, 0.2, 0.2).opacity(0).not_opaque().not_cube().render(14).sends_changes().no_stats().push(Push::Breaks),
    row(27, "goldenRail", M::Circuit, 0.7, 0.7).opacity(0).not_opaque().not_cube().render(9).sound(S::Metal).sends_changes().push(Push::Moves),
    row(28, "detectorRail", M::Circuit, 0.7, 0.7).opacity(0).not_opaque().not_cube().render(9).sound(S::Metal).random_ticks().rate(20).sends_changes().power().push(Push::Moves),
    row(29, "pistonStickyBase", M::Piston, 0.5, 0.5).opacity(0).not_opaque().not_cube().render(16).sends_changes(),
    row(30, "web", M::Web, 4.0, 4.0).opacity(1).not_opaque().not_cube().render(1),
    row(31, "tallgrass", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks().burns(60, 100),
    row(32, "deadbush", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks(),
    row(33, "pistonBase", M::Piston, 0.5, 0.5).opacity(0).not_opaque().not_cube().render(16).sends_changes(),
    row(34, "", M::Piston, 0.5, 0.5).opacity(0).not_opaque().not_cube().render(17).sends_changes(),
    row(35, "cloth", M::Cloth, 0.8, 0.8).sound(S::Cloth).sends_changes().burns(30, 60),
    row(36, "", M::Piston, -1.0, 0.0).opacity(0).not_opaque().not_cube().render(-1).tile_entity(),
    row(37, "flower", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks(),
    row(38, "rose", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks(),
    row(39, "mushroom", M::Plant, 0.0, 0.0).opacity(0).light(1).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks(),
    row(40, "mushroom", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks(),
    row(41, "blockGold", M::Metal, 3.0, 6.0).sound(S::Metal),
    row(42, "blockIron", M::Metal, 5.0, 6.0).sound(S::Metal),
    row(43, "stoneSlab", M::Stone, 2.0, 6.0).not_opaque(),
    row(44, "stoneSlab", M::Stone, 2.0, 6.0).not_opaque().not_cube(),
    row(45, "brick", M::Stone, 2.0, 6.0),
    row(46, "tnt", M::Tnt, 0.0, 0.0).sound(S::Grass).burns(15, 100),
    row(47, "bookshelf", M::Wood, 1.5, 1.5).sound(S::Wood).burns(30, 20),
    row(48, "stoneMoss", M::Stone, 2.0, 6.0),
    row(49, "obsidian", M::Stone, 10.0, 1200.0),
    row(50, "torch", M::Circuit, 0.0, 0.0).opacity(0).light(14).not_opaque().not_cube().render(2).sound(S::Wood).random_ticks().sends_changes(),
    row(51, "fire", M::Fire, 0.0, 0.0).opacity(0).light(15).not_opaque().not_cube().render(3).sound(S::Wood).random_ticks().rate(40).sends_changes().no_stats(),
    row(52, "mobSpawner", M::Stone, 5.0, 5.0).opacity(0).not_opaque().sound(S::Metal).tile_entity().no_stats(),
    row(53, "stairsWood", M::Wood, 2.0, 3.0).not_opaque().not_cube().render(10).sound(S::Wood).sends_changes().burns(5, 20),
    row(54, "chest", M::Wood, 2.5, 2.5).sound(S::Wood).sends_changes().tile_entity(),
    row(55, "redstoneDust", M::Circuit, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(5).sends_changes().power().no_stats(),
    row(56, "oreDiamond", M::Stone, 3.0, 3.0),
    row(57, "blockDiamond", M::Metal, 5.0, 6.0).sound(S::Metal),
    row(58, "workbench", M::Wood, 2.5, 2.5).sound(S::Wood),
    row(59, "crops", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(6).sound(S::Grass).random_ticks().sends_changes().no_stats(),
    row(60, "farmland", M::Ground, 0.6, 0.6).not_opaque().not_cube().sound(S::Gravel).random_ticks(),
    row(61, "furnace", M::Stone, 3.5, 3.5).sends_changes().tile_entity(),
    row(62, "furnace", M::Stone, 3.5, 3.5).light(13).sends_changes().tile_entity(),
    row(63, "sign", M::Wood, 1.0, 1.0).opacity(0).not_opaque().not_cube().render(-1).sound(S::Wood).sends_changes().tile_entity().no_stats(),
    row(64, "doorWood", M::Wood, 3.0, 3.0).opacity(0).not_opaque().not_cube().render(7).sound(S::Wood).sends_changes().no_stats().push(Push::Breaks),
    row(65, "ladder", M::Circuit, 0.4, 0.4).opacity(0).not_opaque().not_cube().render(8).sound(S::Wood).sends_changes(),
    row(66, "rail", M::Circuit, 0.7, 0.7).opacity(0).not_opaque().not_cube().render(9).sound(S::Metal).sends_changes().push(Push::Moves),
    row(67, "stairsStone", M::Stone, 2.0, 6.0).not_opaque().not_cube().render(10).sends_changes(),
    row(68, "sign", M::Wood, 1.0, 1.0).opacity(0).not_opaque().not_cube().render(-1).sound(S::Wood).sends_changes().tile_entity().no_stats(),
    row(69, "lever", M::Circuit, 0.5, 0.5).opacity(0).not_opaque().not_cube().render(12).sound(S::Wood).sends_changes().power(),
    row(70, "pressurePlate", M::Stone, 0.5, 0.5).opacity(0).not_opaque().not_cube().random_ticks().rate(20).sends_changes().power().push(Push::Breaks),
    row(71, "doorIron", M::Metal, 5.0, 5.0).opacity(0).not_opaque().not_cube().render(7).sound(S::Metal).sends_changes().no_stats().push(Push::Breaks),
    row(72, "pressurePlate", M::Wood, 0.5, 0.5).opacity(0).not_opaque().not_cube().sound(S::Wood).random_ticks().rate(20).sends_changes().power().push(Push::Breaks),
    row(73, "oreRedstone", M::Stone, 3.0, 3.0).rate(30).sends_changes(),
    row(74, "oreRedstone", M::Stone, 3.0, 3.0).light(9).random_ticks().rate(30).sends_changes(),
    row(75, "notGate", M::Circuit, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(2).sound(S::Wood).random_ticks().rate(2).sends_changes().power(),
    row(76, "notGate", M::Circuit, 0.0, 0.0).opacity(0).light(7).not_opaque().not_cube().render(2).sound(S::Wood).random_ticks().rate(2).sends_changes().power(),
    row(77, "button", M::Circuit, 0.5, 0.5).opacity(0).not_opaque().not_cube().random_ticks().rate(20).sends_changes().power(),
    row(78, "snow", M::Snow, 0.1, 0.1).opacity(0).not_opaque().not_cube().sound(S::Cloth).random_ticks(),
    row(79, "ice", M::Ice, 0.5, 0.5).opacity(3).not_opaque().sound(S::Glass).random_ticks().translucent().slippery(0.98),
    row(80, "snow", M::SnowBlock, 0.2, 0.2).sound(S::Cloth).random_ticks(),
    row(81, "cactus", M::Cactus, 0.4, 0.4).opacity(0).not_opaque().not_cube().render(13).sound(S::Cloth).random_ticks(),
    row(82, "clay", M::Clay, 0.6, 0.6).sound(S::Gravel),
    row(83, "reeds", M::Plant, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(1).sound(S::Grass).random_ticks().no_stats(),
    row(84, "jukebox", M::Wood, 2.0, 6.0).sends_changes().tile_entity(),
    row(85, "fence", M::Wood, 2.0, 3.0).opacity(0).not_opaque().not_cube().render(11).sound(S::Wood).sends_changes().burns(5, 20),
    row(86, "pumpkin", M::Pumpkin, 1.0, 1.0).sound(S::Wood).random_ticks().sends_changes(),
    row(87, "hellrock", M::Stone, 0.4, 0.4),
    row(88, "hellsand", M::Sand, 0.5, 0.5).sound(S::Sand),
    row(89, "lightgem", M::Stone, 0.3, 0.3).light(15).sound(S::Glass),
    row(90, "portal", M::Portal, -1.0, 0.0).opacity(0).light(11).not_opaque().not_cube().sound(S::Glass).translucent(),
    row(91, "litpumpkin", M::Pumpkin, 1.0, 1.0).light(15).sound(S::Wood).random_ticks().sends_changes(),
    row(92, "cake", M::Cake, 0.5, 0.5).opacity(0).not_opaque().not_cube().sound(S::Cloth).random_ticks().sends_changes().no_stats(),
    row(93, "diode", M::Circuit, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(15).sound(S::Wood).sends_changes().no_stats(),
    row(94, "diode", M::Circuit, 0.0, 0.0).opacity(0).light(9).not_opaque().not_cube().render(15).sound(S::Wood).sends_changes().no_stats(),
    row(95, "lockedchest", M::Wood, 0.0, 0.0).light(15).sound(S::Wood).random_ticks().sends_changes(),
    row(96, "trapdoor", M::Wood, 3.0, 3.0).opacity(0).not_opaque().not_cube().sound(S::Wood).sends_changes().no_stats(),
];

const AIR: BlockInfo = row(0, "air", M::Air, 0.0, 0.0).opacity(0).not_opaque().not_cube().render(-1).no_stats();

/// Properties of a block ID. IDs without a block read as air.
pub fn info(id: u8) -> &'static BlockInfo { BLOCKS.get(id as usize).unwrap_or(&BLOCKS[0]) }

/// All 97 rows, indexed by ID.
pub fn all() -> &'static [BlockInfo] { &BLOCKS }
