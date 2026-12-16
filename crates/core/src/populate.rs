use crate::java_random::JavaRandom;

pub trait BlockAccess {
    fn get(&self, x:i32,y:i32,z:i32) -> u8;
    fn set(&mut self, x:i32,y:i32,z:i32, id:u8, meta:u8);
    fn in_bounds(&self, x:i32,y:i32,z:i32) -> bool;
}

pub struct ChunkAccess<'a> {
    pub blocks: &'a mut [u8],
    pub metas: &'a mut [u8],
}
impl<'a> BlockAccess for ChunkAccess<'a> {
    fn in_bounds(&self, x:i32,y:i32,z:i32) -> bool { x>=0&&x<16&&z>=0&&z<16&&y>=0&&y<128 }
    fn get(&self, x:i32,y:i32,z:i32) -> u8 {
        if !self.in_bounds(x,y,z) { return 0; }
        self.blocks[((z*16+x)*128+y) as usize]
    }
    fn set(&mut self, x:i32,y:i32,z:i32, id:u8, meta:u8) {
        if !self.in_bounds(x,y,z) { return; }
        let idx=((z*16+x)*128+y) as usize;
        self.blocks[idx]=id; self.metas[idx]=meta;
    }
}

pub struct WorldAccess<'a> {
    pub world: &'a mut crate::world::World,
}
impl<'a> BlockAccess for WorldAccess<'a> {
    fn in_bounds(&self, x:i32,y:i32,z:i32) -> bool { y>=0&&y<128 }
    fn get(&self, x:i32,y:i32,z:i32) -> u8 { self.world.get_block(x,y,z).unwrap_or(0) }
    fn set(&mut self, x:i32,y:i32,z:i32, id:u8, meta:u8) { self.world.set_block(x,y,z,id,meta); }
}

fn floor_f64(v: f64) -> i32 {
    let i = v as i32;
    if v < (i as f64) { i - 1 } else { i }
}

/// Bytecode-mapped minable (fl / WorldGenMinable), single-chunk bounded.
/// Original uses world.get/set; this clamps to chunk 0..16,0..128,0..16 so cross-chunk placement is lost.
pub fn generate_minable(blocks: &mut [u8], _metas: &mut [u8], rand: &mut JavaRandom, ore_id: u8, size: i32, x: i32, y: i32, z: i32) -> bool {
    // Mapped from fl.a: Java 3.1415927f and Beta MathHelper sin/cos (in.a/in.b).
    let f = rand.next_f32() * 3.1415927f32;
    let x0 = (x as f32 + 8.0 + (crate::math_helper::sin(f) * (size as f32)) / 8.0) as f64;
    let x1 = (x as f32 + 8.0 - (crate::math_helper::sin(f) * (size as f32)) / 8.0) as f64;
    let z0 = (z as f32 + 8.0 + (crate::math_helper::cos(f) * (size as f32)) / 8.0) as f64;
    let z1 = (z as f32 + 8.0 - (crate::math_helper::cos(f) * (size as f32)) / 8.0) as f64;
    let y0 = (y + rand.next_i32_bound(3) + 2) as f64;
    let y1 = (y + rand.next_i32_bound(3) + 2) as f64;

    let mut i = 0;
    while i <= size {
        let cx = x0 + (x1 - x0) * (i as f64) / (size as f64);
        let cy = y0 + (y1 - y0) * (i as f64) / (size as f64);
        let cz = z0 + (z1 - z0) * (i as f64) / (size as f64);
        let spread = rand.next_f64() * (size as f64) / 16.0;
        let r_xz = ((crate::math_helper::sin((i as f32) * 3.1415927f32 / (size as f32)) + 1.0) as f64) * spread + 1.0;
        let r_y = ((crate::math_helper::sin((i as f32) * 3.1415927f32 / (size as f32)) + 1.0) as f64) * spread + 1.0;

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

/// Partially bytecode-mapped lake generator (dj/WorldGenLakes).
/// Mask build follows dj ellipsoid-blob structure (16x16x8), but edge/material validation and
/// full placement rules are simplified (NOT parity). Single-chunk bounded.
pub fn generate_lake(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, liquid_id: u8, x: i32, mut y: i32, z: i32) -> bool {
    let mut x = x - 8;
    let mut z = z - 8;
    // dj adjusts y down while in air (approx local check)
    while y > 0 && x >= 0 && x < 16 && z >= 0 && z < 16 && blocks[((z*16+x)*128 + y as i32) as usize] == 0 { y -= 1; }
    y -= 4;
    if y <= 4 || y >= 120 { return false; }
    let mut mask = [false; 2048];
    let blobs = rand.next_i32_bound(4) + 4;
    let mut i = 0;
    while i < blobs {
        let rx = rand.next_f64() * 6.0 + 3.0;
        let ry = rand.next_f64() * 4.0 + 2.0;
        let rz = rand.next_f64() * 6.0 + 3.0;
        let cx = rand.next_f64() * (16.0 - rx - 2.0) + 1.0 + rx / 2.0;
        let cy = rand.next_f64() * (8.0 - ry - 4.0) + 2.0 + ry / 2.0;
        let cz = rand.next_f64() * (16.0 - rz - 2.0) + 1.0 + rz / 2.0;
        let mut px = 1;
        while px < 15 {
            let mut pz = 1;
            while pz < 15 {
                let mut py = 1;
                while py < 7 {
                    let dx = ((px as f64) - cx) / (rx / 2.0);
                    let dy = ((py as f64) - cy) / (ry / 2.0);
                    let dz = ((pz as f64) - cz) / (rz / 2.0);
                    let d = dx*dx + dy*dy + dz*dz;
                    if d < 1.0 {
                        mask[(px * 16 + pz) * 8 + py] = true;
                    }
                    py += 1;
                }
                pz += 1;
            }
            px += 1;
        }
        i += 1;
    }

    // Edge validation (bytecode-mapped structure, chunk-bounded approximation).
    // If an unmasked cell is adjacent to mask: reject when top part touches liquid; reject when lower part
    // is non-solid/non-liquid mismatch. Original checks material via world; we approximate by IDs.
    let is_liquid = |id: u8| id == 8 || id == 9 || id == 10 || id == 11;
    for px in 0..16i32 {
        for pz in 0..16i32 {
            for py in 0..8i32 {
                let m = mask[((px * 16 + pz) * 8 + py) as usize];
                if m { continue; }
                let adj = (px < 15 && mask[(((px + 1) * 16 + pz) * 8 + py) as usize])
                    || (px > 0 && mask[(((px - 1) * 16 + pz) * 8 + py) as usize])
                    || (pz < 15 && mask[((px * 16 + (pz + 1)) * 8 + py) as usize])
                    || (pz > 0 && mask[((px * 16 + (pz - 1)) * 8 + py) as usize])
                    || (py < 7 && mask[((px * 16 + pz) * 8 + (py + 1)) as usize])
                    || (py > 0 && mask[((px * 16 + pz) * 8 + (py - 1)) as usize]);
                if !adj { continue; }
                let bx = x + px;
                let by = y + py;
                let bz = z + pz;
                if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
                let id = blocks[((bz * 16 + bx) * 128 + by) as usize];
                if py >= 4 && is_liquid(id) { return false; }
                if py < 4 && !is_solid_like_for_lake(id) && id != liquid_id { return false; }
            }
        }
    }

    // Placement mapped from dj: y>=4 => air, else liquid.
    for px in 0..16usize {
        for pz in 0..16usize {
            for py in 0..8usize {
                if !mask[(px * 16 + pz) * 8 + py] { continue; }
                let bx = x + px as i32;
                let by = y + py as i32;
                let bz = z + pz as i32;
                if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
                let idx = ((bz * 16 + bx) * 128 + by) as usize;
                blocks[idx] = if py >= 4 { 0 } else { liquid_id }; metas[idx] = 0;
            }
        }
    }
    // Grass conversion mapped from dj.
    for px in 0..16usize {
        for pz in 0..16usize {
            for py in 4..8usize {
                if !mask[(px * 16 + pz) * 8 + py] { continue; }
                let bx = x + px as i32;
                let by = y + py as i32;
                let bz = z + pz as i32;
                if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
                let below = ((bz * 16 + bx) * 128 + (by - 1)) as usize;
                let above = ((bz * 16 + bx) * 128 + by) as usize;
                if blocks[below] == 3 && blocks[above] == 0 {
                    blocks[below] = 2;
                }
            }
        }
    }
    // Lava border pass (dj tail): if lava material, non-mask cells adjacent to mask become stone when air.
    if liquid_id == 11 {
        for px in 0..16i32 {
            for pz in 0..16i32 {
                for py in 0..8i32 {
                    let m = mask[((px * 16 + pz) * 8 + py) as usize];
                    if m { continue; }
                    let adj = (px < 15 && mask[(((px + 1) * 16 + pz) * 8 + py) as usize])
                        || (px > 0 && mask[(((px - 1) * 16 + pz) * 8 + py) as usize])
                        || (pz < 15 && mask[((px * 16 + (pz + 1)) * 8 + py) as usize])
                        || (pz > 0 && mask[((px * 16 + (pz - 1)) * 8 + py) as usize])
                        || (py < 7 && mask[((px * 16 + pz) * 8 + (py + 1)) as usize])
                        || (py > 0 && mask[((px * 16 + pz) * 8 + (py - 1)) as usize]);
                    if !adj { continue; }
                    let bx = x + px;
                    let by = y + py;
                    let bz = z + pz;
                    if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by < 0 || by >= 128 { continue; }
                    let idx = ((bz * 16 + bx) * 128 + by) as usize;
                    if blocks[idx] == 0 { blocks[idx] = 1; metas[idx] = 0; }
                }
            }
        }
    }
    true
}

/// Bytecode-mapped clay generator (ms/WorldGenClay), chunk-bounded.
/// Original requires water material at origin and replaces sand (uu.F=12) with clay (uu.aX=82).
pub fn generate_clay(blocks: &mut [u8], _metas: &mut [u8], rand: &mut JavaRandom, size: i32, x: i32, y: i32, z: i32) -> bool {
    // original: if material at (x,y,z) != water return false
    let origin = ((z.clamp(0,15) * 16 + x.clamp(0,15)) * 128 + y.clamp(0,127)) as usize;
    let origin_id = blocks[origin];
    if origin_id != 8 && origin_id != 9 { return false; }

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
        let max_x = floor_f64(cx + r_xz / 2.0);
        let min_y = floor_f64(cy - r_y / 2.0);
        let max_y = floor_f64(cy + r_y / 2.0);
        let min_z = floor_f64(cz - r_xz / 2.0);
        let max_z = floor_f64(cz + r_xz / 2.0);
        let mut bx = min_x;
        while bx <= max_x {
            let mut by = min_y;
            while by <= max_y {
                let mut bz = min_z;
                while bz <= max_z {
                    let dx = ((bx as f64) + 0.5 - cx) / (r_xz / 2.0);
                    let dy = ((by as f64) + 0.5 - cy) / (r_y / 2.0);
                    let dz = ((bz as f64) + 0.5 - cz) / (r_xz / 2.0);
                    if dx*dx + dy*dy + dz*dz < 1.0 {
                        if bx >= 0 && bx < 16 && by >= 0 && by < 128 && bz >= 0 && bz < 16 {
                            let idx = ((bz * 16 + bx) * 128 + by) as usize;
                            if blocks[idx] == 12 { // sand only
                                blocks[idx] = 82; // clay
                            }
                        }
                    }
                    bz += 1;
                }
                by += 1;
            }
            bx += 1;
        }
        i += 1;
    }
    true
}

/// Bytecode-mapped flower generator (be/WorldGenFlowers), chunk-bounded approximation.
/// Original: 64 attempts, random offset (+8/-8 xz, +4/-4 y, +8/-8 z), place if air and block can stay.
/// Here: simplified can-stay (air and support block grass/dirt/farmland for flowers; grass/dirt for mushrooms).
pub fn generate_flowers(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, block_id: u8, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..64 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
        let idx = ((bz * 16 + bx) * 128 + by) as usize;
        if blocks[idx] != 0 { continue; }
        let below = blocks[idx - 1];
        let ok = match block_id {
            37 | 38 => below == 2 || below == 3 || below == 60, // flowers
            39 | 40 => below == 2 || below == 3 || below == 1,  // mushrooms (light not modeled)
            _ => below == 2 || below == 3,
        };
        if ok { blocks[idx] = block_id; }
    }
    true
}

