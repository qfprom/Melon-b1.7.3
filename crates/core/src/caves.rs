use crate::java_random::JavaRandom;

/// Base map generator (mapped from fv / MapGenBase).
/// Not fully parity-validated; range/seed structure mapped from bytecode.
pub struct MapGenBase {
    pub range: i32,
    pub rand: JavaRandom,
}

impl MapGenBase {
    pub fn new() -> Self {
        Self { range: 8, rand: JavaRandom::new(0) }
    }
}

/// Cave generator (mapped from sq / MapGenCaves), partial.
/// Main entry/seed/range structure mapped from fv/sq bytecode.
/// Inner tunnel carving (11-arg method) is simplified (NOT parity).
pub struct MapGenCaves {
    pub base: MapGenBase,
}

impl MapGenCaves {
    pub fn new() -> Self { Self { base: MapGenBase::new() } }

    /// Mapped from fv.a(cl, fd, int chunkX, int chunkZ, byte[] blocks)
    pub fn generate(&mut self, world_seed: i64, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        let range = self.base.range;
        self.base.rand.set_seed(world_seed);
        let r1 = (self.base.rand.next_long() / 2) * 2 + 1;
        let r2 = (self.base.rand.next_long() / 2) * 2 + 1;
        let mut cx = chunk_x - range;
        while cx <= chunk_x + range {
            let mut cz = chunk_z - range;
            while cz <= chunk_z + range {
                let seed = ((cx as i64).wrapping_mul(r1))
                    .wrapping_add((cz as i64).wrapping_mul(r2))
                    ^ world_seed;
                self.base.rand.set_seed(seed);
                self.carve_chunk(chunk_x, chunk_z, cx, cz, blocks);
                cz += 1;
            }
            cx += 1;
        }
    }

    /// Mapped from sq.a(fd,int localX,int localZ,int chunkX,int chunkZ,byte[])
    fn carve_chunk(&mut self, chunk_x: i32, chunk_z: i32, _local_x: i32, _local_z: i32, blocks: &mut [u8]) {
        let n1 = self.base.rand.next_i32_bound(40) + 1;
        let n2 = self.base.rand.next_i32_bound(n1) + 1;
        let mut count = self.base.rand.next_i32_bound(n2);
        if self.base.rand.next_i32_bound(15) != 0 { count = 0; }
        let mut i = 0;
        while i < count {
            let x = (chunk_x * 16 + self.base.rand.next_i32_bound(16)) as f64;
            let y_rand = self.base.rand.next_i32_bound(120) + 8;
            let y = self.base.rand.next_i32_bound(y_rand) as f64;
            let z = (chunk_z * 16 + self.base.rand.next_i32_bound(16)) as f64;
            let mut tunnels = 1;
            if self.base.rand.next_i32_bound(4) == 0 {
                self.carve_room(chunk_x, chunk_z, blocks, x, y, z);
                tunnels += self.base.rand.next_i32_bound(4);
            }
            let mut t = 0;
            while t < tunnels {
                let yaw = self.base.rand.next_f32() * std::f32::consts::PI * 2.0;
                let pitch = (self.base.rand.next_f32() - 0.5) * 2.0 / 8.0;
                let mut radius = self.base.rand.next_f32() * 2.0 + self.base.rand.next_f32();
                if self.base.rand.next_i32_bound(10) == 0 {
                    radius *= self.base.rand.next_f32() * self.base.rand.next_f32() * 3.0 + 1.0;
                }
                self.carve_tunnel(chunk_x, chunk_z, blocks, x, y, z, radius, yaw, pitch);
                t += 1;
            }
            i += 1;
        }
    }

    /// Mapped from sq.a(int,int,byte[],double,double,double) -> delegates to 11-arg.
    fn carve_room(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8], x: f64, y: f64, z: f64) {
        let r = 1.0 + self.base.rand.next_f32() * 6.0;
        self.carve_tunnel(chunk_x, chunk_z, blocks, x, y, z, r, 0.0, 0.0);
    }

    /// Simplified tunnel carve (NOT full sq 11-arg bytecode parity).
    /// Removes stone/dirt/grass to air in a small ellipsoid around the center.
    fn carve_tunnel(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8], x: f64, y: f64, z: f64, radius: f32, _yaw: f32, _pitch: f32) {
        let r = (radius * 2.0) as i32 + 1;
        let min_x = ((x as i32 - r) - chunk_x * 16).max(0);
        let max_x = ((x as i32 + r) - chunk_x * 16).min(15);
        let min_y = ((y as i32 - r).max(1)).min(126);
        let max_y = ((y as i32 + r).max(1)).min(126);
        let min_z = ((z as i32 - r) - chunk_z * 16).max(0);
        let max_z = ((z as i32 + r) - chunk_z * 16).min(15);
        for bx in min_x..=max_x {
            for bz in min_z..=max_z {
                for by in min_y..=max_y {
                    let idx = ((bz * 16 + bx) * 128 + by) as usize;
                    let id = blocks[idx];
                    if id == 1 || id == 2 || id == 3 || id == 13 { // stone/dirt/grass/gravel
                        blocks[idx] = 0;
                    }
                }
            }
        }
    }
}
