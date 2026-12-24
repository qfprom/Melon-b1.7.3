//! The world as storage for `dimension`'s edits: Nether populating, portals, the teleporter.

use super::World;
use crate::dimension::{BlockStorage, Reactor};
use crate::java_random::JavaRandom;

impl World {
    /// Edit through the block reactions that generation and portals depend on.
    pub fn reactor(&mut self) -> Reactor<'_, World> {
        let far = self.rules().lava_step() == 1;
        Reactor::new(self, far)
    }
}

impl BlockStorage for World {
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool { self.counts_as_loaded(cx, cz) }
    fn id(&self, x: i32, y: i32, z: i32) -> u8 { self.block_id(x, y, z) }
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 { self.block_meta(x, y, z) }

    /// The reactor runs the callbacks itself, so none are made here.
    fn store(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8, keeps_meta: bool) {
        let heights = !keeps_meta || self.has_sky();
        self.store_block(x, y, z, id, meta, false, false, heights);
        self.mark_block_changed(x, y, z);
    }

    fn store_meta(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        if self.set_meta_raw(x, y, z, meta) { self.mark_block_changed(x, y, z); }
    }

    fn light(&self, x: i32, y: i32, z: i32) -> u8 { self.stored_light(x, y, z) }
    fn rand(&mut self) -> &mut JavaRandom { &mut self.rand }
    fn schedule(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32) { self.schedule_tick(x, y, z, id, delay); }

    fn dropped(&mut self, x: i32, y: i32, z: i32, id: u8, offset: [f64; 3]) {
        crate::block::pop_off(self, [x as f64 + offset[0], y as f64 + offset[1], z as f64 + offset[2]], id);
    }

    fn fizzed(&mut self, x: i32, y: i32, z: i32, pitch: f32) {
        self.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "random.fizz", 0.5, pitch);
        self.smoke(x, y, z, Some(1.2));
    }
}
