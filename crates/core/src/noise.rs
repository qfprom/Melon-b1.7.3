use crate::java_random::JavaRandom;

#[derive(Debug, Clone)]
pub struct PerlinNoise {
    perm: [i32; 512],
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
fn lerp(t: f64, a: f64, b: f64) -> f64 { a + t * (b - a) }

/// 2D simplex noise (mapped from cc). Used by ug/xv biome climate.
#[derive(Clone, Debug)]
pub struct SimplexNoise {
    perm: [i32; 512],
    a: f64,
    b: f64,
    c: f64,
}

const CC_GRAD: [[i32; 3]; 12] = [
    [1,1,0],[-1,1,0],[1,-1,0],[-1,-1,0],
    [1,0,1],[-1,0,1],[1,0,-1],[-1,0,-1],
    [0,1,1],[0,-1,1],[0,1,-1],[0,-1,-1],
];
const F2: f64 = 0.3660254037844386;   // (sqrt(3)-1)/2
const G2: f64 = 0.21132486540518713;  // (3-sqrt(3))/6

impl SimplexNoise {
    pub fn new(rand: &mut JavaRandom) -> Self {
        let mut perm = [0i32; 512];
        let a = rand.next_f64() * 256.0;
        let b = rand.next_f64() * 256.0;
        let c = rand.next_f64() * 256.0;
        for i in 0..256i32 { perm[i as usize] = i; }
        for i in 0..256i32 {
            let j = rand.next_i32_bound(256 - i) + i;
            let tmp = perm[i as usize];
            perm[i as usize] = perm[j as usize];
            perm[j as usize] = tmp;
            perm[(i + 256) as usize] = perm[i as usize];
        }
        Self { perm, a, b, c }
    }

    fn floor_i(v: f64) -> i32 {
        if v > 0.0 { v as i32 } else { (v as i32) - 1 }
    }

    fn grad(g: [i32;3], x: f64, y: f64) -> f64 {
        (g[0] as f64) * x + (g[1] as f64) * y
    }

    /// Mapped from cc.a(double[], double x, double y, int xSize, int ySize, double xScale, double yScale, double amp)
    pub fn fill_2d(&self, out: &mut [f64], x: f64, y: f64, x_size: i32, y_size: i32, x_scale: f64, y_scale: f64, amp: f64) {
        let mut idx = 0usize;
        let mut xi = 0i32;
        while xi < x_size {
            let x_in = (x + (xi as f64)) * x_scale + self.a;
            let mut yi = 0i32;
            while yi < y_size {
                let y_in = (y + (yi as f64)) * y_scale + self.b;
                let s = (x_in + y_in) * F2;
                let i = Self::floor_i(x_in + s);
                let j = Self::floor_i(y_in + s);
                let t = ((i + j) as f64) * G2;
                let x0 = (i as f64) - t;
                let y0 = (j as f64) - t;
                let dx0 = x_in - x0;
                let dy0 = y_in - y0;
                let (i1, j1) = if dx0 > dy0 { (1i32, 0i32) } else { (0i32, 1i32) };
                let dx1 = dx0 - (i1 as f64) + G2;
                let dy1 = dy0 - (j1 as f64) + G2;
                let dx2 = dx0 - 1.0 + 2.0 * G2;
                let dy2 = dy0 - 1.0 + 2.0 * G2;
                let ii = (i & 255) as usize;
                let jj = (j & 255) as usize;
                let gi0 = (self.perm[ii + (self.perm[jj] as usize)] % 12) as usize;
                let gi1 = (self.perm[ii + (i1 as usize) + (self.perm[jj + (j1 as usize)] as usize)] % 12) as usize;
                let gi2 = (self.perm[ii + 1 + (self.perm[jj + 1] as usize)] % 12) as usize;

                let mut t0 = 0.5 - dx0*dx0 - dy0*dy0;
                let n0 = if t0 < 0.0 { 0.0 } else { t0 *= t0; t0 * t0 * Self::grad(CC_GRAD[gi0], dx0, dy0) };
                let mut t1 = 0.5 - dx1*dx1 - dy1*dy1;
                let n1 = if t1 < 0.0 { 0.0 } else { t1 *= t1; t1 * t1 * Self::grad(CC_GRAD[gi1], dx1, dy1) };
                let mut t2 = 0.5 - dx2*dx2 - dy2*dy2;
                let n2 = if t2 < 0.0 { 0.0 } else { t2 *= t2; t2 * t2 * Self::grad(CC_GRAD[gi2], dx2, dy2) };

                out[idx] += 70.0 * (n0 + n1 + n2) * amp;
                idx += 1;
                yi += 1;
            }
            xi += 1;
        }
    }
}

/// 2D octave simplex noise (mapped from ug) used by xv biome climate.
#[derive(Clone, Debug)]
pub struct OctaveSimplexNoise {
    octaves: Vec<SimplexNoise>,
}

impl OctaveSimplexNoise {
    pub fn new(rand: &mut JavaRandom, count: usize) -> Self {
        let mut octaves = Vec::with_capacity(count);
        for _ in 0..count { octaves.push(SimplexNoise::new(rand)); }
        Self { octaves }
    }

