use crate::world::World;

fn is_air(id:u8)->bool { id==0 }
fn is_water(id:u8)->bool { id==8 || id==9 }
fn is_lava(id:u8)->bool { id==10 || id==11 }

pub fn tick_fluids_around(world:&mut World, cx0:i32, cy0:i32, cz0:i32, r:i32) {
    // simple: for each source/flow, try to flow down then sideways
    for y in (cy0-r).max(1)..=(cy0+r).min(126) {
        for z in (cz0-r)..=(cz0+r) { for x in (cx0-r)..=(cx0+r) {
            let id = world.get_block(x,y,z).unwrap_or(0);
            if !is_water(id) && !is_lava(id) { continue; }
            let below = world.get_block(x,y-1,z).unwrap_or(1);
            if is_air(below) || is_water(below) && is_lava(id) {
                let place = if is_water(id) { 8 } else { 10 };
                world.set_block(x,y-1,z,place,0);
                continue;
            }
            let place = if is_water(id) { 8 } else { 10 };
            for (nx,nz) in [(x+1,z),(x-1,z),(x,z+1),(x,z-1)] {
                let nid = world.get_block(nx,y,nz).unwrap_or(1);
                if is_air(nid) {
                    // only spread sideways if supported below or from source-ish
                    let below2 = world.get_block(nx,y-1,nz).unwrap_or(1);
                    if is_air(below2) || is_air(world.get_block(x,y-1,z).unwrap_or(1)) == false {
                        world.set_block(nx,y,nz,place,1);
                    }
                }
            }
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    #[test]
    fn water_flows_down_and_sideways() {
        let mut w = World::new();
        let mut c = Chunk::new(0,0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x,40,z,1).unwrap(); } }
        c.set_block_id(8,45,8,8).unwrap(); // water source
        w.put_chunk(c);
        for _ in 0..10 { tick_fluids_around(&mut w, 8,45,8, 6); }
        assert_eq!(w.get_block(8,44,8), Some(8));
        assert!(w.get_block(9,45,8) == Some(8));
    }
}
