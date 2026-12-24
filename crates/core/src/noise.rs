//! Beta 1.7.3 noise: gradient ("Perlin") and simplex generators plus their octave stacks.

use crate::java_random::JavaRandom;

/// Random origin and doubled permutation table. Both noise kinds are seeded the same way.
#[derive(Debug, Clone)]
struct Lattice {
    xo: f64,
    yo: f64,
    zo: f64,
    /// Bytes, so that a whole stack of octaves stays in the processor's nearest cache.
    perm: [u8; 512],
}

impl Lattice {
    fn new(rand: &mut JavaRandom) -> Self {
        let xo = rand.next_f64() * 256.0;
        let yo = rand.next_f64() * 256.0;
        let zo = rand.next_f64() * 256.0;
        let mut perm = [0u8; 512];
        for (i, p) in perm.iter_mut().take(256).enumerate() {
            *p = i as u8;
        }
        for i in 0..256 {
            let j = rand.next_i32_bound(256 - i as i32) as usize + i;
            perm.swap(i, j);
            perm[i + 256] = perm[i];
        }
        Self { xo, yo, zo, perm }
    }

    #[inline(always)]
    fn at(&self, i: usize) -> usize { self.perm[i & 511] as usize }
}

/// Splits a coordinate into its lattice cell (0..=255) and the fraction inside that cell.
fn cell(v: f64) -> (usize, f64) {
    let mut whole = v as i32;
    if v < whole as f64 {
        whole = whole.wrapping_sub(1);
    }
    ((whole & 255) as usize, v - whole as f64)
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

/// Dot product with one of 16 gradients. The hash is random, so it must not decide any jumps.
#[inline(always)]
fn grad(hash: usize, x: f64, y: f64, z: f64) -> f64 {
    const U: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1];
    const V: [u8; 16] = [1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 0, 2, 0, 2];
    let (h, axes) = (hash & 15, [x, y, z, 0.0]);
    let sign = |v: f64, bit: usize| f64::from_bits(v.to_bits() ^ (bit as u64) << 63);
    sign(axes[U[h] as usize & 3], h & 1) + sign(axes[V[h] as usize & 3], h >> 1 & 1)
}

/// What the samples of one layer share: cell, fraction, faded fraction, and whether the layer below lies in
/// another cell.
#[derive(Debug, Clone, Copy)]
struct Layer { cell: usize, frac: f64, fade: f64, enters: bool }

/// One octave of 3D gradient noise.
#[derive(Debug, Clone)]
pub struct PerlinNoise {
    lattice: Lattice,
}

impl PerlinNoise {
    pub fn new(rand: &mut JavaRandom) -> Self {
        Self { lattice: Lattice::new(rand) }
    }

