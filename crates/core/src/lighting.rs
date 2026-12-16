use crate::world::World;
use std::collections::VecDeque;

pub fn block_emission(id:u8)->u8 {
    match id {
        10|11 => 15, // lava
        50 => 14, // torch
        51 => 15, // fire
        76 => 7,  // redstone torch
        89 => 15, // glowstone
        91 => 15, // jack o lantern
        62 => 13, // lit furnace
        74 => 9,  // lit redstone ore
        _ => 0,
    }
}
pub fn opacity(id:u8)->u8 {
    match id {
        0|6|20|37|38|39|40|50|51|55|59|63|64|65|66|69|70|71|72|75|76|77|78|83|90|93|94|96 => 0,
        8|9|18|79 => 2,
        _ => 15,
    }
}

/// Sky light for one chunk. Open-sky columns start at 15 and that light then spreads
/// into overhangs: one step per block sideways or up, no loss straight down through
/// transparent blocks. Light does not cross into neighbouring chunks yet.
pub fn recalc_sky_light(world:&mut World, cx:i32, cz:i32) {
    let Some(chunk) = world.chunks.get_mut(&(cx,cz)) else { return; };
    let mut q: VecDeque<(usize,usize,usize)> = VecDeque::new();
    for x in 0..16usize { for z in 0..16usize {
        let mut open = true;
        for y in (0..128usize).rev() {
            let id = chunk.get_block_id(x,y,z).unwrap_or(0);
            let opaque = opacity(id) >= 15;
            let v = if open && !opaque { 15 } else { 0 };
            let _ = chunk.set_sky_light(x,y,z,v);
            if v == 15 { q.push_back((x,y,z)); }
            if opaque { open = false; }
        }
    }}
    while let Some((x,y,z)) = q.pop_front() {
        let l = chunk.get_sky_light(x,y,z).unwrap_or(0);
        if l == 0 { continue; }
        let nbrs = [(x as i32+1,y as i32,z as i32,false),(x as i32-1,y as i32,z as i32,false),
                    (x as i32,y as i32+1,z as i32,false),(x as i32,y as i32-1,z as i32,true),
                    (x as i32,y as i32,z as i32+1,false),(x as i32,y as i32,z as i32-1,false)];
        for (nx,ny,nz,down) in nbrs {
            if nx<0||nx>=16||nz<0||nz>=16||ny<0||ny>=128 { continue; }
            let (ux,uy,uz) = (nx as usize, ny as usize, nz as usize);
            let id = chunk.get_block_id(ux,uy,uz).unwrap_or(0);
            let op = opacity(id);
            if op >= 15 { continue; }
            let nl = if down { l.saturating_sub(op) } else { l.saturating_sub(op.max(1)) };
            if nl > chunk.get_sky_light(ux,uy,uz).unwrap_or(0) {
                let _ = chunk.set_sky_light(ux,uy,uz,nl);
                q.push_back((ux,uy,uz));
            }
        }
    }
}

pub fn recalc_block_light_simple(world:&mut World, cx:i32, cz:i32) {
    let mut q: VecDeque<(i32,i32,i32,u8)> = VecDeque::new();
    // seed emitters in this chunk
    for y in 0..128i32 { for z in 0..16i32 { for x in 0..16i32 {
        let wx=cx*16+x; let wz=cz*16+z;
        let id = world.get_block(wx,y,wz).unwrap_or(0);
        let em = block_emission(id);
        if let Some(c)=world.chunks.get_mut(&(cx,cz)) { let _=c.set_block_light(x as usize,y as usize,z as usize,em); }
        if em>1 { q.push_back((wx,y,wz,em)); }
    }}}
    // seed from already-lit border faces of adjacent chunks
    let border_faces = [
        (cx - 1, cz, 15usize..16, 0usize..16),
        (cx + 1, cz, 0usize..1,   0usize..16),
        (cx, cz - 1, 0usize..16,  15usize..16),
        (cx, cz + 1, 0usize..16,  0usize..1),
    ];
    for (ncx, ncz, xr, zr) in border_faces {
        if let Some(nc) = world.chunks.get(&(ncx, ncz)) {
            for y in 0..128usize {
                for z in zr.clone() {
                    for x in xr.clone() {
                        let l = nc.get_block_light(x, y, z).unwrap_or(0);
                        if l > 1 {
                            q.push_back((ncx * 16 + x as i32, y as i32, ncz * 16 + z as i32, l));
                        }
                    }
                }
            }
        }
    }
    // spread
    while let Some((x,y,z,l)) = q.pop_front() {
        if l <= 1 { continue; }
        let nl = l-1;
        for (nx,ny,nz) in [(x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)] {
            if ny<0||ny>=128 { continue; }
            let id = world.get_block(nx,ny,nz).unwrap_or(0);
            if opacity(id)>=15 && id!=0 { continue; }
            let ccx = nx.div_euclid(16); let ccz=nz.div_euclid(16);
            let lx = nx.rem_euclid(16) as usize; let lz = nz.rem_euclid(16) as usize;
            if let Some(c)=world.chunks.get_mut(&(ccx,ccz)) {
                let cur = c.get_block_light(lx,ny as usize,lz).unwrap_or(0);
                if nl > cur { let _=c.set_block_light(lx,ny as usize,lz,nl); if nl>1 { q.push_back((nx,ny,nz,nl)); } }
            }
        }
    }
}

