use crate::java_random::JavaRandom;

/// Partial bytecode-mapped scaffold for ih (WorldGenBigTree / big oak tree).
/// NOT parity-faithful yet: only entry RNG/seed setup is mapped; shape/placement TODO.
pub struct BigTree {
    b_seed: i64,
    d_base: [i32; 3],
    e_height: i32,
    m_height_limit: i32,
}

impl BigTree {
    pub fn new() -> Self {
        Self { b_seed: 0, d_base: [0,0,0], e_height: 0, m_height_limit: 12 }
    }

    /// Maps ih.a(fd, java.util.Random, int, int, int) entry sequence.
    /// Returns false for now after consuming minimal RNG equivalent to entry setup.
    pub fn generate(&mut self, _world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let l = rand.next_long();
        self.b_seed = l;
        // ih sets Random.setSeed(l) on its own field b; we don't have separate RNG instance here.
        // TODO: use dedicated JavaRandom seeded with l for full parity.
        self.d_base = [x,y,z];
        if self.e_height == 0 {
            self.e_height = 5 + rand.next_i32_bound(self.m_height_limit);
        }
        // TODO: e(), a(), b(), c(), d()
        false
    }
}