/// Bytecode-mapped tall-grass generator (ap/WorldGenTallGrass), chunk-bounded approximation.
/// Original lowers through air/leaves then does 128 attempts placing when canBlockStay.
/// kt (dead bush) generator, chunk-local bytecode-mapped loop shape.
pub fn generate_dead_bush(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, block_id: u8, x: i32, mut y: i32, z: i32) -> bool {
    loop {
        let id = if x>=0&&x<16&&z>=0&&z<16&&y>=0&&y<128 { blocks[((z*16+x)*128+y) as usize] } else { 1 };
        if (id == 0 || id == 18) && y > 0 { y -= 1; continue; }
        break;
    }
    for _ in 0..4 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if bx<0||bx>=16||bz<0||bz>=16||by<0||by>=128 { continue; }
        let idx=((bz*16+bx)*128+by) as usize;
        if blocks[idx] == 0 {
            let below = if by>0 { blocks[((bz*16+bx)*128+(by-1)) as usize] } else { 0 };
            let ok = if block_id == 32 { matches!(below, 2|3|12) } else { matches!(below, 2|3) };
            if ok { blocks[idx]=block_id; metas[idx]=0; }
        }
    }
    true
}

pub fn generate_tall_grass(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, block_id: u8, meta: u8, x: i32, mut y: i32, z: i32) -> bool {
    let _ = meta; // meta not stored in our block array yet
    // descend through air/leaves approximation
    while y > 0 {
        let by = y.clamp(0,127);
        let bx = x.clamp(0,15); let bz = z.clamp(0,15);
        let id = blocks[((bz * 16 + bx) * 128 + by) as usize];
        if id != 0 && id != 18 { break; }
        y -= 1;
    }
    for _ in 0..128 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
        let idx = ((bz * 16 + bx) * 128 + by) as usize;
        if blocks[idx] != 0 { continue; }
        let below = blocks[idx - 1];
        let ok = match block_id {
            31 => below == 2 || below == 3, // tall grass
            32 => below == 12 || below == 3 || below == 2, // dead bush on sand/dirt/grass
            _ => below == 2 || below == 3,
        };
        if ok { blocks[idx] = block_id; metas[idx] = meta; }
    }
    true
}

/// Big tree generator (ih/BigTree) for chunk-local populate.
/// Uses faithful-ish mapped BigTree logic by wrapping the chunk in a temporary World.
pub fn generate_big_tree(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    use crate::world::{World, Chunk, NibbleArray, CHUNK_BLOCK_COUNT};
    let mut world = World::new();
    let mut c = Chunk::new(0,0);
    c.blocks = blocks.to_vec();
    c.data = NibbleArray::new(CHUNK_BLOCK_COUNT);
    // copy metas into nibble array
    for xx in 0..16usize { for zz in 0..16usize { for yy in 0..128usize {
        let idx = (zz*16+xx)*128+yy;
        let m = metas[idx] & 0xF;
        let _ = c.set_block_meta(xx,yy,zz,m);
    }}}
    world.chunks.insert((0,0), c);
    let mut bt = crate::big_tree::BigTree::new();
    let ok = bt.generate(&mut world, rand, x, y, z);
    if let Some(c2) = world.chunks.remove(&(0,0)) {
        blocks.copy_from_slice(&c2.blocks);
        for xx in 0..16usize { for zz in 0..16usize { for yy in 0..128usize {
            let idx = (zz*16+xx)*128+yy;
            metas[idx] = c2.get_block_meta(xx,yy,zz).unwrap_or(0);
        }}}
    }
    ok
}

#[derive(Clone, Copy, Debug)]
enum TreeKind { Normal, Big, ForestK, TaigaPw, TaigaWs }

/// Bytecode-mapped kd.a(Random) tree selection.
/// base(kd): nextInt(10)==0 -> ih else yh
/// yj Rainforest: nextInt(3)==0 -> ih else yh
/// rb Forest: nextInt(5)==0 -> k else nextInt(3)==0 -> ih else yh
/// g Taiga: nextInt(3)==0 -> pw else ws
fn select_tree(rand: &mut JavaRandom, biome: crate::worldgen::BetaBiome) -> TreeKind {
    match biome {
        crate::worldgen::BetaBiome::Rainforest => if rand.next_i32_bound(3) == 0 { TreeKind::Big } else { TreeKind::Normal },
        crate::worldgen::BetaBiome::Forest => {
            if rand.next_i32_bound(5) == 0 { TreeKind::ForestK }
            else if rand.next_i32_bound(3) == 0 { TreeKind::Big }
            else { TreeKind::Normal }
        }
        crate::worldgen::BetaBiome::Taiga => if rand.next_i32_bound(3) == 0 { TreeKind::TaigaPw } else { TreeKind::TaigaWs },
        _ => if rand.next_i32_bound(10) == 0 { TreeKind::Big } else { TreeKind::Normal },
    }
}

/// Taiga tree pw (bytecode-structured approximation, meta 1 spruce).
fn generate_spruce_pw_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let h = rand.next_i32_bound(5) + 7;
    let j = h - rand.next_i32_bound(2) - 3;
    let k = h - j;
    let max_r = 1 + rand.next_i32_bound(k + 1);
    if y < 1 || y + h + 1 > 128 { return false; }
    let below = world.get_block(x,y-1,z).unwrap_or(0);
    if below != 2 && below != 3 { return false; }
    // minimal space check (approx)
    for yy in y..=(y+h+1) {
        let r = if (yy - y) < j { 0 } else { max_r };
        for xx in (x-r)..=(x+r) { for zz in (z-r)..=(z+r) {
            if yy<0||yy>=128 { return false; }
            let id = world.get_block(xx,yy,zz).unwrap_or(1);
            if id!=0 && id!=18 { return false; }
        }}
    }
    world.set_block(x,y-1,z,3,0);
    let mut r:i32 = 0;
    let mut yy = y + h;
    while yy >= y + j {
        for xx in (x-r)..=(x+r) { for zz in (z-r)..=(z+r) {
            let dx=(xx-x).abs(); let dz=(zz-z).abs();
            if dx==r && dz==r && r>0 { continue; }
            let id = world.get_block(xx,yy,zz).unwrap_or(1);
            if id==0 || id==18 { world.set_block(xx,yy,zz,18,1); }
        }}
        if r >= 1 && yy == y + j + 1 { r -= 1; }
        else if r < max_r { r += 1; }
        yy -= 1;
    }
    for i in 0..(h-1) { let y2=y+i; let id=world.get_block(x,y2,z).unwrap_or(1); if id==0||id==18 { world.set_block(x,y2,z,17,1); } }
    true
}

/// Taiga tree ws (bytecode-structured approximation, meta 1 spruce).
fn generate_spruce_ws_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let h = rand.next_i32_bound(4) + 6;
    let j = 1 + rand.next_i32_bound(2);
    let k = h - j;
    let lmax = 2 + rand.next_i32_bound(2);
    if y < 1 || y + h + 1 > 128 { return false; }
    let below = world.get_block(x,y-1,z).unwrap_or(0);
    if below != 2 && below != 3 { return false; }
    world.set_block(x,y-1,z,3,0);
    let mut r:i32 = rand.next_i32_bound(2);
    let mut radius_at_top = 1i32;
    let mut flag = 0i32;
    for pass in 0..=k {
        let yy = y + h - pass;
        for xx in (x-r)..=(x+r) { for zz in (z-r)..=(z+r) {
            let dx=(xx-x).abs(); let dz=(zz-z).abs();
            if dx==r && dz==r && r>0 { continue; }
            let id = world.get_block(xx,yy,zz).unwrap_or(1);
            if id==0 || id==18 { world.set_block(xx,yy,zz,18,1); }
        }}
        if r >= radius_at_top { r = flag; flag = 1; radius_at_top += 1; if radius_at_top > lmax { radius_at_top = lmax; } }
        else { r += 1; }
    }
    let _top_trim = rand.next_i32_bound(3);
    for i in 0..(h - _top_trim) { let y2=y+i; let id=world.get_block(x,y2,z).unwrap_or(1); if id==0||id==18 { world.set_block(x,y2,z,17,1); } }
    true
}

