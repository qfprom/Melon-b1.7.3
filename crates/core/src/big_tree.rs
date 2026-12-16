use crate::java_random::JavaRandom;
use crate::world::World;

/// Bytecode-mapped scaffold for ih (WorldGenBigTree / big oak tree).
/// Progress: entry/a()/node-building RNG order mapped; full block placement still approximate.
pub struct BigTree {
    rand: JavaRandom,
    world_present: bool,
    d_base: [i32; 3],
    e_height: i32,
    f_trunk_height: i32,
    m_height_limit: i32,
    g_width_scale: f64,
    h_branch_density: f64,
    i_branch_slope: f64,
    j_scale: f64,
    k_height_attenuation: f64,
    l_leaf_distance_limit: i32,
    n_leaf_distance_limit: i32,
    o_nodes: Vec<[i32;4]>,
}

impl BigTree {
    pub fn new() -> Self {
        Self {
            rand: JavaRandom::new(0),
            world_present: false,
            d_base: [0,0,0],
            e_height: 0,
            f_trunk_height: 0,
            m_height_limit: 12,
            g_width_scale: 0.618,
            h_branch_density: 1.0,
            i_branch_slope: 0.381,
            j_scale: 1.0,
            k_height_attenuation: 1.0,
            l_leaf_distance_limit: 1,
            n_leaf_distance_limit: 4,
            o_nodes: Vec::new(),
        }
    }

