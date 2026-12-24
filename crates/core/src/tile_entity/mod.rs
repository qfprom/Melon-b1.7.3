// SWARM-STUB: owned by agent 9 (items). Minimal shape from SWARM_CONTRACT.md so the world compiles.
// On merge, take agent 9's version of this file.
use crate::world::World;

#[derive(Debug, Clone, PartialEq)]
pub enum TileEntity {
    Unknown(String),
    /// Note block: pitch 0..=24, and whether it had power at the last look.
    Note { note: i8, powered: bool },
}

impl TileEntity {
    /// One game tick. The world takes the tile entity out of its map while this runs.
    pub fn tick(&mut self, _world: &mut World, _x: i32, _y: i32, _z: i32) {}
}