/// World-aware birch-like tree (k) - bytecode-mapped shape close to yh, uses meta 2 (birch).
fn generate_birch_tree_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let h = rand.next_i32_bound(3) + 5; // k: nextInt(3)+5
    if y < 1 || y + h + 1 > 128 { return false; }
    let below = world.get_block(x, y-1, z).unwrap_or(0);
    if below != 2 && below != 3 { return false; }
    // space check (same structure as yh/k)
    for yy in y..=(y+1+h) {
        let mut r = 1i32;
        if yy == y { r = 0; }
        if yy >= y + 1 + h - 2 { r = 2; }
        for xx in (x-r)..=(x+r) { for zz in (z-r)..=(z+r) {
            if yy < 0 || yy >= 128 { return false; }
            let id = world.get_block(xx,yy,zz).unwrap_or(1);
            if id != 0 && id != 18 { return false; }
        }}
    }
    world.set_block(x, y-1, z, 3, 0);
    // leaves
    let y0 = y + h - 3;
    let y1 = y + h;
    for ly in y0..=y1 {
        let top_off = ly - (y + h);
        let r = 1 - top_off / 2;
        for xx in (x-r)..=(x+r) {
            let dx = xx - x;
            for zz in (z-r)..=(z+r) {
                let dz = zz - z;
                if dx.abs() == r && dz.abs() == r && (rand.next_i32_bound(2) == 0 || top_off == 0) { continue; }
                let id = world.get_block(xx,ly,zz).unwrap_or(1);
                if id == 0 || id == 18 { world.set_block(xx,ly,zz,18,2); }
            }
        }
    }
    // trunk
    for i in 0..h {
        let yy = y + i;
        let id = world.get_block(x,yy,z).unwrap_or(1);
        if id == 0 || id == 18 { world.set_block(x,yy,z,17,2); }
    }
    true
}

/// World-aware normal tree generator (yh), writes via world coords (cross-chunk).
pub fn generate_tree_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let h = rand.next_i32_bound(3) + 4;
    if y < 1 || y + h + 1 > 128 { return false; }
    for yy in y..=(y + 1 + h) {
        let radius: i32 = if yy == y { 0 } else if yy >= y + 1 + h - 2 { 2 } else { 1 };
        for xx in (x - radius)..=(x + radius) {
            for zz in (z - radius)..=(z + radius) {
                if yy < 0 || yy >= 128 { return false; }
                if let Some(id) = world.get_block(xx,yy,zz) {
                    if id != 0 && id != 18 { return false; }
                }
            }
        }
    }
    let below = world.get_block(x,y-1,z).unwrap_or(0);
    if below != 2 && below != 3 { return false; }
    if y >= 128 - h - 1 { return false; }
    world.set_block(x,y-1,z,3,0);
    let mut ly = y - 3 + h;
    while ly <= y + h {
        let dy = ly - (y + h);
        let radius = 1 - dy / 2;
        let mut lx = x - radius;
        while lx <= x + radius {
            let dx = lx - x;
            let mut lz = z - radius;
            while lz <= z + radius {
                let dz = lz - z;
                if (dx.abs() != radius || dz.abs() != radius || (rand.next_i32_bound(2) != 0 && dy != 0)) && ly >= 0 && ly < 128 {
                    let id = world.get_block(lx,ly,lz).unwrap_or(1);
                    if id == 0 || id == 18 { world.set_block(lx,ly,lz,18,0); }
                }
                lz += 1;
            }
            lx += 1;
        }
        ly += 1;
    }
    for ty in y..(y+h) {
        let id = world.get_block(x,ty,z).unwrap_or(1);
        if id == 0 || id == 18 { world.set_block(x,ty,z,17,0); }
    }
    true
}

/// Bytecode-mapped normal tree generator (yh/WorldGenTrees), chunk-bounded.
/// Places oak log (17) and leaves (18, meta 0). Shape follows yh checks/loops; cross-chunk edits ignored.
pub fn generate_tree(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let h = rand.next_i32_bound(3) + 4;
    if y < 1 || y + h + 1 > 128 { return false; }
    // space check
    for yy in y..=(y + 1 + h) {
        let radius: i32 = if yy == y { 0 } else if yy >= y + 1 + h - 2 { 2 } else { 1 };
        for xx in (x - radius)..=(x + radius) {
            for zz in (z - radius)..=(z + radius) {
                if yy < 0 || yy >= 128 { return false; }
                if xx < 0 || xx >= 16 || zz < 0 || zz >= 16 { continue; } // chunk-bounded: skip out-of-chunk
                let id = blocks[((zz*16+xx)*128+yy) as usize];
                if id != 0 && id != 18 { return false; }
            }
        }
    }
    // soil check
    if y <= 0 { return false; }
    let below = blocks[((z.clamp(0,15)*16+x.clamp(0,15))*128 + (y-1)) as usize];
    if below != 2 && below != 3 { return false; }
    if y >= 128 - h - 1 { return false; }
    // set dirt under trunk
    let under_idx = ((z.clamp(0,15)*16+x.clamp(0,15))*128 + (y-1)) as usize;
    blocks[under_idx] = 3; metas[under_idx] = 0;

    // leaves
    let mut ly = y - 3 + h;
    while ly <= y + h {
        let dy = ly - (y + h);
        let radius = 1 - dy / 2;
        let mut lx = x - radius;
        while lx <= x + radius {
            let dx = lx - x;
            let mut lz = z - radius;
            while lz <= z + radius {
                let dz = lz - z;
                if (dx.abs() != radius || dz.abs() != radius || (rand.next_i32_bound(2) != 0 && dy != 0))
                    && lx >= 0 && lx < 16 && lz >= 0 && lz < 16 && ly >= 0 && ly < 128 {
                    let idx = ((lz*16+lx)*128+ly) as usize;
                    // uu.o[id] means opaque? original places leaves only where not opaque.
                    if blocks[idx] == 0 || blocks[idx] == 18 {
                        blocks[idx] = 18; metas[idx] = 0;
                    }
                }
                lz += 1;
            }
            lx += 1;
        }
        ly += 1;
    }
    // trunk
    for ty in y..(y+h) {
        if x < 0 || x >= 16 || z < 0 || z >= 16 || ty < 0 || ty >= 128 { continue; }
        let idx = ((z*16+x)*128+ty) as usize;
        let id = blocks[idx];
        if id == 0 || id == 18 {
            blocks[idx] = 17; metas[idx] = 0;
        }
    }
    true
}

/// Bytecode-mapped reeds generator (ir/WorldGenReed), chunk-bounded approximation.
/// Places sugar cane (uu.aY=83) adjacent to water material.
pub fn generate_reeds(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..20 {
        let bx = x + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let by = y;
        let bz = z + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        if bx <= 0 || bx >= 15 || bz <= 0 || bz >= 15 || by <= 0 || by >= 126 { continue; }
        let idx = ((bz*16+bx)*128+by) as usize;
        if blocks[idx] != 0 { continue; }
        // adjacent to water (8/9) at y-1 per bytecode
        let has_water =
            is_water(blocks, bx-1, by-1, bz) || is_water(blocks, bx+1, by-1, bz) ||
            is_water(blocks, bx, by-1, bz-1) || is_water(blocks, bx, by-1, bz+1);
        if !has_water { continue; }
        let bound = rand.next_i32_bound(3) + 1;
        let h = 2 + rand.next_i32_bound(bound);
        for dy in 0..h {
            let yy = by + dy;
            if yy >= 128 { break; }
            let i2 = ((bz*16+bx)*128+yy) as usize;
            // uu.aY.g(...) can-stay check approximated: air and (above water-adjacent base / reed below)
            if blocks[i2] == 0 {
                blocks[i2] = 83; metas[i2] = 0;
            }
        }
    }
    true
}

fn is_water(blocks: &[u8], x:i32,y:i32,z:i32) -> bool {
    if x < 0 || x >= 16 || z < 0 || z >= 16 || y < 0 || y >= 128 { return false; }
    let id = blocks[((z*16+x)*128+y) as usize];
    id == 8 || id == 9
}

/// wx/WorldGenPumpkin: 64 attempts, place pumpkin (86) with random meta 0..3 when air, below is grass, and canPlace.
pub fn generate_pumpkin(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..64 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { continue; }
        let idx = ((bz*16+bx)*128+by) as usize;
        if blocks[idx] != 0 { continue; }
        let below = blocks[idx-1];
        if below != 2 { continue; } // grass
        // uu.bb.a(fd,x,y,z) canPlace simplified as: solid ground + air
        blocks[idx] = 86;
        metas[idx] = (rand.next_i32_bound(4) & 3) as u8;
    }
    true
}

/// fx/WorldGenCactus: 10 attempts, stack 1..(1+rand(rand(3)+1)) if cactus canStay.
pub fn generate_cactus(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..10 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 126 { continue; }
        if blocks[((bz*16+bx)*128+by) as usize] != 0 { continue; }
        let bound = rand.next_i32_bound(3) + 1;
        let h = 1 + rand.next_i32_bound(bound);
        for dy in 0..h {
            let yy = by + dy;
            if yy <= 0 || yy >= 127 { break; }
            // simplified canStay: air, above sand/cactus, no adjacent solids
            let idx = ((bz*16+bx)*128+yy) as usize;
            if blocks[idx] != 0 { break; }
            let below = blocks[idx-1];
            if below != 12 && below != 81 { break; }
            if bx > 0 && blocks[(((bz)*16+(bx-1))*128+yy) as usize] != 0 { break; }
            if bx < 15 && blocks[(((bz)*16+(bx+1))*128+yy) as usize] != 0 { break; }
            if bz > 0 && blocks[(((bz-1)*16+bx)*128+yy) as usize] != 0 { break; }
            if bz < 15 && blocks[(((bz+1)*16+bx)*128+yy) as usize] != 0 { break; }
            blocks[idx] = 81; metas[idx] = 0;
        }
    }
    true
}

/// xo/WorldGenLiquids: places a flowing liquid source when surrounded by stone in exact pattern.
pub fn generate_liquid(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, liquid_id: u8, x: i32, y: i32, z: i32) -> bool {
    // xo.a bytecode-mapped (chunk-bounded): stone above/below, 3 stone + 1 air horizontal neighbors.
    if x <= 0 || x >= 15 || z <= 0 || z >= 15 || y <= 0 || y >= 127 { return true; }
    let id = |bx:i32,by:i32,bz:i32| -> u8 { blocks[((bz*16+bx)*128+by) as usize] };
    if id(x,y+1,z) != 1 { return true; } // stone above
    if id(x,y-1,z) != 1 { return true; } // stone below
    let mut stone_neighbors = 0;
    if id(x-1,y,z) == 1 { stone_neighbors += 1; }
    if id(x+1,y,z) == 1 { stone_neighbors += 1; }
    if id(x,y,z-1) == 1 { stone_neighbors += 1; }
    if id(x,y,z+1) == 1 { stone_neighbors += 1; }
    let mut air_neighbors = 0;
    if id(x-1,y,z) == 0 { air_neighbors += 1; }
    if id(x+1,y,z) == 0 { air_neighbors += 1; }
    if id(x,y,z-1) == 0 { air_neighbors += 1; }
    if id(x,y,z+1) == 0 { air_neighbors += 1; }
    if stone_neighbors == 3 && air_neighbors == 1 {
        let idx = ((z*16+x)*128+y) as usize;
        blocks[idx] = liquid_id; metas[idx] = 0;
        // Java xo.a: fd.a=true; uu.m[liquid].a(fd,x,y,z,rand); fd.a=false
        // TODO: map om.a for chunk-bounded path (must consume matching rand when triggered)
        let _ = rand;
    }
    true
}

