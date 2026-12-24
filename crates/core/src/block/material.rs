//! Block materials and the few rules that depend on the material alone.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    Air, Grass, Ground, Wood, Stone, Metal, Water, Lava, Leaves, Plant, Sponge, Cloth, Fire, Sand,
    Circuit, Glass, Tnt, Coral, Ice, Snow, SnowBlock, Cactus, Clay, Pumpkin, Portal, Cake, Web, Piston,
}

/// What a piston does to a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Push { Moves = 0, Breaks = 1, Blocks = 2 }

use Material as M;

impl Material {
    pub const fn is_liquid(self) -> bool { matches!(self, M::Water | M::Lava) }
    /// Holds up signs, stops cactus, turns farmland back to dirt.
    pub const fn is_solid(self) -> bool {
        !matches!(self, M::Air | M::Water | M::Lava | M::Plant | M::Fire | M::Circuit | M::Snow | M::Portal)
    }
    /// Entities cannot walk through it. Same set as [`is_solid`](Self::is_solid) in Beta.
    pub const fn blocks_movement(self) -> bool { self.is_solid() }
    /// Grass survives and light passes under blocks for which this is false.
    pub const fn covers(self) -> bool { self.is_solid() || self.is_liquid() }
    pub const fn burns(self) -> bool { matches!(self, M::Wood | M::Leaves | M::Cloth | M::Tnt) }
    /// Placing another block here overwrites it.
    pub const fn is_replaceable(self) -> bool { matches!(self, M::Air | M::Water | M::Lava | M::Fire | M::Snow) }
    /// Full cubes of this material conduct power and hold attachments.
    pub const fn is_opaque(self) -> bool {
        self.blocks_movement() && !matches!(self, M::Leaves | M::Glass | M::Tnt | M::Ice | M::Cactus)
    }
    /// Drops something without the right tool.
    pub const fn harvested_by_hand(self) -> bool {
        !matches!(self, M::Stone | M::Metal | M::Snow | M::SnowBlock | M::Web)
    }
    pub const fn push(self) -> Push {
        match self {
            M::Water | M::Lava | M::Leaves | M::Plant | M::Fire | M::Circuit | M::Coral | M::Snow | M::Cactus
            | M::Pumpkin | M::Cake | M::Web => Push::Breaks,
            M::Portal | M::Piston => Push::Blocks,
            _ => Push::Moves,
        }
    }
}