    /// Mapped from ug.a(double[],double,double,int,int,double,double,double) -> delegates with 0.5
    pub fn fill_2d(&self, out: &mut [f64], x: f64, z: f64, x_size: i32, z_size: i32, x_scale: f64, z_scale: f64, amp: f64) {
        self.fill_2d_detail(out, x, z, x_size, z_size, x_scale, z_scale, amp, 0.5);
    }

    /// Mapped from ug.a(double[],double,double,int,int,double,double,double,double)
    pub fn fill_2d_detail(&self, out: &mut [f64], x: f64, z: f64, x_size: i32, z_size: i32, mut x_scale: f64, mut z_scale: f64, lac: f64, persist: f64) {
        x_scale /= 1.5;
        z_scale /= 1.5;
        if out.len() < (x_size*z_size) as usize {
            // should not happen in our usage
        } else {
            for v in out.iter_mut().take((x_size*z_size) as usize) { *v = 0.0; }
        }
        let mut amp = 1.0f64;
        let mut scale = 1.0f64;
        for n in &self.octaves {
            n.fill_2d(out, x, z, x_size, z_size, x_scale * scale, z_scale * scale, 0.55 / amp);
            scale *= lac;
            amp *= persist;
        }
    }
}


fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let h = hash & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { z };
    (if (h & 1) == 0 { u } else { -u }) + (if (h & 2) == 0 { v } else { -v })
}

fn grad2(hash: i32, x: f64, y: f64) -> f64 {
    let h = hash & 15;
    let u = (1 - ((h & 8) >> 3)) as f64 * x;
    let v = if h < 4 { 0.0 } else if h == 12 || h == 14 { x } else { y };
    (if (h & 1) == 0 { u } else { -u }) + (if (h & 2) == 0 { v } else { -v })
}

impl PerlinNoise {
    pub fn new(rand: &mut JavaRandom) -> Self {
        let xo = rand.next_f64() * 256.0;
        let yo = rand.next_f64() * 256.0;
        let zo = rand.next_f64() * 256.0;
        let mut perm = [0i32; 512];
        for i in 0..256i32 { perm[i as usize] = i; }
        for i in 0..256i32 {
            let j = rand.next_i32_bound(256 - i) + i;
            let tmp = perm[i as usize];
            perm[i as usize] = perm[j as usize];
            perm[j as usize] = tmp;
            perm[(i + 256) as usize] = perm[i as usize];
        }
        Self { perm, xo, yo, zo }
    }

