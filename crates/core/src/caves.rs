use crate::java_random::JavaRandom;

fn floor_f64(v: f64) -> i32 {
    let i = v as i32;
    if v < (i as f64) { i - 1 } else { i }
}

/// Base map generator (mapped from fv / MapGenBase).
pub struct MapGenBase {
    pub range: i32,
    pub rand: JavaRandom,
}

impl MapGenBase {
    pub fn new() -> Self {
        Self { range: 8, rand: JavaRandom::new(0) }
    }
}

/// Cave generator (mapped from sq / MapGenCaves).
/// Main structure and 11-arg tunnel method are bytecode-mapped. Not yet real-jar reference-validated.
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

    /// Mapped from sq.a(fd,int originChunkX,int originChunkZ,int targetChunkX,int targetChunkZ,byte[])
    /// NOTE: start position uses origin chunk coords (i,j); carving bounds use target chunk (k,l / this.c,this.d).
    fn carve_chunk(&mut self, target_chunk_x: i32, target_chunk_z: i32, origin_chunk_x: i32, origin_chunk_z: i32, blocks: &mut [u8]) {
        let n1 = self.base.rand.next_i32_bound(40) + 1;
        let n2 = self.base.rand.next_i32_bound(n1) + 1;
        let mut count = self.base.rand.next_i32_bound(n2);
        if self.base.rand.next_i32_bound(15) != 0 { count = 0; }
        let mut i = 0;
        while i < count {
            let x = (origin_chunk_x * 16 + self.base.rand.next_i32_bound(16)) as f64;
            let y_rand = self.base.rand.next_i32_bound(120) + 8;
            let y = self.base.rand.next_i32_bound(y_rand) as f64;
            let z = (origin_chunk_z * 16 + self.base.rand.next_i32_bound(16)) as f64;
            let mut tunnels = 1;
            if self.base.rand.next_i32_bound(4) == 0 {
                self.carve_room(target_chunk_x, target_chunk_z, blocks, x, y, z);
                tunnels += self.base.rand.next_i32_bound(4);
            }
            let mut t = 0;
            while t < tunnels {
                let yaw = self.base.rand.next_f32() * std::f32::consts::PI * 2.0;
                let pitch = (self.base.rand.next_f32() - 0.5) * 2.0 / 8.0;
                let radius = self.base.rand.next_f32() * 2.0 + self.base.rand.next_f32();
                self.carve_tunnel(target_chunk_x, target_chunk_z, blocks, x, y, z, radius, yaw, pitch, 0, 0, 1.0);
                t += 1;
            }
            i += 1;
        }
    }

    /// Mapped from sq.a(int,int,byte[],double,double,double)
    fn carve_room(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8], x: f64, y: f64, z: f64) {
        let r = 1.0 + self.base.rand.next_f32() * 6.0;
        // Java passes pos=-1, maxPos=-1, vertScale=0.5
        self.carve_tunnel(chunk_x, chunk_z, blocks, x, y, z, r, 0.0, 0.0, -1, -1, 0.5);
    }

    /// Mapped from sq.a(int,int,byte[],double,double,double,float,float,float,int,int,double) (11-arg).
    fn carve_tunnel(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8], mut x: f64, mut y: f64, mut z: f64,
        radius: f32, mut yaw: f32, mut pitch: f32, mut pos: i32, mut max_pos: i32, vert_scale: f64)
    {
        let center_x = (chunk_x * 16 + 8) as f64;
        let center_z = (chunk_z * 16 + 8) as f64;
        let mut f21 = 0.0f32;
        let mut f22 = 0.0f32;
        let mut local_rand = JavaRandom::new(self.base.rand.next_long());

        if max_pos <= 0 {
            let r = self.base.range * 16 - 16;
            max_pos = r - local_rand.next_i32_bound(r / 4);
        }
        let mut is_room = false;
        if pos == -1 {
            pos = max_pos / 2;
            is_room = true;
        }
        let split = local_rand.next_i32_bound(max_pos / 2) + max_pos / 4;
        let steep = local_rand.next_i32_bound(6) == 0;

        while pos < max_pos {
            let horiz = 1.5 + crate::math_helper::sin((pos as f32) * std::f32::consts::PI / (max_pos as f32)) * radius * 1.0;
            let vert = (horiz as f64) * vert_scale;
            let cos_pitch = crate::math_helper::cos(pitch);
            let sin_pitch = crate::math_helper::sin(pitch);
            x += (crate::math_helper::cos(yaw) * cos_pitch) as f64;
            y += sin_pitch as f64;
            z += (crate::math_helper::sin(yaw) * cos_pitch) as f64;

            if steep { pitch *= 0.92; } else { pitch *= 0.7; }
            pitch += f22 * 0.1;
            yaw += f21 * 0.1;
            f22 *= 0.9;
            f21 *= 0.75;
            f22 += (local_rand.next_f32() - local_rand.next_f32()) * local_rand.next_f32() * 2.0;
            f21 += (local_rand.next_f32() - local_rand.next_f32()) * local_rand.next_f32() * 4.0;

            if !is_room && pos == split && radius > 1.0 {
                // split into two branches
                let r1 = local_rand.next_f32() * 0.5 + 0.5;
                self.carve_tunnel(chunk_x, chunk_z, blocks, x, y, z, r1, yaw - 1.5707964, pitch / 3.0, pos, max_pos, 1.0);
                let r2 = local_rand.next_f32() * 0.5 + 0.5;
                self.carve_tunnel(chunk_x, chunk_z, blocks, x, y, z, r2, yaw + 1.5707964, pitch / 3.0, pos, max_pos, 1.0);
                return;
            }
            // Java: if not room and random skip (1/4), skip this carving step
            if !is_room && local_rand.next_i32_bound(4) == 0 {
                pos += 1;
                continue;
            }

            let dx = x - center_x;
            let dz = z - center_z;
            let remain = (max_pos - pos) as f64;
            let max_dist = (radius + 2.0 + 16.0) as f64;
            if dx*dx + dz*dz - remain*remain > max_dist*max_dist {
                return;
            }
            if x < center_x - 16.0 - (horiz as f64)*2.0 || z < center_z - 16.0 - (horiz as f64)*2.0 || x > center_x + 16.0 + (horiz as f64)*2.0 || z > center_z + 16.0 + (horiz as f64)*2.0 {
                pos += 1;
                continue;
            }

            let mut min_x = floor_f64(x - horiz as f64) - chunk_x * 16 - 1;
            let mut max_x = floor_f64(x + horiz as f64) - chunk_x * 16 + 1;
            let mut min_y = floor_f64(y - vert) - 1;
            let mut max_y = floor_f64(y + vert) + 1;
            let mut min_z = floor_f64(z - horiz as f64) - chunk_z * 16 - 1;
            let mut max_z = floor_f64(z + horiz as f64) - chunk_z * 16 + 1;
            if min_x < 0 { min_x = 0; }
            if max_x > 16 { max_x = 16; }
            if min_y < 1 { min_y = 1; }
            if max_y > 120 { max_y = 120; }
            if min_z < 0 { min_z = 0; }
            if max_z > 16 { max_z = 16; }

            let mut hit_water = false;
            let mut bx = min_x;
            while !hit_water && bx < max_x {
                let mut bz = min_z;
                while !hit_water && bz < max_z {
                    let mut by = max_y + 1;
                    while !hit_water && by >= min_y - 1 {
                        if by >= 0 && by < 128 {
                            let idx = (bx * 16 + bz) * 128 + by;
                            let id = blocks[idx as usize];
                            if id == 8 || id == 9 { hit_water = true; } // water B/C
                            if by != min_y - 1 && bx != min_x && bx != max_x - 1 && bz != min_z && bz != max_z - 1 {
                                by = min_y;
                            }
                        }
                        by -= 1;
                    }
                    bz += 1;
                }
                bx += 1;
            }
            if hit_water {
                pos += 1;
                continue;
            }

            bx = min_x;
            while bx < max_x {
                let dxn = ((bx + chunk_x * 16) as f64 + 0.5 - x) / (horiz as f64);
                let mut bz = min_z;
                while bz < max_z {
                    let dzn = ((bz + chunk_z * 16) as f64 + 0.5 - z) / (horiz as f64);
                    let mut hit_grass = false;
                    if dxn*dxn + dzn*dzn < 1.0 {
                        // Java: index starts at max_y, by starts at max_y-1; both decrement each iteration.
                    // Distance/lava threshold use by; block access uses index (= by+1).
                    let mut idx_y = max_y; // index y component
                    let mut by = max_y - 1;
                    while by >= min_y {
                        let idx = ((bx * 16 + bz) * 128 + idx_y) as usize;
                        let dynv = ((by as f64) + 0.5 - y) / vert;
                        if dynv > -0.7 && dxn*dxn + dynv*dynv + dzn*dzn < 1.0 {
                            let id = blocks[idx];
                            if id == 2 { hit_grass = true; } // grass
                            if id == 1 || id == 3 || id == 2 { // stone, dirt, grass
                                if by < 10 {
                                    blocks[idx] = 10; // lava
                                } else {
                                    blocks[idx] = 0;
                                    if hit_grass && idx_y > 0 && blocks[idx - 1] == 3 {
                                        blocks[idx - 1] = 2; // grass on top of dirt
                                    }
                                }
                            }
                        }
                        idx_y -= 1;
                        by -= 1;
                    }
                    }
                    bz += 1;
                }
                bx += 1;
            }
            if is_room { break; }
            pos += 1;
        }
    }
}
