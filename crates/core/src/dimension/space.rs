//! What Nether generation, portals and the teleporter need from a world. [`World`] answers with all its block
//! rules on, so that springs flow, gravel drops, plants check their ground and containers spill as in play.

use crate::block;
use crate::java_random::JavaRandom;
use crate::world::World;

/// World edits used by populate and the teleporter.
pub trait EditSpace {
    fn id(&self, x: i32, y: i32, z: i32) -> u8;
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool;
    /// Would a plant with this ID stay here?
    fn can_stay(&self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// Sets a block with metadata 0 and tells its neighbours. False when the id was already there.
    fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// Same without telling the neighbours.
    fn set_quiet(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool;
    /// While muted, no neighbour hears about any edit.
    fn mute(&mut self, on: bool);
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8);
    /// Runs a liquid block's tick now, and every tick it asks for as well.
    fn flow_now(&mut self, x: i32, y: i32, z: i32, id: u8, rand: &mut JavaRandom);
}

impl EditSpace for World {
    fn id(&self, x: i32, y: i32, z: i32) -> u8 { self.block_id(x, y, z) }
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool { self.counts_as_loaded(cx, cz) }
    fn can_stay(&self, x: i32, y: i32, z: i32, id: u8) -> bool { block::can_stay(self, x, y, z, id) }
    fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool { self.set_block_id_notify(x, y, z, id) }
    fn set_quiet(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool { self.set_block_id(x, y, z, id) }
    fn mute(&mut self, on: bool) { self.editing_blocks = on; }
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8) { World::notify_neighbors(self, x, y, z, id); }

    /// Beta hands the generator's random to this first tick, but only thinning lava would draw from it and a
    /// spring starts as a source. Everything the tick sets off draws from the world.
    fn flow_now(&mut self, x: i32, y: i32, z: i32, id: u8, _: &mut JavaRandom) {
        self.immediate_ticks = true;
        block::update_tick(self, x, y, z, id);
        self.immediate_ticks = false;
    }
}
