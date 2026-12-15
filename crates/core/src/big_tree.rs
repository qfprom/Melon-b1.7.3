use crate::java_random::JavaRandom;
use crate::world::World;

/// Partial bytecode-mapped scaffold for ih (WorldGenBigTree / big oak tree).
/// NOT parity-faithful yet: entry + e()/a(int[],int[]) mapped; shape/placement TODO.
pub struct BigTree {
    rand: JavaRandom,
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
        // ih.a() partial: compute trunk height f
        self.f_trunk_height = ((self.e_height as f64) * 0.618) as i32;
        if self.f_trunk_height >= self.e_height { self.f_trunk_height = self.e_height - 1; }
        if self.f_trunk_height < 1 { self.f_trunk_height = 1; }
        self.place_approx(world);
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

    /// ih.a(int[],int[],int) - place a line of blocks.
    fn place_line(&mut self, world: &mut World, from: [i32;3], to: [i32;3], block_id: u8) {
        let mut diff=[0i32;3]; let mut n=0i32; let mut max_axis=0i32;
        while n<3 { diff[n as usize]=to[n as usize]-from[n as usize]; if diff[n as usize].abs() > diff[max_axis as usize].abs() { max_axis=n; } n+=1; }
        if diff[max_axis as usize]==0 { return; }
        let other_a = A[max_axis as usize] as i32;
        let other_b = A[(max_axis + 3) as usize] as i32;
        let step: i32 = if diff[max_axis as usize] > 0 { 1 } else { -1 };
        let d0 = (diff[other_a as usize] as f64) / (diff[max_axis as usize] as f64);
        let d1 = (diff[other_b as usize] as f64) / (diff[max_axis as usize] as f64);
        let mut p=[0i32;3]; let mut i=0i32; let end = diff[max_axis as usize] + step;
        while i != end {
            p[max_axis as usize] = from[max_axis as usize] + i;
            p[other_a as usize] = (from[other_a as usize] as f64 + (i as f64) * d0) as i32;
            p[other_b as usize] = (from[other_b as usize] as f64 + (i as f64) * d1) as i32;
            world.set_block(p[0],p[1],p[2],block_id,0);
            i += step;
        }
    }

    /// ih.c() - place trunk (3-line thick trunk per bytecode).
    fn place_trunk(&mut self, world: &mut World) {
        let x = self.d_base[0];
        let y0 = self.d_base[1];
        let y1 = self.d_base[1] + self.f_trunk_height;
        let z = self.d_base[2];
        let mut a = [x,y0,z];
        let mut b = [x,y1,z];
        self.place_line(world, a, b, 17);
        a[2] += 1;
        b[2] += 1;
        self.place_line(world, a, b, 17);
        a[0] -= 1;
        b[0] -= 1;
        self.place_line(world, a, b, 17);
    }

    /// ih.a(int,int,int,float,byte,int) - leaf cluster placement (bytecode-mapped).
    fn place_leaf_cluster(&mut self, world: &mut World, x:i32,y:i32,z:i32,radius:f32,axis:i8,_block_id:i32) {
        let r = (radius as f64 + 0.618) as i32;
        let b1 = A[axis as usize] as i32;
        let b2 = A[(axis as i32 + 3) as usize] as i32;
        let center = [x,y,z];
        let mut p = [0i32;3];
        let mut n1 = -r;
        while n1 <= r {
            p[b1 as usize] = center[b1 as usize] + n1;
            let mut n2 = -r;
            while n2 <= r {
                let d = (((n1.abs() as f64) + 0.5).powi(2) + ((n2.abs() as f64) + 0.5).powi(2)).sqrt();
                if d > (radius as f64) {
                    n2 += 1;
                    continue;
                }
                p[b2 as usize] = center[b2 as usize] + n2;
                p[axis as usize] = center[axis as usize];
                let id = world.get_block(p[0],p[1],p[2]).unwrap_or(0);
                if id == 0 || id == 18 {
                    world.set_block(p[0],p[1],p[2],18,0);
                }
                n2 += 1;
            }
            n1 += 1;
        }
    }

    /// ih.a(int) - leaf radius factor for layer y.
    fn leaf_radius(&self, y: i32) -> f32 {
        if (y as f64) < (self.e_height as f64) * 0.3 {
            return -1.618;
        }
        let half = (self.e_height as f32) / 2.0;
        let dist = half - (y as f32);
        let v = if dist == 0.0 {
            half
        } else if dist.abs() >= half {
            0.0
        } else {
            ((half as f64).powi(2) - (dist as f64).abs().powi(2)).sqrt() as f32
        };
        v * 0.5
    }

    /// ih.c(int)
    fn should_place_leaf(&self, y: i32) -> bool {
        (y as f64) >= (self.e_height as f64) * 0.2
    }

    /// ih.b(int) - foliage radius for leaf layer offset.
    fn foliage_radius(&self, i: i32) -> f32 {
        if i < 0 || i >= self.n_leaf_distance_limit { return -1.0; }
        if i == 0 || i == self.n_leaf_distance_limit - 1 { return 2.0; }
        3.0
    }

