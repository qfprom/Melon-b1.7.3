use crate::java_random::JavaRandom;
use crate::noise::OctaveNoise;

/// Early Beta terrain density generator mapped from yf (overworld ChunkProviderGenerate).
/// This is a partial, in-progress parity implementation. Only the density field has
/// a real-jar reference vector so far.
pub struct BetaTerrainGenerator {
    k: OctaveNoise, // 16
    l: OctaveNoise, // 16
    m: OctaveNoise, // 8
    _n: OctaveNoise, // 4
    _o: OctaveNoise, // 4
    a: OctaveNoise, // 10
    b: OctaveNoise, // 16
    _c: OctaveNoise, // 8
    g: Vec<f64>,
    h: Vec<f64>,
    d: Vec<f64>,
    e: Vec<f64>,
    f: Vec<f64>,
}

impl BetaTerrainGenerator {
    pub fn new(seed: i64) -> Self {
        let mut rand = JavaRandom::new(seed);
        let k = OctaveNoise::new(&mut rand, 16);
        let l = OctaveNoise::new(&mut rand, 16);
        let m = OctaveNoise::new(&mut rand, 8);
        let _n = OctaveNoise::new(&mut rand, 4);
        let _o = OctaveNoise::new(&mut rand, 4);
        let a = OctaveNoise::new(&mut rand, 10);
        let b = OctaveNoise::new(&mut rand, 16);
        let _c = OctaveNoise::new(&mut rand, 8);
        Self { k,l,m,_n,_o,a,b,_c, g:Vec::new(),h:Vec::new(),d:Vec::new(),e:Vec::new(),f:Vec::new() }
    }

    /// Mapped from yf.a(double[], int x, int y, int z, int xSize, int ySize, int zSize)
    /// Reference: seed=12345, x=0,y=0,z=0,sx=5,sy=17,sz=5, const temp/humidity 0.5 => hash -4933882312571535651
    pub fn generate_density(&mut self, x: i32, y: i32, z: i32, x_size: i32, y_size: i32, z_size: i32, temps: &[f64], humidities: &[f64]) -> Vec<f64> {
        let len = (x_size * y_size * z_size) as usize;
        let mut out = vec![0.0f64; len];
        let d8 = 684.412f64;
        let d10 = 684.412f64;

        self.g = vec![0.0; (x_size * z_size) as usize];
        self.h = vec![0.0; (x_size * z_size) as usize];
        // 2D fills (uf.a(double[],int,int,int,int,double,double,double))
        self.a.fill_2d(&mut self.g, x, z, x_size, z_size, 1.121, 1.121, 0.5);
        self.b.fill_2d(&mut self.h, x, z, x_size, z_size, 200.0, 200.0, 0.5);

        self.d = vec![0.0; len];
        self.e = vec![0.0; len];
        self.f = vec![0.0; len];
        self.m.fill_3d(&mut self.d, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8/80.0, d10/160.0, d8/80.0);
        self.k.fill_3d(&mut self.e, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8, d10, d8);
        self.l.fill_3d(&mut self.f, x as f64, y as f64, z as f64, x_size, y_size, z_size, d8, d10, d8);

        let mut idx14 = 0usize;
        let mut idx15 = 0usize;
        let step16 = 16 / x_size; // integer division as in bytecode
        for xi in 0..x_size {
            let i18 = xi * step16 + step16 / 2;
            for zi in 0..z_size {
                let i20 = zi * step16 + step16 / 2;
                let biome_idx = (i18 * 16 + i20) as usize;
                let temp = temps.get(biome_idx).copied().unwrap_or(0.5);
                let hum = humidities.get(biome_idx).copied().unwrap_or(0.5);
                let d23 = hum * temp;
                let mut d25 = 1.0 - d23;
                d25 = d25 * d25;
                d25 = d25 * d25;
                d25 = 1.0 - d25;
                let mut d27 = (self.g[idx15] + 256.0) / 512.0;
                d27 *= d25;
                if d27 > 1.0 { d27 = 1.0; }
                let mut d29 = self.h[idx15] / 8000.0;
                if d29 < 0.0 { d29 = -d29 * 0.3; }
                d29 = d29 * 3.0 - 2.0;
                if d29 < 0.0 {
                    d29 /= 2.0;
                    if d29 < -1.0 { d29 = -1.0; }
                    d29 /= 1.4;
                    d29 /= 2.0;
                    d27 = 0.0;
                } else {
                    if d29 > 1.0 { d29 = 1.0; }
                    d29 /= 8.0;
                }
                if d27 < 0.0 { d27 = 0.0; }
                d27 += 0.5;
                d29 = d29 * (y_size as f64) / 16.0;
                let d31 = (y_size as f64) / 2.0 + d29 * 4.0;
                idx15 += 1;
                for yi in 0..y_size {
                    let mut d36 = ((yi as f64) - d31) * 12.0 / d27;
                    if d36 < 0.0 { d36 *= 4.0; }
                    let d38 = self.e[idx14] / 512.0;
                    let d40 = self.f[idx14] / 512.0;
                    let d42 = (self.d[idx14] / 10.0 + 1.0) / 2.0;
                    let mut val = if d42 < 0.0 { d38 }
                        else if d42 > 1.0 { d40 }
                        else { d38 + (d40 - d38) * d42 };
                    val -= d36;
                    if yi > y_size - 4 {
                        let d44 = (((yi - (y_size - 4)) as f32) / 3.0f32) as f64;
                        val = val * (1.0 - d44) + -10.0 * d44;
                    }
                    out[idx14] = val;
                    idx14 += 1;
                }
            }
        }
        out
    }