    pub fn noise3(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut x = x + self.xo;
        let mut y = y + self.yo;
        let mut z = z + self.zo;
        let mut xi = x.floor() as i32;
        let mut yi = y.floor() as i32;
        let mut zi = z.floor() as i32;
        if x < xi as f64 { xi -= 1; }
        if y < yi as f64 { yi -= 1; }
        if z < zi as f64 { zi -= 1; }
        let xf = xi & 255;
        let yf = yi & 255;
        let zf = zi & 255;
        x -= xi as f64;
        y -= yi as f64;
        z -= zi as f64;
        let u = fade(x);
        let v = fade(y);
        let w = fade(z);
        let a = self.perm[xf as usize] + yf;
        let aa = self.perm[a as usize] + zf;
        let ab = self.perm[(a + 1) as usize] + zf;
        let b = self.perm[(xf + 1) as usize] + yf;
        let ba = self.perm[b as usize] + zf;
        let bb = self.perm[(b + 1) as usize] + zf;
        let x1 = lerp(u,
            grad(self.perm[aa as usize], x, y, z),
            grad(self.perm[ba as usize], x - 1.0, y, z));
        let x2 = lerp(u,
            grad(self.perm[ab as usize], x, y - 1.0, z),
            grad(self.perm[bb as usize], x - 1.0, y - 1.0, z));
        let y1 = lerp(v, x1, x2);
        let x3 = lerp(u,
            grad(self.perm[(aa + 1) as usize], x, y, z - 1.0),
            grad(self.perm[(ba + 1) as usize], x - 1.0, y, z - 1.0));
        let x4 = lerp(u,
            grad(self.perm[(ab + 1) as usize], x, y - 1.0, z - 1.0),
            grad(self.perm[(bb + 1) as usize], x - 1.0, y - 1.0, z - 1.0));
        let y2 = lerp(v, x3, x4);
        lerp(w, y1, y2)
    }

    pub fn noise2(&self, x: f64, z: f64) -> f64 {
        self.noise3(x, z, 0.0)
    }

