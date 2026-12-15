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
            g_width_scale: 1.0,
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

    /// ih.c() - place trunk.
    fn place_trunk(&mut self, world: &mut World) {
        let x = self.d_base[0];
        let y0 = self.d_base[1];
        let y1 = self.d_base[1] + self.f_trunk_height;
        let z = self.d_base[2];
        self.place_line(world, [x,y0,z], [x,y1,z], 17);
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
        let end = diff[max_axis as usize] + step;
        while i != end {
            p[max_axis as usize] = from[max_axis as usize] + i;
            p[other_a as usize] = (from[other_a as usize] as f64 + (i as f64) * d0) as i32;
            p[other_b as usize] = (from[other_b as usize] as f64 + (i as f64) * d1) as i32;
            let id = world.get_block(p[0],p[1],p[2]).unwrap_or(0);
            // ih treats 0 (air) and 18 (leaves) as passable; others block
            if id != 0 && id != 18 {
                return i; // approx
            }
            i += step;
        }
        -1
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

    /// Temporary placement approximation (NOT faithful ih.a/b/d). Uses mapped trunk/leaf helpers.
    /// TODO: replace with faithful ih.a() node generation and full b/c/d.
    fn place_approx(&mut self, world: &mut World) {
        let [x,y,z] = self.d_base;
        let h = self.e_height.max(5);
        self.f_trunk_height = self.f_trunk_height.max(1).min(h);
        // approximate node list (NOT ih.a() faithful)
        self.o_nodes.clear();
        let top = y + h;
        self.o_nodes.push([x, top - self.n_leaf_distance_limit, z, y + self.f_trunk_height]);
        // a few side nodes
        let side_count = 2 + (self.rand.next_i32_bound(3));
        for _ in 0..side_count {
            let dy = y + self.f_trunk_height + self.rand.next_i32_bound((h - self.f_trunk_height).max(1));
            let ox = x + self.rand.next_i32_bound(5) - 2;
            let oz = z + self.rand.next_i32_bound(5) - 2;
            self.o_nodes.push([ox, dy, oz, dy]);
        }
        // ih order: b() foliage, c() trunk, d() branches
        self.place_foliage(world);
        self.place_trunk(world);
        self.place_branches(world);
    }
}

const A: [i8;6] = [2,0,0,1,2,1];