/// Simplified dungeon generator (er/WorldGenDungeons), NOT bytecode-faithful.
/// Has er-like size selection and exposure-count gate (approx), places cobble/mossy room.
/// Spawners/chests/loot not implemented. Chunk-bounded.
pub fn generate_dungeon(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    let size_x = rand.next_i32_bound(2) + 2;
    let size_z = rand.next_i32_bound(2) + 2;
    // Approximate er validity scan: count floor-level wall openings to air.
    let mut openings = 0;
    let mut dx = -size_x - 1;
    while dx <= size_x + 1 {
        let mut dy = -1;
        while dy <= 4 + 1 {
            let mut dz = -size_z - 1;
            while dz <= size_z + 1 {
                let bx = x + dx; let by = y + dy; let bz = z + dz;
                if bx < 0 || bx >= 16 || bz < 0 || bz >= 16 || by <= 0 || by >= 127 { return false; }
                let id = blocks[((bz * 16 + bx) * 128 + by) as usize];
                let solid = id != 0 && id != 8 && id != 9 && id != 10 && id != 11;
                if (dy == -1 || dy == 4 + 1) && !solid { return false; }
                if (dx == -size_x - 1 || dx == size_x + 1 || dz == -size_z - 1 || dz == size_z + 1)
                    && dy == 0 && id == 0 && blocks[((bz * 16 + bx) * 128 + (by + 1)) as usize] == 0 {
                    openings += 1;
                }
                dz += 1;
            }
            dy += 1;
        }
        dx += 1;
    }
    if openings < 1 || openings > 5 { return false; }

    for dx in (-size_x - 1)..=(size_x + 1) {
        for dy in -1..=4 {
            for dz in (-size_z - 1)..=(size_z + 1) {
                let bx = x + dx; let by = y + dy; let bz = z + dz;
                let idx = ((bz * 16 + bx) * 128 + by) as usize;
                let is_wall = dx == -size_x - 1 || dx == size_x + 1 || dz == -size_z - 1 || dz == size_z + 1;
                if dy == -1 {
                    blocks[idx] = if rand.next_i32_bound(4) == 0 { 48 } else { 4 }; metas[idx] = 0;
                } else if dy == 4 {
                    blocks[idx] = if is_wall { 4 } else { 0 }; metas[idx] = 0;
                } else if is_wall {
                    if blocks[idx] == 0 { /* keep opening */ } else { blocks[idx] = 4; metas[idx] = 0; }
                } else {
                    blocks[idx] = 0; metas[idx] = 0;
                }
            }
        }
    }
    true
}

/// Populate yf-style features in partial bytecode order (simplified).
/// Not parity: missing many features, feature algorithms simplified, single-chunk bounded.
/// World-aware populate (partial): trees can cross chunk borders. Other features remain chunk-local.

pub fn generate_reeds_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..20 {
        let bx = x + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let by = y;
        let bz = z + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        if by <= 0 || by >= 126 { continue; }
        if world.get_block(bx,by,bz).unwrap_or(1) != 0 { continue; }
        let has_water = matches!(world.get_block(bx-1,by-1,bz), Some(8|9)) || matches!(world.get_block(bx+1,by-1,bz), Some(8|9)) || matches!(world.get_block(bx,by-1,bz-1), Some(8|9)) || matches!(world.get_block(bx,by-1,bz+1), Some(8|9));
        if !has_water { continue; }
        let r = rand.next_i32_bound(3) + 1; let h = 2 + rand.next_i32_bound(r);
        for dy in 0..h { let yy=by+dy; if yy>=128 {break;} if world.get_block(bx,yy,bz).unwrap_or(1)==0 { world.set_block(bx,yy,bz,83,0);} }
    }
    true
}
pub fn generate_pumpkin_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..64 {
        let bx=x+rand.next_i32_bound(8)-rand.next_i32_bound(8);
        let by=y+rand.next_i32_bound(4)-rand.next_i32_bound(4);
        let bz=z+rand.next_i32_bound(8)-rand.next_i32_bound(8);
        if by<=0||by>=127 { continue; }
        if world.get_block(bx,by,bz).unwrap_or(1)!=0 { continue; }
        if world.get_block(bx,by-1,bz).unwrap_or(0)!=2 { continue; }
        world.set_block(bx,by,bz,86,(rand.next_i32_bound(4)&3) as u8);
    }
    true
}
pub fn generate_cactus_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..10 {
        let bx=x+rand.next_i32_bound(8)-rand.next_i32_bound(8);
        let by=y+rand.next_i32_bound(4)-rand.next_i32_bound(4);
        let bz=z+rand.next_i32_bound(8)-rand.next_i32_bound(8);
        if by<=0||by>=126 { continue; }
        if world.get_block(bx,by,bz).unwrap_or(1)!=0 { continue; }
        let r = rand.next_i32_bound(3)+1; let h = 1 + rand.next_i32_bound(r);
        for dy in 0..h {
            let yy=by+dy; if yy<=0||yy>=127 { break; }
            let below=world.get_block(bx,yy-1,bz).unwrap_or(0);
            if below!=12 && below!=81 { break; }
            if world.get_block(bx-1,yy,bz).unwrap_or(0)!=0 { break; }
            if world.get_block(bx+1,yy,bz).unwrap_or(0)!=0 { break; }
            if world.get_block(bx,yy,bz-1).unwrap_or(0)!=0 { break; }
            if world.get_block(bx,yy,bz+1).unwrap_or(0)!=0 { break; }
            world.set_block(bx,yy,bz,81,0);
        }
    }
    true
}
pub fn generate_liquid_world(world: &mut crate::world::World, rand: &mut JavaRandom, liquid_id: u8, x: i32, y: i32, z: i32) -> bool {
    // xo.a bytecode: requires stone above and below; counts stone/air horizontal neighbors.
    // if stone==3 and air==1: place liquid and trigger block update (fluid tick not simulated here).
    if y<=0||y>=127 { return true; }
    if world.get_block(x,y+1,z).unwrap_or(0) != 1 { return true; }
    if world.get_block(x,y-1,z).unwrap_or(0) != 1 { return true; }
    let mut stone_neighbors=0; let mut air_neighbors=0;
    for (dx,dz) in [(-1,0),(1,0),(0,-1),(0,1)] {
        let id=world.get_block(x+dx,y,z+dz).unwrap_or(0);
        if id==1 { stone_neighbors+=1; }
        if id==0 { air_neighbors+=1; }
    }
    if stone_neighbors==3 && air_neighbors==1 {
        world.set_block(x,y,z,liquid_id,0);
        // Java xo.a: fd.a=true; uu.m[liquid].a(fd,x,y,z,rand); fd.a=false
        liquid_update(world, rand, liquid_id, x, y, z);
    }
    true
}

fn liquid_material(id: u8) -> u8 {
    match id { 8|9 => 1, 10|11 => 2, _ => 0 } // 1=water,2=lava
}

fn is_liquid(id: u8) -> bool { matches!(id, 8|9|10|11) }

fn liquid_level_h(world: &crate::world::World, liquid_id: u8, x:i32,y:i32,z:i32) -> i32 {
    let id = world.get_block(x,y,z).unwrap_or(0);
    if liquid_material(id) != liquid_material(liquid_id) { return -1; }
    world.get_block_meta(x,y,z).unwrap_or(0) as i32
}

fn blocks_liquid_flow(world: &crate::world::World, x:i32,y:i32,z:i32) -> bool {
    let id = world.get_block(x,y,z).unwrap_or(0);
    if id == 0 { return false; }
    // doors/signs/reeds etc block in special ways in Java; approximate: any non-air, non-liquid solid-ish block blocks
    // Java m(): material blocks movement and material != lava/material? (m checks ln.a() etc). Keep simple.
    if is_liquid(id) { return false; }
    // leaves/flowers/torches etc should not block like stone in some cases, but keep conservative
    matches!(id, 1|2|3|4|5|7|12|13|14|15|16|17|18|19|20|21|22|23|24|25|35|41|42|43|44|45|46|47|48|49|52|54|55|56|57|58|60|61|62|63|64|65|66|67|68|71|72|73|74|75|77|78|79|80|81|82|83|84|85|86|87|88|89|91)
}

fn liquid_can_spread_to(world: &crate::world::World, x:i32,y:i32,z:i32) -> bool {
    let id = world.get_block(x,y,z).unwrap_or(0);
    if id == 0 { return true; }
    if is_liquid(id) { return false; }
    // Java l() returns false for blocking materials; simplified
    !blocks_liquid_flow(world,x,y,z)
}

