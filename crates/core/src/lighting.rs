use crate::world::World;
use std::collections::VecDeque;

pub fn block_emission(id:u8)->u8 {
    match id {
        10|11 => 15, // lava
        50 => 14, // torch
        51 => 15, // fire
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

pub fn recalc_sky_light(world:&mut World, cx:i32, cz:i32) {
    let Some(chunk) = world.chunks.get_mut(&(cx,cz)) else { return; };
    for x in 0..16 { for z in 0..16 {
        let mut light: u8 = 15;
        for y in (0..128).rev() {
            let id = chunk.get_block_id(x,y,z).unwrap_or(0);
            let op = opacity(id);
            if op > 0 { light = light.saturating_sub(op.max(1)); }
            let _ = chunk.set_sky_light(x,y,z,light);
        }
    }}
}

pub fn recalc_block_light_simple(world:&mut World, cx:i32, cz:i32) {
    let mut q: VecDeque<(i32,i32,i32,u8)> = VecDeque::new();
    // seed
    for y in 0..128i32 { for z in 0..16i32 { for x in 0..16i32 {
        let wx=cx*16+x; let wz=cz*16+z;
        let id = world.get_block(wx,y,wz).unwrap_or(0);
        let em = block_emission(id);
        if let Some(c)=world.chunks.get_mut(&(cx,cz)) { let _=c.set_block_light(x as usize,y as usize,z as usize,em); }
        if em>1 { q.push_back((wx,y,wz,em)); }
    }}}
    // spread
    while let Some((x,y,z,l)) = q.pop_front() {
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
    fn day_night_cycle() {
        assert!(is_day(0));
        assert!(!is_day(13000));
        assert_eq!(day_time_ticks(24005), 5);
    }
}
