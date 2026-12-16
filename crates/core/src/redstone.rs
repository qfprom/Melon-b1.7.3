use crate::world::World;

pub fn is_power_source(id:u8)->bool { matches!(id, 75|76|77|69) } // redstone torch off/on, button, lever

pub fn is_powered(world:&World, x:i32,y:i32,z:i32) -> bool {
    // simple: powered if adjacent to torch/on lever/button or powered wire
    for (nx,ny,nz) in [(x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)] {
        let id = world.get_block(nx,ny,nz).unwrap_or(0);
        if id == 76 || id == 69 || id == 77 { return true; } // on torch/lever/button
        if id == 55 { // wire; check meta-like level via get_block_meta
            if let Some(m) = world.get_block_meta(nx,ny,nz) { if m > 0 { return true; } }
        }
    }
    false
}

pub fn update_redstone_around(world:&mut World, x:i32,y:i32,z:i32) {
    // very simple: toggle redstone lamp-ish behavior not in beta; but update torch
    let mut to_set = Vec::new();
    for (nx,ny,nz) in [(x,y,z),(x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)] {
        let id = world.get_block(nx,ny,nz).unwrap_or(0);
        if id == 75 {
            // off torch turns on if not powered
            // simplified: power comes from block below
            let below = world.get_block(nx,ny-1,nz).unwrap_or(0);
            if below == 0 { to_set.push((nx,ny,nz,76)); }
        } else if id == 76 {
            let powered = is_powered(world, nx,ny-1,nz);
            if powered { to_set.push((nx,ny,nz,75)); }
        }
    }
    for (nx,ny,nz,id) in to_set { world.set_block(nx,ny,nz,id,0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    #[test]
    fn torch_powers_neighbor() {
        let mut w = World::new();
        let mut c = Chunk::new(0,0);
        c.set_block_id(8,64,8,76).unwrap();
        w.put_chunk(c);
        assert!(is_powered(&w, 9,64,8));
        assert!(!is_powered(&w, 10,64,8));
    }
}