fn liquid_update(world: &mut crate::world::World, rand: &mut JavaRandom, liquid_id: u8, x: i32, y: i32, z: i32) {
    // Mapped from om.a bytecode (partial but rand-faithful for known branch).
    let i6 = liquid_level_h(world, liquid_id, x, y, z);
    let mut i7 = 1;
    let is_lava = liquid_material(liquid_id) == 2;
    if is_lava {
        // overworld => hell flag false => i7 = 2
        i7 = 2;
    }
    let mut i8 = 1i32;
    if i6 > 0 {
        let mut i9 = -100i32;
        // f() calls in 4 dirs; f() also increments a when neighbor level==0
        // We approximate a by counting adjacent source-level same-liquid blocks.
        let mut a_count = 0i32;
        for (dx,dz) in [(-1,0),(1,0),(0,-1),(0,1)] {
            let nh = liquid_level_h(world, liquid_id, x+dx, y, z+dz);
            let mut nv = nh;
            if nv < 0 { /* keep */ }
            else {
                if nv == 0 { a_count += 1; }
                if nv >= 8 { nv = 0; }
            }
            if i9 < 0 || (nv >= 0 && nv < i9) { i9 = nv; }
        }
        let mut i10 = i9 + i7;
        if i10 >= 8 || i9 < 0 { i10 = -1; }
        let up_h = liquid_level_h(world, liquid_id, x, y+1, z);
        if up_h >= 0 {
            let up = up_h;
            let up_val = if up >= 8 { up } else { up + 8 };
            if i10 < 0 || up_val < i10 { i10 = up_val; }
        }
        // water special cases when a_count >=2 (partial)
        if !is_lava && a_count >= 2 {
            let below = world.get_block(x,y-1,z).unwrap_or(0);
            if blocks_liquid_flow(world, x, y-1, z) {
                i10 = 0;
            } else if liquid_material(below) == liquid_material(liquid_id) {
                // metadata not modeled; assume source
                i10 = 0;
            }
        }
        // lava rand branch (mapped): only rand consumption in om.a
        if is_lava && i6 < 8 && i10 >= 0 && i10 < 8 && i10 > i6 && rand.next_i32_bound(4) != 0 {
            i10 = i6;
            i8 = 0;
        }
        if i10 != i6 {
            if i10 < 0 {
                world.set_block(x,y,z,0,0);
            } else {
                // metadata/flow level not modeled; avoid wrong block mutations.
            }
        } else if i8 != 0 {
            // j() spread/update not implemented yet
        }
    } else {
        // i6 <= 0: call j() (spread). No rand in om.a itself.
        // minimal: try to spread down/sides when air
        let _ = (world, liquid_id, i7);
    }
}

pub fn generate_minable_world(world: &mut crate::world::World, rand: &mut JavaRandom, ore_id: u8, size: i32, x: i32, y: i32, z: i32) -> bool {
    // Mapped from fl.a (bytecode): uses Java 3.1415927f and Beta MathHelper sin/cos (in.a/in.b).
    let f = rand.next_f32() * 3.1415927f32;
    let x0 = (x as f32 + 8.0 + (crate::math_helper::sin(f) * (size as f32)) / 8.0) as f64;
    let x1 = (x as f32 + 8.0 - (crate::math_helper::sin(f) * (size as f32)) / 8.0) as f64;
    let z0 = (z as f32 + 8.0 + (crate::math_helper::cos(f) * (size as f32)) / 8.0) as f64;
    let z1 = (z as f32 + 8.0 - (crate::math_helper::cos(f) * (size as f32)) / 8.0) as f64;
    let y0 = (y + rand.next_i32_bound(3) + 2) as f64;
    let y1 = (y + rand.next_i32_bound(3) + 2) as f64;
    let mut i = 0;
    while i <= size {
        let cx = x0 + (x1 - x0) * (i as f64) / (size as f64);
        let cy = y0 + (y1 - y0) * (i as f64) / (size as f64);
        let cz = z0 + (z1 - z0) * (i as f64) / (size as f64);
        let spread = rand.next_f64() * (size as f64) / 16.0;
        let r_xz = ((crate::math_helper::sin((i as f32) * 3.1415927f32 / (size as f32)) + 1.0) as f64) * spread + 1.0;
        let r_y = ((crate::math_helper::sin((i as f32) * 3.1415927f32 / (size as f32)) + 1.0) as f64) * spread + 1.0;
        let min_x = floor_f64(cx - r_xz / 2.0);
        let min_y = floor_f64(cy - r_y / 2.0);
        let min_z = floor_f64(cz - r_xz / 2.0);
        let max_x = floor_f64(cx + r_xz / 2.0);
        let max_y = floor_f64(cy + r_y / 2.0);
        let max_z = floor_f64(cz + r_xz / 2.0);
        let mut bx=min_x;
        while bx<=max_x {
            let dx=((bx as f64)+0.5-cx)/(r_xz/2.0);
            if dx*dx < 1.0 {
                let mut by=min_y;
                while by<=max_y {
                    let dy=((by as f64)+0.5-cy)/(r_y/2.0);
                    if dx*dx+dy*dy < 1.0 {
                        let mut bz=min_z;
                        while bz<=max_z {
                            let dz=((bz as f64)+0.5-cz)/(r_xz/2.0);
                            if dx*dx+dy*dy+dz*dz < 1.0 {
                                if world.get_block(bx,by,bz).unwrap_or(0) == 1 { world.set_block(bx,by,bz,ore_id,0); }
                            }
                            bz+=1;
                        }
                    }
                    by+=1;
                }
            }
            bx+=1;
        }
        i+=1;
    }
    true
}
pub fn generate_flowers_world(world: &mut crate::world::World, rand: &mut JavaRandom, block_id: u8, x: i32, y: i32, z: i32) -> bool {
    for _ in 0..64 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if by <= 0 || by >= 127 { continue; }
        if world.get_block(bx,by,bz).unwrap_or(1) != 0 { continue; }
        let below = world.get_block(bx,by-1,bz).unwrap_or(0);
        let below_ok = match block_id { 37|38 => below==2||below==3||below==60, 39|40 => below==2||below==3||below==1, _ => below==2||below==3 };
        let light_ok = match block_id {
            37|38 => world.get_light(bx,by,bz) >= 8 || world.can_see_sky(bx,by,bz), // wb.g
            _ => true, // TODO: mushroom light rule
        };
        if below_ok && light_ok { world.set_block(bx,by,bz,block_id,0); }
    }
    true
}
/// kt (dead bush / plant) generator, bytecode-mapped loop shape.
fn generate_dead_bush_world(world: &mut crate::world::World, rand: &mut JavaRandom, block_id: u8, mut x: i32, mut y: i32, mut z: i32) -> bool {
    // move down through air/leaves
    loop {
        let id = world.get_block(x,y,z).unwrap_or(1);
        if (id == 0 || id == 18) && y > 0 { y -= 1; continue; }
        break;
    }
    for _ in 0..4 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if world.get_block(bx,by,bz).unwrap_or(1) == 0 {
            let below = world.get_block(bx,by-1,bz).unwrap_or(0);
            let ok = if block_id == 32 { matches!(below, 2|3|12) } else { matches!(below, 2|3) };
            if ok { world.set_block(bx,by,bz,block_id,0); }
        }
    }
    true
}

pub fn generate_tall_grass_world(world: &mut crate::world::World, rand: &mut JavaRandom, block_id: u8, meta: u8, x: i32, mut y: i32, z: i32) -> bool {
    while y > 0 { let id = world.get_block(x,y,z).unwrap_or(0); if id != 0 && id != 18 { break; } y -= 1; }
    for _ in 0..128 {
        let bx = x + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        let by = y + rand.next_i32_bound(4) - rand.next_i32_bound(4);
        let bz = z + rand.next_i32_bound(8) - rand.next_i32_bound(8);
        if by <= 0 || by >= 127 { continue; }
        if world.get_block(bx,by,bz).unwrap_or(1) != 0 { continue; }
        let below = world.get_block(bx,by-1,bz).unwrap_or(0);
        let ok = match block_id { 31 => below==2||below==3, 32 => below==12||below==3||below==2, _ => below==2||below==3 };
        if ok { world.set_block(bx,by,bz,block_id,meta); }
    }
    true
}


fn is_liquid_id(id: u8) -> bool { matches!(id, 8|9|10|11) }
fn is_solid_like_for_lake(id: u8) -> bool {
    // Approx of ln.a() for dj border safety check (not full material parity).
    !matches!(id, 0|6|8|9|10|11|18|20|26|27|28|31|32|37|38|39|40|50|51|59|63|64|65|66|71|72|75|76|77|78|83)
}

fn generate_lake_world(world: &mut crate::world::World, rand: &mut JavaRandom, liquid_id: u8, x: i32, mut y: i32, z: i32) -> bool {
    let x0 = x - 8; let z0 = z - 8;
    // dj: move y down while position is air
    while y > 0 && world.get_block(x,y,z).unwrap_or(0) == 0 { y -= 1; }
    y -= 4;
    if y <= 4 || y >= 120 { return false; }
    let mut mask = [false; 2048];
    let blobs = rand.next_i32_bound(4) + 4;
    for _ in 0..blobs {
        let rx = rand.next_f64()*6.0+3.0; let ry = rand.next_f64()*4.0+2.0; let rz = rand.next_f64()*6.0+3.0;
        let cxp = rand.next_f64()*(16.0-rx-2.0)+1.0+rx/2.0;
        let cyp = rand.next_f64()*(8.0-ry-4.0)+2.0+ry/2.0;
        let czp = rand.next_f64()*(16.0-rz-2.0)+1.0+rz/2.0;
        for px in 1..15i32 { for pz in 1..15i32 { for py in 1..7i32 {
            let dx=((px as f64)-cxp)/(rx/2.0); let dy=((py as f64)-cyp)/(ry/2.0); let dz=((pz as f64)-czp)/(rz/2.0);
            if dx*dx+dy*dy+dz*dz < 1.0 { mask[((px*16+pz)*8+py) as usize]=true; }
        }}}
    }
    // dj border safety checks (bytecode-mapped structure, material checks approximated by IDs).
    for px in 0..16i32 { for pz in 0..16i32 { for py in 0..8i32 {
        let m = mask[((px*16+pz)*8+py) as usize];
        let border = !m && (
            (px < 15 && mask[(((px+1)*16+pz)*8+py) as usize]) ||
            (px > 0 && mask[(((px-1)*16+pz)*8+py) as usize]) ||
            (pz < 15 && mask[((px*16+(pz+1))*8+py) as usize]) ||
            (pz > 0 && mask[((px*16+(pz-1))*8+py) as usize]) ||
            (py < 7 && mask[((px*16+pz)*8+(py+1)) as usize]) ||
            (py > 0 && mask[((px*16+pz)*8+(py-1)) as usize])
        );
        if border {
            let wx=x0+px; let wy=y+py; let wz=z0+pz;
            let id = world.get_block(wx,wy,wz).unwrap_or(0);
            if py >= 4 && is_liquid_id(id) { return false; }
            if py < 4 && !is_solid_like_for_lake(id) && id != liquid_id { return false; }
        }
    }}}

    // Place liquid/air (dj: y>=4 -> air, else liquid id a)
    for px in 0..16i32 { for pz in 0..16i32 { for py in 0..8i32 {
        if !mask[((px*16+pz)*8+py) as usize] { continue; }
        let wx=x0+px; let wy=y+py; let wz=z0+pz;
        if wy < 0 || wy >= 128 { continue; }
        world.set_block(wx,wy,wz, if py >= 4 { 0 } else { liquid_id }, 0);
    }}}

    // dj post-pass: if mask true at y>=4 and below is dirt and sky light > 0, convert below to grass.
    for px in 0..16i32 { for pz in 0..16i32 { for py in 4..8i32 {
        if !mask[((px*16+pz)*8+py) as usize] { continue; }
        let wx=x0+px; let wy=y+py; let wz=z0+pz;
        if world.get_block(wx,wy-1,wz).unwrap_or(0) == 3 {
            let cx = if wx >= 0 { wx / 16 } else { (wx - 15) / 16 };
            let cz = if wz >= 0 { wz / 16 } else { (wz - 15) / 16 };
            let lx = (wx - cx*16) as usize;
            let lz = (wz - cz*16) as usize;
            let sky_ok = world.chunks.get(&(cx,cz))
                .and_then(|c| if wy>=0 && wy<128 { c.get_sky_light(lx, wy as usize, lz).ok() } else { None })
                .unwrap_or(15) > 0;
            if sky_ok { world.set_block(wx,wy-1,wz,2,0); }
        }
    }}}

    // dj lava border pass: if liquid is lava material and a non-mask cell is adjacent to mask, air becomes stone.
    if liquid_id == 11 {
        for px in 0..16i32 { for pz in 0..16i32 { for py in 0..8i32 {
            let m = mask[((px*16+pz)*8+py) as usize];
            if m { continue; }
            let adj =
                (px < 15 && mask[(((px+1)*16+pz)*8+py) as usize]) ||
                (px > 0 && mask[(((px-1)*16+pz)*8+py) as usize]) ||
                (pz < 15 && mask[((px*16+(pz+1))*8+py) as usize]) ||
                (pz > 0 && mask[((px*16+(pz-1))*8+py) as usize]) ||
                (py < 7 && mask[((px*16+pz)*8+(py+1)) as usize]) ||
                (py > 0 && mask[((px*16+pz)*8+(py-1)) as usize]);
            if adj {
                let wx=x0+px; let wy=y+py; let wz=z0+pz;
                if world.get_block(wx,wy,wz).unwrap_or(1) == 0 {
                    world.set_block(wx,wy,wz,1,0); // stone
                }
            }
        }}}
    }
    true
}