    /// Maps ih.a(fd, java.util.Random, int, int, int) entry sequence.
    pub fn generate(&mut self, world: &mut World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let l = rand.next_long();
        self.rand = JavaRandom::new(l); // ih.b.setSeed(l)
        self.d_base = [x,y,z];
        if self.e_height == 0 {
            self.e_height = 5 + self.rand.next_i32_bound(self.m_height_limit);
        }
        if !self.check_valid(world) {
            return false;
        }
        self.make_nodes_and_place(world);
        true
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

    /// ih.a(int) - shape/width factor for a given y offset from top.
    fn shape(&self, i: i32) -> f32 {
        if (i as f64) < (self.e_height as f64) * 0.3 {
            return -1.618f32;
        }
        let f = self.e_height as f32 / 2.0;
        let f1 = self.e_height as f32 / 2.0 - (i as f32);
        let f2 = if f1 == 0.0 {
            f
        } else if f1.abs() >= f {
            0.0
        } else {
            ((f.abs()).powi(2) - (f1.abs()).powi(2)).sqrt() as f32
        };
        f2 * 0.5
    }

    /// ih.a() node-building (RNG-order faithful for loops; placement still approximate).
    fn make_nodes_and_place(&mut self, world: &mut World) {
        self.f_trunk_height = ((self.e_height as f64) * self.g_width_scale) as i32;
        if self.f_trunk_height >= self.e_height {
            self.f_trunk_height = self.e_height - 1;
        }
        let mut n1 = (1.382 + ((self.k_height_attenuation * (self.e_height as f64) / 13.0).powi(2))).floor() as i32;
        if n1 < 1 { n1 = 1; }
        let mut nodes: Vec<[i32;4]> = Vec::with_capacity((n1 * self.e_height).max(1) as usize);
        let mut i3 = self.d_base[1] + self.e_height - self.n_leaf_distance_limit;
        let mut i4_count = 1i32;
        let i5 = self.d_base[1] + self.f_trunk_height;
        let mut i6 = i3 - self.d_base[1];
        // first node
        nodes.push([self.d_base[0], i3, self.d_base[2], i5]);
        i3 -= 1;
        while i6 >= 0 {
            let f8 = self.shape(i6);
            if f8 < 0.0 {
                i3 -= 1;
                i6 -= 1;
                continue;
            }
            let mut i7 = 0i32;
            while i7 < n1 {
                let d11 = self.j_scale * (f8 as f64) * ((self.rand.next_f32() as f64) + 0.328);
                let d13 = (self.rand.next_f32() as f64) * 2.0 * 3.14159;
                let i15 = ((d11 * d13.sin()) + (self.d_base[0] as f64) + 0.5).floor() as i32;
                let i16 = ((d11 * d13.cos()) + (self.d_base[2] as f64) + 0.5).floor() as i32;
                let a17 = [i15, i3, i16];
                let mut a19 = [i15, i3 + self.n_leaf_distance_limit, i16];
                if self.check_line(world, a17, a19) == -1 {
                    // adjust a19 by branch slope (mapped from ih.a())
                    let dx = i32::abs(self.d_base[0] - a17[0]) as f64;
                    let dz = i32::abs(self.d_base[2] - a17[2]) as f64;
                    let d20 = (dx*dx + dz*dz).sqrt();
                    let d22 = d20 * self.i_branch_slope;
                    if ((a17[1] as f64) - d22) > (i5 as f64) {
                        a19[1] = i5;
                    } else {
                        a19[1] = ((a17[1] as f64) - d22).floor() as i32;
                    }
                    if self.check_line(world, a19, a17) == -1 {
                        nodes.push([i15, i3, i16, a19[1]]);
                        i4_count += 1;
                    }
                }
                i7 += 1;
            }
            i3 -= 1;
            i6 -= 1;
        }
        // trim/copy nodes like ih.a()
        self.o_nodes = nodes.into_iter().take(i4_count as usize).collect();
        // placement (approximate, but keeps order b/c/d)
        self.place_foliage(world);
        self.place_trunk(world);
        self.place_branches(world);
    }

    /// ih.a(int[],int[]) - line check. Returns -1 if clear, else index of blocking axis distance.
    fn check_line(&self, world: &World, from: [i32;3], to: [i32;3]) -> i32 {
        let mut diff=[0i32;3]; let mut n=0i32; let mut max_axis=0i32;
        while n<3 { diff[n as usize]=to[n as usize]-from[n as usize]; if i32::abs(diff[n as usize]) > i32::abs(diff[max_axis as usize]) { max_axis=n; } n+=1; }
        if diff[max_axis as usize]==0 { return -1; }
        let b7 = A[max_axis as usize] as i32;
        let b8 = A[(max_axis+3) as usize] as i32;
        let step = if diff[max_axis as usize] > 0 { 1 } else { -1 };
        let d10 = (diff[b7 as usize] as f64) / (diff[max_axis as usize] as f64);
        let d12 = (diff[b8 as usize] as f64) / (diff[max_axis as usize] as f64);
        let mut n14 = 0i32;
        let mut n15 = diff[max_axis as usize] + step;
        while n14 != n15 {
            let mut a16 = from;
            a16[max_axis as usize] = (from[max_axis as usize] as f64 + (n14 as f64) + 0.5).floor() as i32;
            a16[b7 as usize] = (from[b7 as usize] as f64 + (n14 as f64) * d10 + 0.5).floor() as i32;
            a16[b8 as usize] = (from[b8 as usize] as f64 + (n14 as f64) * d12 + 0.5).floor() as i32;
            let id = world.get_block(a16[0], a16[1], a16[2]).unwrap_or(0);
            if id != 0 && id != 18 {
                return i32::abs(n14 - step);
            }
            n14 += step;
        }
        -1
    }

    fn place_line(&mut self, world: &mut World, from: [i32;3], to: [i32;3], block_id: u8) {
        let mut diff=[0i32;3]; let mut n=0i32; let mut max_axis=0i32;
        while n<3 { diff[n as usize]=to[n as usize]-from[n as usize]; if i32::abs(diff[n as usize]) > i32::abs(diff[max_axis as usize]) { max_axis=n; } n+=1; }
        if diff[max_axis as usize]==0 { return; }
        let b7 = A[max_axis as usize] as i32;
        let b8 = A[(max_axis+3) as usize] as i32;
        let step = if diff[max_axis as usize] > 0 { 1 } else { -1 };
        let d10 = (diff[b7 as usize] as f64) / (diff[max_axis as usize] as f64);
        let d12 = (diff[b8 as usize] as f64) / (diff[max_axis as usize] as f64);
        let mut n14 = 0i32;
        let n15 = diff[max_axis as usize] + step;
        while n14 != n15 {
            let mut a16 = from;
            a16[max_axis as usize] = ((from[max_axis as usize] as f64) + (n14 as f64) + 0.5).floor() as i32;
            a16[b7 as usize] = ((from[b7 as usize] as f64) + (n14 as f64) * d10 + 0.5).floor() as i32;
            a16[b8 as usize] = ((from[b8 as usize] as f64) + (n14 as f64) * d12 + 0.5).floor() as i32;
            world.set_block(a16[0], a16[1], a16[2], block_id, 0);
            n14 += step;
        }
    }

    /// ih.b() foliage pass (approximate shape, preserves node iteration order).
    fn place_foliage(&mut self, world: &mut World) {
        for i in 0..self.o_nodes.len() {
            let n = self.o_nodes[i];
            self.place_leaf_cluster(world, n[0], n[1], n[2]);
        }
    }

    /// ih.a(int,int,int) - leaf cluster at node
    fn place_leaf_cluster(&mut self, world: &mut World, x: i32, y: i32, z: i32) {
        let mut yy = y;
        let y_end = y + self.n_leaf_distance_limit;
        while yy < y_end {
            let f6 = self.leaf_radius(yy - y);
            self.place_leaf_layer(world, x, yy, z, f6, 1, 18);
            yy += 1;
        }
    }

    /// ih.b(int)
    fn leaf_radius(&self, i: i32) -> f32 {
        if i < 0 || i >= self.n_leaf_distance_limit { return -1.0; }
        if i == 0 || i == self.n_leaf_distance_limit - 1 { return 2.0; }
        3.0
    }

    /// ih.a(int,int,int,float,byte,int) - approximate leaf ellipsoid placement.
    fn place_leaf_layer(&mut self, world: &mut World, x: i32, y: i32, z: i32, radius: f32, axis: i8, block: u8) {
        let r = (radius as f64 + 0.618).floor() as i32;
        let b8 = A[axis as usize] as i32;
        let b9 = A[(axis + 3) as usize] as i32;
        let mut center = [x,y,z];
        let mut pos = [0i32,0,0];
        let mut n12 = -r;
        while n12 <= r {
            pos[b8 as usize] = center[b8 as usize] + n12;
            let mut n13 = -r;
            while n13 <= r {
                // distance check (approx of ih)
                let d = (( (n12 as f64).abs() + 0.5 ).powi(2) + ((n13 as f64).abs() + 0.5).powi(2)).sqrt();
                if d > (radius as f64) {
                    n13 += 1;
                    continue;
                }
                pos[b9 as usize] = center[b9 as usize] + n13;
                let id = world.get_block(pos[0], pos[1], pos[2]).unwrap_or(0);
                if id == 0 || id == 18 {
                    world.set_block(pos[0], pos[1], pos[2], block, 0);
                }
                n13 += 1;
            }
            n12 += 1;
        }
    }

    /// ih.c() trunk
    fn place_trunk(&mut self, world: &mut World) {
        let a0 = self.d_base;
        let mut a1 = self.d_base;
        a1[1] += self.f_trunk_height;
        self.place_line(world, a0, a1, 17);
    }

    /// ih.c(int) - whether node is high enough for branch trunk.
    fn should_place_branch(&self, y: i32) -> bool {
        (y as f64) >= (self.e_height as f64) * 0.2
    }

    /// ih.d() branches
    fn place_branches(&mut self, world: &mut World) {
        let n_nodes = self.o_nodes.len();
        let mut base = self.d_base;
        let mut i = 0usize;
        while i < n_nodes {
            let n = self.o_nodes[i];
            let node = [n[0], n[1], n[2]];
            base[1] = n[3];
            let rel = base[1] - self.d_base[1];
            if self.should_place_branch(rel) {
                self.place_line(world, base, node, 17);
            }
            i += 1;
        }
    }
}

const A: [i8;6] = [2,0,0,1,2,1];