    /// The four values along the y edges of a cell, already interpolated in x.
    /// Order: (y0,z0), (y1,z0), (y0,z1), (y1,z1).
    fn edges(&self, xi: usize, yi: usize, zi: usize, x: f64, y: f64, z: f64, u: f64) -> [f64; 4] {
        let p = |i| self.lattice.at(i);
        let a = p(xi) + yi;
        let b = p(xi + 1) + yi;
        let corner = |dy: usize, dz: usize| {
            let (fy, fz) = (y - dy as f64, z - dz as f64);
            lerp(u, grad(p(p(a + dy) + zi + dz), x, fy, fz), grad(p(p(b + dy) + zi + dz), x - 1.0, fy, fz))
        };
        [corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)]
    }

    pub fn noise3(&self, x: f64, y: f64, z: f64) -> f64 {
        let (xi, x) = cell(x + self.lattice.xo);
        let (yi, y) = cell(y + self.lattice.yo);
        let (zi, z) = cell(z + self.lattice.zo);
        let e = self.edges(xi, yi, zi, x, y, z, fade(x));
        let v = fade(y);
        lerp(fade(z), lerp(v, e[0], e[1]), lerp(v, e[2], e[3]))
    }

    pub fn noise2(&self, x: f64, z: f64) -> f64 {
        self.noise3(x, z, 0.0)
    }

    /// Adds noise / `amplitude` to `out`, ordered x, then z, then y.
    ///
    /// Two Beta quirks matter here. A height of one uses a flat variant that ignores y. In the tall
    /// variant the cell edges are refreshed only when y enters a new cell, so they keep the y
    /// fraction of the first sample in that cell.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_3d(&self, out: &mut [f64], x: f64, y: f64, z: f64, x_size: i32, y_size: i32, z_size: i32, x_scale: f64, y_scale: f64, z_scale: f64, amplitude: f64) {
        self.add_to(out, [x, y, z], [x_size, y_size, z_size], [x_scale, y_scale, z_scale], amplitude, &mut Vec::new());
    }

    /// [`fill_3d`](Self::fill_3d) with a list to use over and over.
    fn add_to(&self, out: &mut [f64], [x, y, z]: [f64; 3], [x_size, y_size, z_size]: [i32; 3], [x_scale, y_scale, z_scale]: [f64; 3], amplitude: f64, layers: &mut Vec<Layer>) {
        let inv = 1.0 / amplitude;
        let l = &self.lattice;
        let mut slots = out.iter_mut();
        layers.clear();
        if y_size > 1 {
            // Every column has the same layers.
            let mut last = usize::MAX;
            layers.extend((0..y_size).map(|iy| {
                let (cell, frac) = cell((y + iy as f64) * y_scale + l.yo);
                Layer { cell, frac, fade: fade(frac), enters: std::mem::replace(&mut last, cell) != cell }
            }));
        }
        for ix in 0..x_size {
            let (xi, fx) = cell((x + ix as f64) * x_scale + l.xo);
            let u = fade(fx);
            for iz in 0..z_size {
                let (zi, fz) = cell((z + iz as f64) * z_scale + l.zo);
                let w = fade(fz);
                if y_size == 1 {
                    let a = l.at(l.at(xi));
                    let b = l.at(l.at(xi + 1));
                    let near = lerp(u, grad(l.at(a + zi), fx, 0.0, fz), grad(l.at(b + zi), fx - 1.0, 0.0, fz));
                    let far = lerp(u, grad(l.at(a + zi + 1), fx, 0.0, fz - 1.0), grad(l.at(b + zi + 1), fx - 1.0, 0.0, fz - 1.0));
                    *slots.next().unwrap() += lerp(w, near, far) * inv;
                    continue;
                }
                let mut e = [0.0; 4];
                for (layer, slot) in layers.iter().zip(&mut slots) {
                    if layer.enters { e = self.edges(xi, layer.cell, zi, fx, layer.frac, fz, u); }
                    let v = layer.fade;
                    *slot += lerp(w, lerp(v, e[0], e[1]), lerp(v, e[2], e[3])) * inv;
                }
            }
        }
    }
}

/// Stack of gradient octaves. Octave `i` has frequency 2^-i and amplitude 2^i.
#[derive(Debug, Clone)]
pub struct OctaveNoise {
    octaves: Vec<PerlinNoise>,
}

/// Where to sample: a corner, points per axis and the step between them.
pub struct Grid {
    pub origin: [f64; 3],
    pub size: [usize; 3],
    pub scale: [f64; 3],
}

impl OctaveNoise {
    pub fn new(rand: &mut JavaRandom, octaves: i32) -> Self {
        Self { octaves: (0..octaves).map(|_| PerlinNoise::new(rand)).collect() }
    }

    pub fn noise2(&self, x: f64, z: f64) -> f64 {
        let mut sum = 0.0;
        let mut freq = 1.0;
        for o in &self.octaves {
            sum += o.noise2(x * freq, z * freq) / freq;
            freq /= 2.0;
        }
        sum
    }

    /// Overwrites `out`, ordered x, then z, then y.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_3d(&self, out: &mut [f64], x: f64, y: f64, z: f64, x_size: i32, y_size: i32, z_size: i32, x_scale: f64, y_scale: f64, z_scale: f64) {
        out.fill(0.0);
        let mut freq = 1.0;
        let mut layers = Vec::new();
        for o in &self.octaves {
            o.add_to(out, [x, y, z], [x_size, y_size, z_size], [x_scale * freq, y_scale * freq, z_scale * freq], freq, &mut layers);
            freq /= 2.0;
        }
    }

    /// The same for a [`Grid`], into a new list.
    pub fn sample(&self, g: &Grid) -> Vec<f64> {
        let mut out = vec![0.0; g.size.iter().product()];
        let ([x, y, z], [sx, sy, sz], size) = (g.origin, g.scale, g.size.map(|n| n as i32));
        self.fill_3d(&mut out, x, y, z, size[0], size[1], size[2], sx, sy, sz);
        out
    }

    /// Flat fill, ordered x, then z. Beta accepts an amplitude argument here and ignores it.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_2d(&self, out: &mut [f64], x: i32, z: i32, x_size: i32, z_size: i32, x_scale: f64, z_scale: f64, _amplitude: f64) {
        self.fill_3d(out, x as f64, 10.0, z as f64, x_size, 1, z_size, x_scale, 1.0, z_scale);
    }
}