fn generate_dungeon_world(world: &mut crate::world::World, rand: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
    // er: sizeX=sizeZ=rand(2)+2, height=3 fixed
    let size_x = rand.next_i32_bound(2) + 2;
    let size_z = rand.next_i32_bound(2) + 2;
    let height = 3i32;
    let mut openings = 0;
    for dx in (-size_x - 1)..=(size_x + 1) {
        for dy in -1..=(height + 1) {
            for dz in (-size_z - 1)..=(size_z + 1) {
                let bx=x+dx; let by=y+dy; let bz=z+dz;
                if by<=0 || by>=127 { return false; }
                let id=world.get_block(bx,by,bz).unwrap_or(0);
                let solid = id!=0 && id!=8&&id!=9&&id!=10&&id!=11;
                if (dy==-1 || dy==height+1) && !solid { return false; }
                if (dx==-size_x-1 || dx==size_x+1 || dz==-size_z-1 || dz==size_z+1) && dy==0 && id==0 && world.get_block(bx,by+1,bz).unwrap_or(0)==0 {
                    openings += 1;
                }
            }
        }
    }
    if openings < 1 || openings > 5 { return false; }
    for dx in (-size_x - 1)..=(size_x + 1) {
        let mut dy = height - 1;
        while dy >= -1 {
            for dz in (-size_z - 1)..=(size_z + 1) {
                let bx=x+dx; let by=y+dy; let bz=z+dz;
                let is_wall = dx==-size_x-1||dx==size_x+1||dz==-size_z-1||dz==size_z+1;
                if dy == -1 {
                    world.set_block(bx,by,bz, if rand.next_i32_bound(4)==0 {48} else {4}, 0);
                } else if is_wall {
                    if world.get_block(bx,by,bz).unwrap_or(0)!=0 { world.set_block(bx,by,bz,4,0); }
                } else {
                    world.set_block(bx,by,bz,0,0);
                }
            }
            dy -= 1;
        }
    }
    true
}

fn generate_clay_world(world: &mut crate::world::World, rand: &mut JavaRandom, size: i32, x: i32, y: i32, z: i32) -> bool {
    // ms: only if material at (x,y,z) is water (ln.g / block 8/9 in effect here via material); simplified check.
    let center = world.get_block(x,y,z).unwrap_or(0);
    if center != 8 && center != 9 { return false; }
    let f = rand.next_f32() * std::f32::consts::PI;
    let x0 = (x as f32 + 8.0 + (f.sin() * (size as f32)) / 8.0) as f64;
    let x1 = (x as f32 + 8.0 - (f.sin() * (size as f32)) / 8.0) as f64;
    let z0 = (z as f32 + 8.0 + (f.cos() * (size as f32)) / 8.0) as f64;
    let z1 = (z as f32 + 8.0 - (f.cos() * (size as f32)) / 8.0) as f64;
    let y0 = (y + rand.next_i32_bound(3) + 2) as f64;
    let y1 = (y + rand.next_i32_bound(3) + 2) as f64;
    for i in 0..=size {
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
        let mut bx=min_x;
        while bx<=max_x {
            let dx=((bx as f64)+0.5-cx)/(r_xz/2.0);
            if dx*dx < 1.0 {
                let mut by=min_y;
                while by<=max_y {
                    let dy=((by as f64)+0.5-cy)/(r_y/2.0);
                    if dx*dx+dy*dy < 1.0 {
                        let mut bz=min_z;
                        while bz<=max_z {
                            let dz=((bz as f64)+0.5-cz)/(r_xz/2.0);
                            if dx*dx+dy*dy+dz*dz < 1.0 {
                                let id = world.get_block(bx,by,bz).unwrap_or(0);
                                if id == 12 { world.set_block(bx,by,bz,82,0); } // ms replaces sand (uu.F) only
                            }
                            bz+=1;
                        }
                    }
                    by+=1;
                }
            }
            bx+=1;
        }
    }
    true
}
fn blocks_movement(id: u8) -> bool {
    // Approx Beta material.c() (blocks movement). Excludes air/fluids/plants/decorations/snow-layer; includes leaves/ice/most solids.
    !matches!(id, 0|6|8|9|10|11|26|27|28|30|31|32|37|38|39|40|50|51|55|59|63|64|65|66|68|69|70|71|72|75|76|77|78|83|90|93|94)
}

fn precip_height_blocks(blocks: &[u8], x: i32, z: i32) -> i32 {
    // Same as fd.e but for local block array (populate_chunk uses (z*16+x)*128+y layout in this function).
    for y in (0..=127i32).rev() {
        let id = blocks[((z*16+x)*128+y) as usize];
        if id != 0 && (blocks_movement(id) || matches!(id, 8|9|10|11)) {
            return y + 1;
        }
    }
    -1
}

fn precip_height_world(world: &crate::world::World, x: i32, z: i32) -> i32 {
    // Mapped from fd.e(int,int): scan down from 127; return y+1 for first block whose material blocks movement or is liquid.
    for y in (0..=127i32).rev() {
        let id = world.get_block(x,y,z).unwrap_or(0);
        if id != 0 && (blocks_movement(id) || matches!(id, 8|9|10|11)) {
            return y + 1;
        }
    }
    -1
}