    pub fn fill_3d(&self, out: &mut [f64], x: f64, y: f64, z: f64, x_size: i32, y_size: i32, z_size: i32, x_scale: f64, y_scale: f64, z_scale: f64, amplitude: f64) {
        if y_size == 1 {
            // 2D case (Beta am fill special-case). Approximate but close; TODO parity-refine.
            let mut idx = 0usize;
            let inv_amp = 1.0 / amplitude;
            for xi in 0..x_size {
                let mut xf = (x + (xi as f64)) * x_scale + self.xo;
                let mut x_int = xf.floor() as i32;
                if xf < x_int as f64 { x_int -= 1; }
                let x_mask = x_int & 255;
                xf -= x_int as f64;
                let u = fade(xf);
                for zi in 0..z_size {
                    let mut zf = (z + (zi as f64)) * z_scale + self.zo;
                    let mut z_int = zf.floor() as i32;
                    if zf < z_int as f64 { z_int -= 1; }
                    let z_mask = z_int & 255;
                    zf -= z_int as f64;
                    let w = fade(zf);
                    let a = self.perm[x_mask as usize];
                    let aa = self.perm[a as usize] + z_mask;
                    let b = self.perm[(x_mask + 1) as usize];
                    let ba = self.perm[b as usize] + z_mask;
                    let x1 = lerp(u, grad2(self.perm[aa as usize], xf, zf), grad(self.perm[ba as usize], xf - 1.0, 0.0, zf));
                    let x2 = lerp(u, grad(self.perm[(aa + 1) as usize], xf, 0.0, zf - 1.0), grad(self.perm[(ba + 1) as usize], xf - 1.0, 0.0, zf - 1.0));
                    let val = lerp(w, x1, x2);
                    out[idx] += val * inv_amp;
                    idx += 1;
                }
            }
            return;
        }
        // full 3D
        let mut idx = 0usize;
        let inv_amp = 1.0 / amplitude;
        let mut last_y_int = -1i32;
        let mut l1=0.0; let mut l2=0.0; let mut l3=0.0; let mut l4=0.0;
        for xi in 0..x_size {
            let mut xf = (x + (xi as f64)) * x_scale + self.xo;
            let mut x_int = xf.floor() as i32;
            if xf < x_int as f64 { x_int -= 1; }
            let x_mask = x_int & 255;
            xf -= x_int as f64;
            let u = fade(xf);
            for zi in 0..z_size {
                let mut zf = (z + (zi as f64)) * z_scale + self.zo;
                let mut z_int = zf.floor() as i32;
                if zf < z_int as f64 { z_int -= 1; }
                let z_mask = z_int & 255;
                zf -= z_int as f64;
                let w = fade(zf);
                for yi in 0..y_size {
                    let mut yf = (y + (yi as f64)) * y_scale + self.yo;
                    let mut y_int = yf.floor() as i32;
                    if yf < y_int as f64 { y_int -= 1; }
                    let y_mask = y_int & 255;
                    yf -= y_int as f64;
                    let v = fade(yf);
                    if yi == 0 || y_int != last_y_int {
                        last_y_int = y_int;
                        let a = self.perm[x_mask as usize] + y_mask;
                        let aa = self.perm[a as usize] + z_mask;
                        let ab = self.perm[(a + 1) as usize] + z_mask;
                        let b = self.perm[(x_mask + 1) as usize] + y_mask;
                        let ba = self.perm[b as usize] + z_mask;
                        let bb = self.perm[(b + 1) as usize] + z_mask;
                        l1 = lerp(u, grad(self.perm[aa as usize], xf, yf, zf), grad(self.perm[ba as usize], xf - 1.0, yf, zf));
                        l2 = lerp(u, grad(self.perm[ab as usize], xf, yf - 1.0, zf), grad(self.perm[bb as usize], xf - 1.0, yf - 1.0, zf));
                        l3 = lerp(u, grad(self.perm[(aa + 1) as usize], xf, yf, zf - 1.0), grad(self.perm[(ba + 1) as usize], xf - 1.0, yf, zf - 1.0));
                        l4 = lerp(u, grad(self.perm[(ab + 1) as usize], xf, yf - 1.0, zf - 1.0), grad(self.perm[(bb + 1) as usize], xf - 1.0, yf - 1.0, zf - 1.0));
                    }
                    let y1 = lerp(v, l1, l2);
                    let y2 = lerp(v, l3, l4);
                    let val = lerp(w, y1, y2);
                    out[idx] += val * inv_amp;
                    idx += 1;
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct OctaveNoise {
    generators: Vec<PerlinNoise>,
}

impl OctaveNoise {
    pub fn new(rand: &mut JavaRandom, octaves: i32) -> Self {
        let mut generators = Vec::with_capacity(octaves as usize);
        for _ in 0..octaves {
            generators.push(PerlinNoise::new(rand));
        }
        Self { generators }
    }

    pub fn noise2(&self, x: f64, z: f64) -> f64 {
        let mut sum = 0.0;
        let mut amp = 1.0;
        for g in &self.generators {
            sum += g.noise2(x * amp, z * amp) / amp;
            amp /= 2.0;
        }
        sum
    }

    pub fn fill_3d(&self, out: &mut [f64], x: f64, y: f64, z: f64, x_size: i32, y_size: i32, z_size: i32, x_scale: f64, y_scale: f64, z_scale: f64) {
        for v in out.iter_mut() { *v = 0.0; }
        let mut amp = 1.0;
        for g in &self.generators {
            g.fill_3d(out, x, y, z, x_size, y_size, z_size, x_scale * amp, y_scale * amp, z_scale * amp, amp);
            amp /= 2.0;
        }
    }

    pub fn fill_2d(&self, out: &mut [f64], x: i32, z: i32, x_size: i32, z_size: i32, x_scale: f64, z_scale: f64, _amplitude: f64) {
        for v in out.iter_mut() { *v = 0.0; }
        let mut amp = 1.0;
        for g in &self.generators {
            g.fill_3d(out, x as f64, 10.0, z as f64, x_size, 1, z_size, x_scale * amp, 1.0, z_scale * amp, amp);
            amp /= 2.0;
        }
    }
}
