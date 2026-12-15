use crate::java_random::JavaRandom;
use crate::world::World;

/// Partial bytecode-mapped scaffold for ih (WorldGenBigTree / big oak tree).
/// NOT parity-faithful yet: entry + e()/a(int[],int[]) mapped; shape/placement TODO.
pub struct BigTree {
    _b_seed: i64,
    d_base: [i32; 3],
    e_height: i32,
    m_height_limit: i32,
    j_scale: f64,
    h_branch_density: f64,
    i_trunk_scale: f64,
    g_width_scale: f64,
    l_leaf_distance_limit: i32,
}

impl BigTree {
    pub fn new() -> Self {
        Self {
            _b_seed: 0,
            d_base: [0,0,0],
            e_height: 0,
            m_height_limit: 12,
            j_scale: 1.0,
            h_branch_density: 1.0,
            i_trunk_scale: 1.0,
            g_width_scale: 1.0,
            l_leaf_distance_limit: 4,
        }
    }

    /// Maps ih.a(fd, java.util.Random, int, int, int) entry sequence.
    pub fn generate(&mut self, world: &mut World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let l = rand.next_long();
        self._b_seed = l;
        // TODO parity: ih uses its own Random seeded with l for all subsequent randomness.
        // We currently consume only entry RNG from passed rand and skip internal-rand-driven shape.
        self.d_base = [x,y,z];
        if self.e_height == 0 {
            self.e_height = 5 + rand.next_i32_bound(self.m_height_limit);
        }
        if !self.check_valid(world) {
            return false;
        }
        // TODO: a(), b(), c(), d() placement
        false
    }

    /// ih.e() - validity/height check.
    fn check_valid(&mut self, world: &World) -> bool {
        let a0 = self.d_base;
        let mut a1 = self.d_base;
        a1[1] = self.d_base[1] + self.e_height - 1;
        let below = world.get_block(self.d_base[0], self.d_base[1] - 1, self.d_base[2]).unwrap_or(0);
        if below != 2 && below != 3 { // grass/dirt
            return false;
        }
        let i4 = self.check_line(world, a0, a1);
        if i4 == -1 { return true; }
        if i4 < 6 { return false; }
        self.e_height = i4;
        true
    }

    /// ih.a(int[],int[]) - scans line for obstructing blocks; returns reachable height or -1.
    fn check_line(&self, world: &World, from: [i32;3], to: [i32;3]) -> i32 {
        let mut diff = [0i32;3];
        let mut n = 0i32;
        let mut max_axis = 0i32;
        while n < 3 {
            diff[n as usize] = to[n as usize] - from[n as usize];
            if diff[n as usize].abs() > diff[max_axis as usize].abs() { max_axis = n; }
            n += 1;
        }
        if diff[max_axis as usize] == 0 { return -1; }
        let other_a = A[max_axis as usize] as i32;
        let other_b = A[(max_axis + 3) as usize] as i32;
        let step: i32 = if diff[max_axis as usize] > 0 { 1 } else { -1 };
        let d0 = (diff[other_a as usize] as f64) / (diff[max_axis as usize] as f64);
        let d1 = (diff[other_b as usize] as f64) / (diff[max_axis as usize] as f64);
        let mut p = [0i32;3];
        let mut i = 0i32;
        let end = diff[max_axis as usize] + step;
        while i != end {
            p[max_axis as usize] = from[max_axis as usize] + i;
            p[other_a as usize] = (from[other_a as usize] as f64 + (i as f64) * d0) as i32;
            p[other_b as usize] = (from[other_b as usize] as f64 + (i as f64) * d1) as i32;
            let id = world.get_block(p[0],p[1],p[2]).unwrap_or(0);
            // ih treats 0 (air) and 18 (leaves) as passable; others block
            if id != 0 && id != 18 {
                return i - step; // distance traveled before obstruction (approx of ih logic)
            }
            i += step;
        }
        -1
    }
}

const A: [i8;6] = [2,0,0,1,2,1];