pub fn day_time_ticks(world_time: i64) -> i64 { world_time % 24000 }
pub fn is_day(world_time: i64) -> bool { let t=day_time_ticks(world_time); t < 12000 }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    #[test]
    fn torch_emits_light() {
        let mut w = World::new();
        let mut c = Chunk::new(0,0);
        c.set_block_id(8,64,8,50).unwrap(); // torch
        w.chunks.insert((0,0), c);
        recalc_block_light_simple(&mut w, 0,0);
        let c = w.chunks.get(&(0,0)).unwrap();
        assert_eq!(c.get_block_light(8,64,8).unwrap(), 14);
        assert!(c.get_block_light(8,65,8).unwrap() > 10);
    }
    #[test]
    fn sky_light_spreads_into_overhang() {
        // Stone floor at y=60, stone roof at y=70 over x 0..8 only.
        let mut c = Chunk::new(0,0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x,60,z,1).unwrap(); } }
        for x in 0..8 { for z in 0..16 { c.set_block_id(x,70,z,1).unwrap(); } }
        let mut w = World::new();
        w.chunks.insert((0,0), c);
        recalc_sky_light(&mut w, 0, 0);
        let c = w.chunks.get(&(0,0)).unwrap();
        assert_eq!(c.get_sky_light(12,65,8).unwrap(), 15, "open sky");
        assert_eq!(c.get_sky_light(2,65,8).unwrap(), 9, "six steps in from the open edge at x=8");
        assert_eq!(c.get_sky_light(2,71,8).unwrap(), 15, "above the roof");
    }
    #[test]
    fn day_night_cycle() {
        assert!(is_day(0));
        assert!(!is_day(13000));
        assert_eq!(day_time_ticks(24005), 5);
    }
    #[test]
    fn block_light_crosses_chunk_border_after_neighbor_relight() {
        let mut w = World::new();
        let mut c0 = Chunk::new(0, 0);
        c0.set_block_id(15, 64, 8, 50).unwrap(); // torch at x=15
        w.chunks.insert((0, 0), c0);
        w.chunks.insert((1, 0), Chunk::new(1, 0));
        recalc_block_light_simple(&mut w, 0, 0);
        recalc_block_light_simple(&mut w, 1, 0);
        assert_eq!(w.chunks.get(&(1, 0)).unwrap().get_block_light(0, 64, 8).unwrap(), 13);
    }
    #[test]
    fn block_light_crosses_negative_chunk_border() {
        let mut w = World::new();
        let mut cm1 = Chunk::new(-1, 0);
        cm1.set_block_id(15, 64, 8, 50).unwrap(); // torch at wx=-1
        w.chunks.insert((-1, 0), cm1);
        w.chunks.insert((0, 0), Chunk::new(0, 0));
        recalc_block_light_simple(&mut w, -1, 0);
        recalc_block_light_simple(&mut w, 0, 0);
        assert_eq!(w.chunks.get(&(0, 0)).unwrap().get_block_light(0, 64, 8).unwrap(), 13);
    }

    #[test]
    fn redstone_torch_emits_light() {
        let mut w = World::new();
        let mut c = Chunk::new(0,0);
        c.set_block_id(8,64,8,76).unwrap(); // redstone torch (on)
        w.chunks.insert((0,0), c);
        recalc_block_light_simple(&mut w, 0,0);
        let c = w.chunks.get(&(0,0)).unwrap();
        assert_eq!(c.get_block_light(8,64,8).unwrap(), 7);
    }
}