pub fn populate_chunk_world(world: &mut crate::world::World, cx: i32, cz: i32, rand: &mut JavaRandom, biome: crate::worldgen::BetaBiome, tree_noise: f64, temps: &[f64;256]) {
    let base_x = cx * 16;
    let base_z = cz * 16;

    // Lakes (yf order, simplified placement)
    if rand.next_i32_bound(4) == 0 {
        let x = base_x + rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = base_z + rand.next_i32_bound(16) + 8;
        generate_lake_world(world, rand, 9, x,y,z);
    }
    if rand.next_i32_bound(8) == 0 {
        let x = base_x + rand.next_i32_bound(16) + 8;
        let r = rand.next_i32_bound(120) + 8;
        let y = rand.next_i32_bound(r);
        let z = base_z + rand.next_i32_bound(16) + 8;
        if y < 64 || rand.next_i32_bound(10) == 0 {
            generate_lake_world(world, rand, 11, x,y,z);
        }
    }

    // Dungeons (yf: 8 attempts)
    for _ in 0..8 {
        let x = base_x + rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = base_z + rand.next_i32_bound(16) + 8;
        generate_dungeon_world(world, rand, x,y,z);
    }

    // Clay (yf: 10 attempts)
    for _ in 0..10 {
        let x = base_x + rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = base_z + rand.next_i32_bound(16);
        generate_clay_world(world, rand, 32, x,y,z);
    }

    // minable ores (yf order/counts/ranges) - cross-chunk
    for _ in 0..20 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 3, 32, x,y,z); } // dirt
    for _ in 0..10 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 13, 32, x,y,z); } // gravel
    for _ in 0..20 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 16, 16, x,y,z); } // coal
    for _ in 0..20 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(64); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 15, 8, x,y,z); } // iron
    for _ in 0..2 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(32); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 14, 8, x,y,z); } // gold
    for _ in 0..8 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(16); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 73, 7, x,y,z); } // redstone
    for _ in 0..1 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(16); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 56, 7, x,y,z); } // diamond
    for _ in 0..1 { let x=base_x+rand.next_i32_bound(16); let y=rand.next_i32_bound(16)+rand.next_i32_bound(16); let z=base_z+rand.next_i32_bound(16); generate_minable_world(world, rand, 21, 6, x,y,z); } // lapis (yf: x, y=rand(16)+rand(16), z)


    // trees (yf.a bytecode 1210-1478): i13 from c noise + rand.nextDouble; i14 base + biome bonuses.
    let i13 = ((tree_noise / 8.0 + rand.next_f64() * 4.0 + 4.0) / 3.0) as i32;
    let mut i14 = 0i32;
    if rand.next_i32_bound(10) == 0 { i14 += 1; }
    match biome {
        crate::worldgen::BetaBiome::Forest => { i14 = i14 + i13 + 5; }          // kd.d
        crate::worldgen::BetaBiome::Rainforest => { i14 = i14 + i13 + 5; }      // kd.a
        crate::worldgen::BetaBiome::SeasonalForest => { i14 = i14 + i13 + 2; }  // kd.c
        crate::worldgen::BetaBiome::Taiga => { i14 = i14 + i13 + 5; }            // kd.g (bytecode: +i13+5)
        crate::worldgen::BetaBiome::Desert => { i14 -= 20; }                    // kd.h
        crate::worldgen::BetaBiome::Tundra => { i14 -= 20; }                    // kd.k
        crate::worldgen::BetaBiome::Plains => { i14 -= 20; }                    // kd.i
        _ => {}
    }
    // first tree loop (yf.a: for i15 in 0..i14)
    // Java order: x=nextInt(16)+8, z=nextInt(16)+8, select=kd.a(rand), then generate at height
    for _ in 0..i14 {
        let x = base_x + rand.next_i32_bound(16) + 8;
        let z = base_z + rand.next_i32_bound(16) + 8;
        let kind = select_tree(rand, biome);
        let mut y = 127i32;
        while y > 0 { if world.get_block(x,y,z).unwrap_or(0) != 0 { break; } y -= 1; }
        let y = y + 1;
        match kind {
            TreeKind::Big => {
                let mut bt = crate::big_tree::BigTree::new();
                let _ = bt.generate(world, rand, x, y, z);
            }
            TreeKind::ForestK => { let _ = generate_birch_tree_world(world, rand, x, y, z); }
            TreeKind::TaigaPw => { let _ = generate_spruce_pw_world(world, rand, x, y, z); }
            TreeKind::TaigaWs => { let _ = generate_spruce_ws_world(world, rand, x, y, z); }
            TreeKind::Normal => { let _ = generate_tree_world(world, rand, x, y, z); }
        }
    }
    // yf.a: i14 -= 20; second tree loop
    i14 -= 20;
    for _ in 0..i14 {
        let x = base_x + rand.next_i32_bound(16) + 8;
        let z = base_z + rand.next_i32_bound(16) + 8;
        let kind = select_tree(rand, biome);
        let mut y = 127i32;
        while y > 0 { if world.get_block(x,y,z).unwrap_or(0) != 0 { break; } y -= 1; }
        let y = y + 1;
        match kind {
            TreeKind::Big => { let mut bt = crate::big_tree::BigTree::new(); let _ = bt.generate(world, rand, x, y, z); }
            TreeKind::ForestK => { let _ = generate_birch_tree_world(world, rand, x, y, z); }
            TreeKind::TaigaPw => { let _ = generate_spruce_pw_world(world, rand, x, y, z); }
            TreeKind::TaigaWs => { let _ = generate_spruce_ws_world(world, rand, x, y, z); }
            TreeKind::Normal => { let _ = generate_tree_world(world, rand, x, y, z); }
        }
    }

    // flowers/tallgrass (cross-chunk) - partial yf order
    // yf yellow flower (uu.ae=37, be): forest(d)=2, seasonal forest(c)=4, taiga(g)=2, plains(i)=3
    let flower_count = match biome { crate::worldgen::BetaBiome::Forest=>2, crate::worldgen::BetaBiome::SeasonalForest=>4, crate::worldgen::BetaBiome::Taiga=>2, crate::worldgen::BetaBiome::Plains=>3, _=>0 };
    for _ in 0..flower_count {
        let fx = base_x + rand.next_i32_bound(16) + 8; let fy = rand.next_i32_bound(128); let fz = base_z + rand.next_i32_bound(16) + 8;
        generate_flowers_world(world, rand, 37, fx, fy, fz);
    }
    // yf tall grass (uu.Y=31, ap): forest(d)=2, rainforest(a)=10, seasonal(c)=2, taiga(g)=1, plains(i)=10
    let tallgrass_count = match biome { crate::worldgen::BetaBiome::Forest=>2, crate::worldgen::BetaBiome::Rainforest=>10, crate::worldgen::BetaBiome::SeasonalForest=>2, crate::worldgen::BetaBiome::Taiga=>1, crate::worldgen::BetaBiome::Plains=>10, _=>0 };
    for _ in 0..tallgrass_count {
        let mut meta=1u8; // 1=normal tall grass
        // yf: if biome == kd.a (rainforest) and rand.nextInt(3) != 0: meta=2 (fern)
        if biome==crate::worldgen::BetaBiome::Rainforest && rand.next_i32_bound(3)!=0 { meta=2; }
        let gx=base_x + rand.next_i32_bound(16)+8; let gy=rand.next_i32_bound(128); let gz=base_z+rand.next_i32_bound(16)+8;
        generate_tall_grass_world(world, rand, 31, meta, gx, gy, gz);
    }
    // yf dead bush (kt, uu.ar id 32): desert(h)=2
    let dead_bush_count = match biome { crate::worldgen::BetaBiome::Desert=>2, _=>0 };
    for _ in 0..dead_bush_count {
        let dx=base_x+rand.next_i32_bound(16)+8; let dy=rand.next_i32_bound(128); let dz=base_z+rand.next_i32_bound(16)+8;
        generate_dead_bush_world(world, rand, 32, dx, dy, dz);
    }
    if rand.next_i32_bound(2)==0 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_flowers_world(world, rand, 38, x,y,z); }
    if rand.next_i32_bound(4)==0 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_flowers_world(world, rand, 39, x,y,z); }
    if rand.next_i32_bound(8)==0 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_flowers_world(world, rand, 40, x,y,z); }

    // reeds (yf: 10 attempts)
    for _ in 0..10 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_reeds_world(world, rand, x,y,z); }
    // pumpkins (yf: rand(32)==0)
    if rand.next_i32_bound(32)==0 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_pumpkin_world(world, rand, x,y,z); }
    // cactus (yf: desert only, 10 attempts)
    if biome == crate::worldgen::BetaBiome::Desert {
        for _ in 0..10 { let x=base_x+rand.next_i32_bound(16)+8; let y=rand.next_i32_bound(128); let z=base_z+rand.next_i32_bound(16)+8; generate_cactus_world(world, rand, x,y,z); }
    }
    // liquids (yf: 50 water springs, 20 lava springs) - simplified placement
    for _ in 0..50 { let x=base_x+rand.next_i32_bound(16)+8; let r = rand.next_i32_bound(120)+8; let y=rand.next_i32_bound(r); let z=base_z+rand.next_i32_bound(16)+8; generate_liquid_world(world, rand, 8, x,y,z); }
    for _ in 0..20 { let x=base_x+rand.next_i32_bound(16)+8; let r1 = rand.next_i32_bound(112)+8; let r2 = rand.next_i32_bound(r1)+8; let y=rand.next_i32_bound(r2); let z=base_z+rand.next_i32_bound(16)+8; generate_liquid_world(world, rand, 10, x,y,z); }


    // Snow/ice post-pass (yf tail, mapped from yf.a bytecode around 2655..2906).
    // Java: precip = world.e(wx,wz); temp = w[xOff*16+zOff] - ((precip-64)/64*0.3);
    // if temp < 0.5 && precip>0 && precip<128 && world.d(wx,precip,wz) (air)
    //    && world.f(wx,precip-1,wz).c() (material blocks movement) && material != ln.s (ice)
    // then world.f(wx,precip,wz, uu.aT.bn) (snow layer 78).
    for dx in 0..16i32 { for dz in 0..16i32 {
        // yf.a snow loop uses +8 offset: wx = base_x + 8 + xOff, wz = base_z + 8 + zOff
        let wx = base_x + 8 + dx; let wz = base_z + 8 + dz;
        let xoff = dx as usize; let zoff = dz as usize;
        let precip = precip_height_world(world, wx, wz);
        if precip <= 0 || precip >= 128 { continue; }
        let temp = temps[xoff * 16 + zoff] - (((precip - 64) as f64) / 64.0 * 0.3);
        if temp < 0.5 {
            let at_precip = world.get_block(wx,precip,wz).unwrap_or(1);
            if at_precip == 0 {
                let below = world.get_block(wx,precip-1,wz).unwrap_or(0);
                if blocks_movement(below) && below != 79 {
                    let _ = world.set_block(wx,precip,wz,78,0); // uu.aT snow layer
                }
            }
            // freeze water at/near surface when cold (kept; not in the same yf snow-loop bytecode slice but needed for ice)
            let top_id = world.get_block(wx,precip-1,wz).unwrap_or(0);
            if top_id == 8 || top_id == 9 { let _ = world.set_block(wx,precip-1,wz,79,0); }
        }
    }}
}

