use crate::java_random::JavaRandom;

fn floor_f64(v: f64) -> i32 {
    let i = v as i32;
    if v < (i as f64) { i - 1 } else { i }
}

/// Bytecode-mapped minable (fl / WorldGenMinable), single-chunk bounded.
/// Original uses world.get/set; this clamps to chunk 0..16,0..128,0..16 so cross-chunk placement is lost.
pub fn generate_minable(blocks: &mut [u8], rand: &mut JavaRandom, ore_id: u8, size: i32, x: i32, y: i32, z: i32) -> bool {
    let f = rand.next_f32() * std::f32::consts::PI;
    let x0 = (x as f32 + 8.0 + (f.sin() * (size as f32)) / 8.0) as f64;
    let x1 = (x as f32 + 8.0 - (f.sin() * (size as f32)) / 8.0) as f64;
    let z0 = (z as f32 + 8.0 + (f.cos() * (size as f32)) / 8.0) as f64;
    let z1 = (z as f32 + 8.0 - (f.cos() * (size as f32)) / 8.0) as f64;
    let y0 = (y + rand.next_i32_bound(3) + 2) as f64;
    let y1 = (y + rand.next_i32_bound(3) + 2) as f64;

    let mut i = 0;
    while i <= size {
        let cx = x0 + (x1 - x0) * (i as f64) / (size as f64);
        let cy = y0 + (y1 - y0) * (i as f64) / (size as f64);
        let cz = z0 + (z1 - z0) * (i as f64) / (size as f64);
        let spread = rand.next_f64() * (size as f64) / 16.0;
        let r_xz = (((i as f32) * std::f32::consts::PI / (size as f32)).sin() + 1.0) as f64 * spread + 1.0;
        let r_y = (((i as f32) * std::f32::consts::PI / (size as f32)).sin() + 1.0) as f64 * spread + 1.0;

        let min_x = floor_f64(cx - r_xz / 2.0);
        let min_y = floor_f64(cy - r_y / 2.0);
        let min_z = floor_f64(cz - r_xz / 2.0);
        let max_x = floor_f64(cx + r_xz / 2.0);
        let max_y = floor_f64(cy + r_y / 2.0);
        let max_z = floor_f64(cz + r_xz / 2.0);

        let mut bx = min_x;
        while bx <= max_x {
            let dx = ((bx as f64) + 0.5 - cx) / (r_xz / 2.0);
            if dx * dx < 1.0 {
                let mut by = min_y;
                while by <= max_y {
                    let dy = ((by as f64) + 0.5 - cy) / (r_y / 2.0);
                    if dx * dx + dy * dy < 1.0 {
                        let mut bz = min_z;
                        while bz <= max_z {
                            let dz = ((bz as f64) + 0.5 - cz) / (r_xz / 2.0);
                            if dx * dx + dy * dy + dz * dz < 1.0 {
                                if bx >= 0 && bx < 16 && by >= 0 && by < 128 && bz >= 0 && bz < 16 {
                                    let idx = ((bz * 16 + bx) * 128 + by) as usize;
                                    if blocks[idx] == 1 { // stone only (uu.u)
                                        blocks[idx] = ore_id;
                                    }
                                }
                            }
                            bz += 1;
                        }
                    }
                    by += 1;
                }
            }
            bx += 1;
        }
        i += 1;
    }
    true
}

/// Simplified lake generator (dj/WorldGenLakes), NOT bytecode-faithful.
/// Places a small bounded liquid blob.
pub fn generate_lake(blocks: &mut [u8], rand: &mut JavaRandom, liquid_id: u8, x: i32, y: i32, z: i32) -> bool {
    if y <= 0 || y >= 127 { return false; }
    let rx = 4 + rand.next_i32_bound(3);
    let ry = 2 + rand.next_i32_bound(2);
    let rz = 4 + rand.next_i32_bound(3);
    for dx in -rx..=rx {
        for dy in -ry..=ry {
            for dz in -rz..=rz {
                let bx = x + dx;
                let by = y + dy;
                let bz = z + dz;
                if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
                let dist = (dx*dx) as f64 / ((rx*rx) as f64) + (dy*dy) as f64 / ((ry*ry) as f64) + (dz*dz) as f64 / ((rz*rz) as f64);
                if dist <= 1.0 {
                    let idx = ((bz * 16 + bx) * 128 + by) as usize;
                    let id = blocks[idx];
                    if id == 0 || id == 1 || id == 2 || id == 3 || id == 12 || id == 13 {
                        blocks[idx] = liquid_id;
                    }
                }
            }
        }
    }
    true
}

/// Populate yf-style features in partial bytecode order (simplified).
/// Not parity: missing many features, feature algorithms simplified, single-chunk bounded.
pub fn populate_chunk(blocks: &mut [u8], rand: &mut JavaRandom, base_x: i32, base_z: i32) {
    // water lake (dj, uu.C still water id 9), chance 1/4
    if rand.next_i32_bound(4) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        // local coords only (chunk-bounded)
        if x < 16 && z < 16 { generate_lake(blocks, rand, 9, x, y, z); }
    }
    // lava lake (dj, uu.E still lava id 11), chance 1/8
    if rand.next_i32_bound(8) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y_rand = rand.next_i32_bound(120) + 8;
        let y = rand.next_i32_bound(y_rand);
        let z = rand.next_i32_bound(16) + 8;
        if (y < 64 || rand.next_i32_bound(10) == 0) && x < 16 && z < 16 {
            generate_lake(blocks, rand, 11, x, y, z);
        }
    }
    populate_ores(blocks, rand, base_x, base_z);
}

/// Populate ores for a chunk (mapped counts/ranges from yf.a(cl,int,int) bytecode; minable bytecode-mapped, chunk-bounded).
pub fn populate_ores(blocks: &mut [u8], rand: &mut JavaRandom, base_x: i32, base_z: i32) {
    let _ = (base_x, base_z);
    // dirt: 20 veins, size 32, y in 0..128
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 3, 32, x, y, z); // dirt
    }
    // gravel: 10 veins, size 32, y 0..128
    for _ in 0..10 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 13, 32, x, y, z); // gravel
    }
    // coal: 20 veins, size 16, y 0..128
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 16, 16, x, y, z); // coal ore
    }
    // iron: 20 veins, size 8, y 0..64
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(64);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 15, 8, x, y, z); // iron
    }
    // gold: 2 veins, size 8, y 0..32
    for _ in 0..2 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(32);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 14, 8, x, y, z); // gold
    }
    // redstone: 8 veins, size 7, y 0..16
    for _ in 0..8 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 73, 7, x, y, z); // redstone ore
    }
    // diamond: 1 vein, size 7, y 0..16
    for _ in 0..1 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 56, 7, x, y, z); // diamond
    }
    // lapis: 1 vein, size 6, y = rand(16)+rand(16)
    for _ in 0..1 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16) + rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, rand, 21, 6, x, y, z); // lapis
    }
}
