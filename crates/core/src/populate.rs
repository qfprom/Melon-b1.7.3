use crate::java_random::JavaRandom;

/// Simplified minable generator (inspired by fl/WorldGenMinable, NOT bytecode-faithful).
/// Places `size` blocks of `ore_id` replacing stone (1) in a blob around center.
pub fn generate_minable(blocks: &mut [u8], rand: &mut JavaRandom, ore_id: u8, size: i32, x: i32, y: i32, z: i32) {
    // simplified ellipsoid/blob; real fl uses trig/ellipse path. Marked non-parity.
    let r = ((size as f32).sqrt()) as i32 + 1;
    let mut placed = 0;
    let mut dy = -r;
    while dy <= r && placed < size {
        let mut dx = -r;
        while dx <= r && placed < size {
            let mut dz = -r;
            while dz <= r && placed < size {
                let bx = x + dx;
                let by = y + dy;
                let bz = z + dz;
                if bx >= 0 && bx < 16 && bz >= 0 && bz < 16 && by >= 0 && by < 128 {
                    let idx = ((bz * 16 + bx) * 128 + by) as usize;
                    if blocks[idx] == 1 { // stone only
                        // pseudo-random-ish shape
                        if dx*dx + dy*dy + dz*dz <= r*r {
                            blocks[idx] = ore_id;
                            placed += 1;
                        }
                    }
                }
                dz += 1;
            }
            dx += 1;
        }
        dy += 1;
    }
    let _ = rand; // reserved for future parity
}

/// Populate ores for a chunk (mapped counts/ranges from yf.a(cl,int,int) bytecode; minable shape simplified).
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