    /// Mapped from yf.a(int cx,int cz, byte[] blocks, kd[] biomes, double[] temps) shape pass.
    /// NOTE: uses stone(1)/water(9) constants; biome/temps not used in this pass per bytecode.
    /// Not fully parity-validated (depends on density which has small 2D-perlin drift).
    pub fn generate_shape(&mut self, cx: i32, cz: i32, temps: &[f64], hums: &[f64]) -> Vec<u8> {
        let mut blocks = vec![0u8; 16*128*16];
        let q = self.generate_density(cx * 4, 0, cz * 4, 5, 17, 5, temps, hums);
        let mut _i11 = 0usize;
        for ix in 0..4 {
            for iz in 0..4 {
                for iy in 0..16 {
                    let step_y = 0.125f64;
                    let mut d16 = q[((ix + 0) * 5 + (iz + 0)) * 17 + (iy + 0)];
                    let mut d18 = q[((ix + 0) * 5 + (iz + 1)) * 17 + (iy + 0)];
                    let mut d20 = q[((ix + 1) * 5 + (iz + 0)) * 17 + (iy + 0)];
                    let mut d22 = q[((ix + 1) * 5 + (iz + 1)) * 17 + (iy + 0)];
                    let d24 = (q[((ix + 0) * 5 + (iz + 0)) * 17 + (iy + 1)] - d16) * step_y;
                    let d26 = (q[((ix + 0) * 5 + (iz + 1)) * 17 + (iy + 1)] - d18) * step_y;
                    let d28 = (q[((ix + 1) * 5 + (iz + 0)) * 17 + (iy + 1)] - d20) * step_y;
                    let d30 = (q[((ix + 1) * 5 + (iz + 1)) * 17 + (iy + 1)] - d22) * step_y;
                    for sy in 0..8 {
                        let step_x = 0.25f64;
                        let mut v35 = d16;
                        let mut v37 = d18;
                        let v39 = (d20 - d16) * step_x;
                        let v41 = (d22 - d18) * step_x;
                        for sx in 0..4 {
                            let mut index = ((sx + ix * 4) << 11) | ((iz * 4) << 7) | (iy * 8 + sy);

                            let step_z = 0.25f64;
                            let mut dens = v35;
                            let v50 = (v37 - v35) * step_z;
                            for _sz in 0..4 {
                                let block_id = if dens > 0.0 { 1u8 } else { 9u8 }; // stone else water
                                blocks[index as usize] = block_id;
                                index += 128;
                                dens += v50;
                            }
                            v35 += v39;
                            v37 += v41;
                        }
                        d16 += d24;
                        d18 += d26;
                        d20 += d28;
                        d22 += d30;
                    }
                    _i11 += 1;
                }
            }
        }
        blocks
    }
}