const SIMPLEX_GRADIENTS: [(f64, f64); 12] = [
    (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0),
    (1.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 0.0),
    (0.0, 1.0), (0.0, -1.0), (0.0, 1.0), (0.0, -1.0),
];

/// One octave of 2D simplex noise.
#[derive(Debug, Clone)]
pub struct SimplexNoise {
    lattice: Lattice,
}

impl SimplexNoise {
    pub fn new(rand: &mut JavaRandom) -> Self {
        Self { lattice: Lattice::new(rand) }
    }

    fn sample(&self, x: f64, y: f64) -> f64 {
        let root = 3.0f64.sqrt();
        let (skew, unskew) = (0.5 * (root - 1.0), (3.0 - root) / 6.0);
        // Not a true floor: whole numbers at or below zero also step down.
        let floor = |v: f64| if v > 0.0 { v as i32 } else { (v as i32).wrapping_sub(1) };
        let s = (x + y) * skew;
        let i = floor(x + s);
        let j = floor(y + s);
        let t = i.wrapping_add(j) as f64 * unskew;
        let x0 = x - (i as f64 - t);
        let y0 = y - (j as f64 - t);
        let (di, dj) = if x0 > y0 { (1usize, 0usize) } else { (0, 1) };
        let p = |i| self.lattice.at(i);
        let (i, j) = ((i & 255) as usize, (j & 255) as usize);
        let corner = |x: f64, y: f64, hash: usize| {
            let falloff = 0.5 - x * x - y * y;
            if falloff < 0.0 {
                return 0.0;
            }
            let (gx, gy) = SIMPLEX_GRADIENTS[hash % 12];
            let f2 = falloff * falloff;
            f2 * f2 * (gx * x + gy * y)
        };
        let n0 = corner(x0, y0, p(i + p(j)));
        let n1 = corner(x0 - di as f64 + unskew, y0 - dj as f64 + unskew, p(i + di + p(j + dj)));
        let n2 = corner(x0 - 1.0 + 2.0 * unskew, y0 - 1.0 + 2.0 * unskew, p(i + 1 + p(j + 1)));
        70.0 * (n0 + n1 + n2)
    }

    /// Adds noise * `amp` to `out`, ordered x, then y.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_2d(&self, out: &mut [f64], x: f64, y: f64, x_size: i32, y_size: i32, x_scale: f64, y_scale: f64, amp: f64) {
        let mut slots = out.iter_mut();
        for ix in 0..x_size {
            let sx = (x + ix as f64) * x_scale + self.lattice.xo;
            for iy in 0..y_size {
                let sy = (y + iy as f64) * y_scale + self.lattice.yo;
                *slots.next().unwrap() += self.sample(sx, sy) * amp;
            }
        }
    }
}

/// Stack of simplex octaves, used for the climate maps.
#[derive(Debug, Clone)]
pub struct OctaveSimplexNoise {
    octaves: Vec<SimplexNoise>,
}

impl OctaveSimplexNoise {
    pub fn new(rand: &mut JavaRandom, count: usize) -> Self {
        Self { octaves: (0..count).map(|_| SimplexNoise::new(rand)).collect() }
    }

    /// Overwrites `out`. `lacunarity` scales the frequency from one octave to the next.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_2d(&self, out: &mut [f64], x: f64, z: f64, x_size: i32, z_size: i32, x_scale: f64, z_scale: f64, lacunarity: f64) {
        out.fill(0.0);
        let (x_scale, z_scale) = (x_scale / 1.5, z_scale / 1.5);
        let mut persistence = 1.0;
        let mut freq = 1.0;
        for o in &self.octaves {
            o.fill_2d(out, x, z, x_size, z_size, x_scale * freq, z_scale * freq, 0.55 / persistence);
            freq *= lacunarity;
            persistence *= 0.5;
        }
    }
}