    /// ih.a(int,int,int) - place leaf clusters around node.
    fn place_leaf_node(&mut self, world: &mut World, x:i32,y:i32,z:i32) {
        let mut yy = y;
        let end = y + self.n_leaf_distance_limit;
        while yy < end {
            let r = self.foliage_radius(yy - y);
            self.place_leaf_cluster(world, x, yy, z, r, 1, 18);
            yy += 1;
        }
    }

    /// ih.b() - place all foliage nodes.
    fn place_foliage(&mut self, world: &mut World) {
        let nodes = self.o_nodes.clone();
        for n in nodes {
            self.place_leaf_node(world, n[0], n[1], n[2]);
        }
    }

    /// ih.d() - place branches.
    fn place_branches(&mut self, world: &mut World) {
        let nodes = self.o_nodes.clone();
        let mut base = [self.d_base[0], self.d_base[1], self.d_base[2]];
        for n in nodes {
            let branch_top = [n[0], n[1], n[2]];
            base[1] = n[3];
            let dy = base[1] - self.d_base[1];
            if self.should_place_leaf(dy) {
                self.place_line(world, base, branch_top, 17);
            }
        }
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
        let endv = diff[max_axis as usize] + step;
        while i != endv {
            p[max_axis as usize] = from[max_axis as usize] + i;
            p[other_a as usize] = Self::floor_d((from[other_a as usize] as f64) + (i as f64) * d0);
            p[other_b as usize] = Self::floor_d((from[other_b as usize] as f64) + (i as f64) * d1);
            let id = world.get_block(p[0],p[1],p[2]).unwrap_or(0);
            // ih treats 0 (air) and 18 (leaves) as passable; others block
            if id != 0 && id != 18 {
                break;
            }
            i += step;
        }
        if i == endv { -1 } else { i.abs() }
    }

    fn floor_d(v: f64) -> i32 { let i=v as i32; if v < i as f64 { i-1 } else { i } }

    /// ih.a() - build foliage node list (bytecode-mapped, simplified tail).
    fn build_nodes(&mut self, world: &World) {
        self.f_trunk_height = ((self.e_height as f64) * self.g_width_scale) as i32;
        if self.f_trunk_height >= self.e_height { self.f_trunk_height = self.e_height - 1; }
        let mut count = (1.382 + ((self.k_height_attenuation * (self.e_height as f64) / 13.0).powi(2))) as i32;
        if count < 1 { count = 1; }
        let mut nodes: Vec<[i32;4]> = Vec::with_capacity((count * self.e_height).max(1) as usize);
        let mut y = self.d_base[1] + self.e_height - self.n_leaf_distance_limit;
        let mut n_count = 1i32;
        let top_y = self.d_base[1] + self.f_trunk_height;
        let mut rel = y - self.d_base[1];
        // first node
        nodes.push([self.d_base[0], y, self.d_base[2], top_y]);
        y -= 1;
        while rel >= 0 {
            let f = self.leaf_radius(rel);
            if f < 0.0 {
                y -= 1; rel -= 1; continue;
            }
            let mut j = 0i32;
            while j < count {
                let d11 = self.j_scale * (f as f64) * ((self.rand.next_f32() as f64) + 0.328);
                let d13 = (self.rand.next_f32() as f64) * 2.0 * std::f64::consts::PI;
                let x = Self::floor_d(d11 * d13.sin() + self.d_base[0] as f64 + 0.5);
                let z = Self::floor_d(d11 * d13.cos() + self.d_base[2] as f64 + 0.5);
                let p1 = [x, y, z];
                let p2 = [x, y + self.n_leaf_distance_limit, z];
                if self.check_line(world, p1, p2) == -1 {
                    let base_mid = [self.d_base[0], self.d_base[1], self.d_base[2]];
                    let dist = (((self.d_base[0]-p1[0]) as f64).powi(2) + ((self.d_base[2]-p1[2]) as f64).powi(2)).sqrt();
                    let d22 = dist * self.i_branch_slope;
                    let mut p_mid = base_mid;
                    if (p1[1] as f64 - d22) > (top_y as f64) {
                        p_mid[1] = top_y;
                    } else {
                        p_mid[1] = (p1[1] as f64 - d22) as i32;
                    }
                    if self.check_line(world, p_mid, p1) == -1 {
                        if (n_count as usize) < nodes.capacity() {
                            nodes.push([x, y, z, p_mid[1]]);
                            n_count += 1;
                        }
                    }
                }
                j += 1;
            }
            y -= 1;
            rel -= 1;
        }
        self.o_nodes = nodes;
        let _ = n_count;
    }

    /// Placement using mapped ih methods (node gen simplified from ih.a()).
    fn place_approx(&mut self, world: &mut World) {
        self.build_nodes(world);
        // ih order: b() foliage, c() trunk, d() branches
        self.place_foliage(world);
        self.place_trunk(world);
        self.place_branches(world);
    }

}

const A: [i8;6] = [2,0,0,1,2,1];