pub fn populate_chunk(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, base_x: i32, base_z: i32, biome: crate::worldgen::BetaBiome, tree_noise: f64, temps: &[f64;256]) {
    // water lake (dj, uu.C still water id 9), chance 1/4
    if rand.next_i32_bound(4) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        // local coords only (chunk-bounded)
        if x < 16 && z < 16 { generate_lake(blocks, metas, rand, 9, x, y, z); }
    }
    // lava lake (dj, uu.E still lava id 11), chance 1/8
    if rand.next_i32_bound(8) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y_rand = rand.next_i32_bound(120) + 8;
        let y = rand.next_i32_bound(y_rand);
        let z = rand.next_i32_bound(16) + 8;
        if (y < 64 || rand.next_i32_bound(10) == 0) && x < 16 && z < 16 {
            generate_lake(blocks, metas, rand, 11, x, y, z);
        }
    }
    // dungeons (er) - simplified, count/range approx from yf (8 attempts)
    for _ in 0..8 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        if x < 16 && z < 16 {
            let _ = generate_dungeon(blocks, metas, rand, x, y, z);
        }
    }
    // clay (ms) - 10 attempts, size 32 (bytecode-mapped), chunk-bounded
    for _ in 0..10 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        let _ = generate_clay(blocks, metas, rand, 32, x, y, z);
    }
    populate_ores(blocks, metas, rand, base_x, base_z);

    // Tree pass (yf.a bytecode 1210-1478): same formula/bonuses as world path.
    let i13 = ((tree_noise / 8.0 + rand.next_f64() * 4.0 + 4.0) / 3.0) as i32;
    let mut i14 = 0i32;
    if rand.next_i32_bound(10) == 0 { i14 += 1; }
    match biome {
        crate::worldgen::BetaBiome::Forest => { i14 = i14 + i13 + 5; }          // kd.d
        crate::worldgen::BetaBiome::Rainforest => { i14 = i14 + i13 + 5; }      // kd.a
        crate::worldgen::BetaBiome::SeasonalForest => { i14 = i14 + i13 + 2; }  // kd.c
        crate::worldgen::BetaBiome::Taiga => { i14 = i14 + i13 + 5; }            // kd.g
        crate::worldgen::BetaBiome::Desert => { i14 -= 20; }                    // kd.h
        crate::worldgen::BetaBiome::Tundra => { i14 -= 20; }                    // kd.k
        crate::worldgen::BetaBiome::Plains => { i14 -= 20; }                    // kd.i
        _ => {}
    }
    for _ in 0..i14 {
        // Java order: x, z, select, generate
        let x = rand.next_i32_bound(16) + 8;
        let z = rand.next_i32_bound(16) + 8;
        let kind = select_tree(rand, biome);
        let lx = x; let lz = z;
        if lx >= 0 && lx < 16 && lz >= 0 && lz < 16 {
            let mut y = 127i32;
            while y > 0 { let id = blocks[((lz*16+lx)*128+y) as usize]; if id != 0 { break; } y -= 1; }
            let y = y + 1;
            match kind {
                TreeKind::Big => { let _ = generate_big_tree(blocks, metas, rand, lx, y, lz); }
                TreeKind::Normal | TreeKind::ForestK | TreeKind::TaigaPw | TreeKind::TaigaWs => { let _ = generate_tree(blocks, metas, rand, lx, y, lz); }
            }
        } else {
            let mut dummy_blocks = [0u8; 16*128*16];
            let mut dummy_meta = [0u8; 16*128*16];
            match kind {
                TreeKind::Big => { let _ = generate_big_tree(&mut dummy_blocks, &mut dummy_meta, rand, 8, 64, 8); }
                TreeKind::Normal | TreeKind::ForestK | TreeKind::TaigaPw | TreeKind::TaigaWs => { let _ = generate_tree(&mut dummy_blocks, &mut dummy_meta, rand, 8, 64, 8); }
            }
        }
    }
    i14 -= 20;
    for _ in 0..i14 {
        // Java order: x, z, select, generate
        let x = rand.next_i32_bound(16) + 8;
        let z = rand.next_i32_bound(16) + 8;
        let kind = select_tree(rand, biome);
        let lx = x; let lz = z;
        if lx >= 0 && lx < 16 && lz >= 0 && lz < 16 {
            let mut y = 127i32;
            while y > 0 { let id = blocks[((lz*16+lx)*128+y) as usize]; if id != 0 { break; } y -= 1; }
            let y = y + 1;
            match kind {
                TreeKind::Big => { let _ = generate_big_tree(blocks, metas, rand, lx, y, lz); }
                TreeKind::Normal | TreeKind::ForestK | TreeKind::TaigaPw | TreeKind::TaigaWs => { let _ = generate_tree(blocks, metas, rand, lx, y, lz); }
            }
        } else {
            let mut dummy_blocks = [0u8; 16*128*16];
            let mut dummy_meta = [0u8; 16*128*16];
            match kind {
                TreeKind::Big => { let _ = generate_big_tree(&mut dummy_blocks, &mut dummy_meta, rand, 8, 64, 8); }
                TreeKind::Normal | TreeKind::ForestK | TreeKind::TaigaPw | TreeKind::TaigaWs => { let _ = generate_tree(&mut dummy_blocks, &mut dummy_meta, rand, 8, 64, 8); }
            }
        }
    }

    // Yellow flower pass (be/WorldGenFlowers, uu.ae=37). Bytecode-mapped attempt shape.
    // Biome count mapping is approximate (kd field identity not fully resolved).
    // yf yellow flower (uu.ae=37, be): forest(d)=2, seasonal forest(c)=4, taiga(g)=2, plains(i)=3
    let flower_count = match biome {
        crate::worldgen::BetaBiome::Forest => 2,
        crate::worldgen::BetaBiome::SeasonalForest => 4,
        crate::worldgen::BetaBiome::Taiga => 2,
        crate::worldgen::BetaBiome::Plains => 3,
        _ => 0,
    };
    for _ in 0..flower_count {
        let fx = rand.next_i32_bound(16) + 8;
        let fy = rand.next_i32_bound(128);
        let fz = rand.next_i32_bound(16) + 8;
        generate_flowers(blocks, metas, rand, 37, fx, fy, fz);
    }

    // Tall grass / dead bush pass (ap, uu.Y block 31 meta varies). Bytecode-mapped shape.
    // yf tall grass (uu.Y=31, ap): forest(d)=2, rainforest(a)=10, seasonal(c)=2, taiga(g)=1, plains(i)=10
    let tallgrass_count = match biome {
        crate::worldgen::BetaBiome::Forest => 2,
        crate::worldgen::BetaBiome::Rainforest => 10,
        crate::worldgen::BetaBiome::SeasonalForest => 2,
        crate::worldgen::BetaBiome::Taiga => 1,
        crate::worldgen::BetaBiome::Plains => 10,
        _ => 0,
    };
    for _ in 0..tallgrass_count {
        let mut meta: u8 = 1; // 1=normal tall grass
        // yf: if biome == kd.a (rainforest) and rand.nextInt(3) != 0: meta=2 (fern)
        if biome == crate::worldgen::BetaBiome::Rainforest && rand.next_i32_bound(3) != 0 {
            meta = 2;
        }
        let gx = rand.next_i32_bound(16) + 8;
        let gy = rand.next_i32_bound(128);
        let gz = rand.next_i32_bound(16) + 8;
        generate_tall_grass(blocks, metas, rand, 31, meta, gx, gy, gz);
    }

    // Dead bush pass (kt, uu.ar id 32): desert(h)=2
    let dead_bush_count = match biome {
        crate::worldgen::BetaBiome::Desert => 2,
        _ => 0,
    };
    for _ in 0..dead_bush_count {
        let dx = rand.next_i32_bound(16) + 8;
        let dy = rand.next_i32_bound(128);
        let dz = rand.next_i32_bound(16) + 8;
        generate_dead_bush(blocks, metas, rand, 32, dx, dy, dz);
    }

    // Red flower (uu.af=38), yf: rand.nextInt(2)==0
    if rand.next_i32_bound(2) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        generate_flowers(blocks, metas, rand, 38, x, y, z);
    }
    // Brown mushroom (uu.ag=39), yf: rand.nextInt(4)==0
    if rand.next_i32_bound(4) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        generate_flowers(blocks, metas, rand, 39, x, y, z);
    }
    // Red mushroom (uu.ah=40), yf: rand.nextInt(8)==0
    if rand.next_i32_bound(8) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        generate_flowers(blocks, metas, rand, 40, x, y, z);
    }
    // Reeds (ir, uu.aY=83), yf: 10 attempts
    for _ in 0..10 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        let _ = generate_reeds(blocks, metas, rand, x, y, z);
    }

    // Pumpkin (wx, uu.bb=86), yf: rand.nextInt(32)==0
    if rand.next_i32_bound(32) == 0 {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        let _ = generate_pumpkin(blocks, metas, rand, x, y, z);
    }

    // Cactus (fx, uu.aW=81), yf: count 0, +10 if desert (kd.h). Biome mapping approximate.
    let cactus_count = if biome == crate::worldgen::BetaBiome::Desert { 10 } else { 0 };
    for _ in 0..cactus_count {
        let x = rand.next_i32_bound(16) + 8;
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16) + 8;
        let _ = generate_cactus(blocks, metas, rand, x, y, z);
    }

    // Liquid springs (xo): water (uu.B=8) 50 attempts, lava (uu.D=10) 20 attempts.
    for _ in 0..50 {
        let x = rand.next_i32_bound(16) + 8;
        let ybound = rand.next_i32_bound(120) + 8;
        let y = rand.next_i32_bound(ybound);
        let z = rand.next_i32_bound(16) + 8;
        let _ = generate_liquid(blocks, metas, rand, 8, x, y, z);
    }
    for _ in 0..20 {
        let x = rand.next_i32_bound(16) + 8;
        let y1 = rand.next_i32_bound(112) + 8;
        let y2 = rand.next_i32_bound(y1) + 8;
        let y = rand.next_i32_bound(y2);
        let z = rand.next_i32_bound(16) + 8;
        let _ = generate_liquid(blocks, metas, rand, 10, x, y, z);
    }

    // Snow/ice post-pass (yf tail, mapped from yf.a bytecode around 2655..2906).
    for x in 0..16i32 {
        for z in 0..16i32 {
            let precip = precip_height_blocks(blocks, x, z);
            if precip <= 0 || precip >= 128 { continue; }
            let xoff = x as usize; let zoff = z as usize;
            let temp = temps[xoff * 16 + zoff] - (((precip - 64) as f64) / 64.0 * 0.3);
            if temp < 0.5 {
                let above = ((z*16+x)*128+precip) as usize;
                if blocks[above] == 0 {
                    let below = blocks[((z*16+x)*128+(precip-1)) as usize];
                    if blocks_movement(below) && below != 79 { blocks[above] = 78; metas[above] = 0; }
                }
                let below_id = blocks[((z*16+x)*128+(precip-1)) as usize];
                if below_id == 8 || below_id == 9 { blocks[((z*16+x)*128+(precip-1)) as usize] = 79; metas[((z*16+x)*128+(precip-1)) as usize] = 0; }
            }
        }
    }
}

/// Populate ores for a chunk (mapped counts/ranges from yf.a(cl,int,int) bytecode; minable bytecode-mapped, chunk-bounded).
pub fn populate_ores(blocks: &mut [u8], metas: &mut [u8], rand: &mut JavaRandom, base_x: i32, base_z: i32) {
    let _ = (base_x, base_z);
    // dirt: 20 veins, size 32, y in 0..128
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 3, 32, x, y, z); // dirt
    }
    // gravel: 10 veins, size 32, y 0..128
    for _ in 0..10 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 13, 32, x, y, z); // gravel
    }
    // coal: 20 veins, size 16, y 0..128
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(128);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 16, 16, x, y, z); // coal ore
    }
    // iron: 20 veins, size 8, y 0..64
    for _ in 0..20 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(64);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 15, 8, x, y, z); // iron
    }
    // gold: 2 veins, size 8, y 0..32
    for _ in 0..2 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(32);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 14, 8, x, y, z); // gold
    }
    // redstone: 8 veins, size 7, y 0..16
    for _ in 0..8 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 73, 7, x, y, z); // redstone ore
    }
    // diamond: 1 vein, size 7, y 0..16
    for _ in 0..1 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 56, 7, x, y, z); // diamond
    }
    // lapis: 1 vein, size 6, y = rand(16)+rand(16)
    for _ in 0..1 {
        let x = rand.next_i32_bound(16);
        let y = rand.next_i32_bound(16) + rand.next_i32_bound(16);
        let z = rand.next_i32_bound(16);
        generate_minable(blocks, metas, rand, 21, 6, x, y, z); // lapis
    }
}

