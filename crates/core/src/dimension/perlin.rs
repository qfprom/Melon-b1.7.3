//! Gradient noise used by the Nether and Sky generators.
//!
//! `crate::noise::PerlinNoise::fill_3d` refreshes its lattice corners when the integer Y changes. The real
//! game compares the Y wrapped to 0..=255, so a step of 256 cells keeps the previous corners. Nether density
//! samples Y with a step of 2053.236, whose fourth octave steps by 256.65 cells and hits that case.
//! This sampler has the wrapped comparison. It can be replaced by `crate::noise` once that is fixed there.

use crate::java_random::JavaRandom;

#[derive(Clone, Debug)]
struct Octave {
    perm: [u8; 512],
    offset: [f64; 3],
}

/// Position on one axis: wrapped lattice cell, offset inside the cell, and its smoothed weight.
struct Axis {
    cell: usize,
    frac: f64,
    weight: f64,
}

impl Axis {
    fn at(v: f64) -> Self {
        let mut cell = v as i32;
        if v < cell as f64 {
            cell -= 1;
        }
        let frac = v - cell as f64;
        let weight = frac * frac * frac * (frac * (frac * 6.0 - 15.0) + 10.0);
        Self { cell: (cell & 255) as usize, frac, weight }
    }
}

fn mix(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

/// Dot product with one of twelve edge directions.
fn slope(hash: u8, x: f64, y: f64, z: f64) -> f64 {
    let h = hash & 15;
    let u = if h < 8 { x } else { y };
    let v = match h {
        0..=3 => y,
        12 | 14 => x,
        _ => z,
    };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}

/// The flat variant uses a different direction set for one of its four corners.
fn slope_flat(hash: u8, x: f64, z: f64) -> f64 {
    let h = hash & 15;
    let u = (1 - ((h & 8) >> 3)) as f64 * x;
    let v = match h {
        0..=3 => 0.0,
        12 | 14 => x,
        _ => z,
    };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}

impl Octave {
    fn new(rand: &mut JavaRandom) -> Self {
        let offset = [rand.next_f64() * 256.0, rand.next_f64() * 256.0, rand.next_f64() * 256.0];
        let mut perm = [0u8; 512];
        for (i, p) in perm[..256].iter_mut().enumerate() {
            *p = i as u8;
        }
        for i in 0..256usize {
            let j = rand.next_i32_bound(256 - i as i32) as usize + i;
            perm.swap(i, j);
            perm[i + 256] = perm[i];
        }
        Self { perm, offset }
    }

    fn p(&self, i: usize) -> usize {
        self.perm[i] as usize
    }

    fn add_flat(&self, out: &mut [f64], g: &Grid, freq: f64) {
        let gain = 1.0 / freq;
        let mut cells = out.iter_mut();
        for xi in 0..g.size[0] {
            let x = Axis::at((g.origin[0] + xi as f64) * (g.scale[0] * freq) + self.offset[0]);
            for zi in 0..g.size[2] {
                let z = Axis::at((g.origin[2] + zi as f64) * (g.scale[2] * freq) + self.offset[2]);
                let a = self.p(self.p(x.cell)) + z.cell;
                let b = self.p(self.p(x.cell + 1)) + z.cell;
                let near = mix(
                    x.weight,
                    slope_flat(self.perm[a], x.frac, z.frac),
                    slope(self.perm[b], x.frac - 1.0, 0.0, z.frac),
                );
                let far = mix(
                    x.weight,
                    slope(self.perm[a + 1], x.frac, 0.0, z.frac - 1.0),
                    slope(self.perm[b + 1], x.frac - 1.0, 0.0, z.frac - 1.0),
                );
                *cells.next().unwrap() += mix(z.weight, near, far) * gain;
            }
        }
    }

    fn add_volume(&self, out: &mut [f64], g: &Grid, freq: f64) {
        let gain = 1.0 / freq;
        let mut cells = out.iter_mut();
        for xi in 0..g.size[0] {
            let x = Axis::at((g.origin[0] + xi as f64) * (g.scale[0] * freq) + self.offset[0]);
            for zi in 0..g.size[2] {
                let z = Axis::at((g.origin[2] + zi as f64) * (g.scale[2] * freq) + self.offset[2]);
                let mut held: Option<usize> = None;
                let mut edge = [0.0f64; 4];
                for yi in 0..g.size[1] {
                    let y = Axis::at((g.origin[1] + yi as f64) * (g.scale[1] * freq) + self.offset[1]);
                    if held != Some(y.cell) {
                        held = Some(y.cell);
                        let a = self.p(x.cell) + y.cell;
                        let b = self.p(x.cell + 1) + y.cell;
                        for (i, e) in edge.iter_mut().enumerate() {
                            let (up, back) = (i & 1, i >> 1);
                            let (dy, dz) = (y.frac - up as f64, z.frac - back as f64);
                            let ha = self.perm[self.p(a + up) + z.cell + back];
                            let hb = self.perm[self.p(b + up) + z.cell + back];
                            *e = mix(x.weight, slope(ha, x.frac, dy, dz), slope(hb, x.frac - 1.0, dy, dz));
                        }
                    }
                    let near = mix(y.weight, edge[0], edge[1]);
                    let far = mix(y.weight, edge[2], edge[3]);
                    *cells.next().unwrap() += mix(z.weight, near, far) * gain;
                }
            }
        }
    }
}

/// Sampling grid. Values are ordered x, then z, then y fastest.
pub struct Grid {
    pub origin: [f64; 3],
    pub size: [usize; 3],
    pub scale: [f64; 3],
}

/// Sum of octaves, each at half the frequency and twice the gain of the one before.
#[derive(Clone, Debug)]
pub struct Fractal {
    octaves: Vec<Octave>,
}

impl Fractal {
    pub fn new(rand: &mut JavaRandom, octaves: usize) -> Self {
        Self { octaves: (0..octaves).map(|_| Octave::new(rand)).collect() }
    }

    /// Grids of height one take the flat path, which ignores Y.
    pub fn sample(&self, grid: &Grid) -> Vec<f64> {
        let mut out = vec![0.0; grid.size.iter().product()];
        let mut freq = 1.0;
        for o in &self.octaves {
            if grid.size[1] == 1 {
                o.add_flat(&mut out, grid, freq);
            } else {
                o.add_volume(&mut out, grid, freq);
            }
            freq /= 2.0;
        }
        out
    }
}
