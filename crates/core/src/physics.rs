use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: f64, pub min_y: f64, pub min_z: f64,
    pub max_x: f64, pub max_y: f64, pub max_z: f64,
}

impl Aabb {
    pub fn new(min_x:f64,min_y:f64,min_z:f64,max_x:f64,max_y:f64,max_z:f64)->Self{Self{min_x,min_y,min_z,max_x,max_y,max_z}}
    pub fn offset(&self, dx:f64,dy:f64,dz:f64)->Self{Self::new(self.min_x+dx,self.min_y+dy,self.min_z+dz,self.max_x+dx,self.max_y+dy,self.max_z+dz)}
    pub fn intersects(&self,o:&Aabb)->bool{ self.min_x < o.max_x && self.max_x > o.min_x && self.min_y < o.max_y && self.max_y > o.min_y && self.min_z < o.max_z && self.max_z > o.min_z }
}

pub fn is_solid(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8 | 9 | 10 | 11 | 37 | 38 | 39 | 40 | 50 | 51 | 55 | 59 | 63 | 64 | 65 | 66 | 68 | 69 | 70 | 71 | 72 | 75 | 76 | 77 | 78 | 83 | 90)
}

pub fn player_aabb(x:f64,y:f64,z:f64)->Aabb{
    let hw=0.3; // Beta player width 0.6
    Aabb::new(x-hw, y-1.62, z-hw, x+hw, y+0.18, z+hw)
}

fn block_aabbs(world:&World, aabb:&Aabb)->Vec<Aabb>{
    let mut out=Vec::new();
    let min_x=aabb.min_x.floor() as i32 - 1;
    let max_x=aabb.max_x.floor() as i32 + 1;
    let min_y=aabb.min_y.floor() as i32 - 1;
    let max_y=aabb.max_y.floor() as i32 + 1;
    let min_z=aabb.min_z.floor() as i32 - 1;
    let max_z=aabb.max_z.floor() as i32 + 1;
    for y in min_y..=max_y { for z in min_z..=max_z { for x in min_x..=max_x {
        if y < 0 || y >= 128 { continue; }
        if let Some(id)=world.get_block(x,y,z) {
            if is_solid(id) {
                out.push(Aabb::new(x as f64,y as f64,z as f64, x as f64+1.0, y as f64+1.0, z as f64+1.0));
            }
        }
    }}}
    out
}

#[derive(Debug, Clone, Copy)]
pub struct MoveResult { pub x:f64, pub y:f64, pub z:f64, pub on_ground:bool, pub collided_x:bool, pub collided_y:bool, pub collided_z:bool }

pub fn move_aabb(world:&World, aabb:Aabb, mut dx:f64, mut dy:f64, mut dz:f64)->MoveResult{
    let mut out=aabb;
    let colliders = block_aabbs(world, &aabb.offset(if dx>0.0{dx+0.5}else{dx-0.5}, if dy>0.0{dy+0.5}else{dy-0.5}, if dz>0.0{dz+0.5}else{dz-0.5}));
    let mut collided_x=false; let mut collided_y=false; let mut collided_z=false;
    let orig_dy = dy;
    // Y
    for c in &colliders {
        if out.max_x <= c.min_x || out.min_x >= c.max_x || out.max_z <= c.min_z || out.min_z >= c.max_z { continue; }
        if dy > 0.0 && out.max_y <= c.min_y { let d = c.min_y - out.max_y; if d < dy { dy = d; collided_y=true; } }
        if dy < 0.0 && out.min_y >= c.max_y { let d = c.max_y - out.min_y; if d > dy { dy = d; collided_y=true; } }
    }
    out = out.offset(0.0,dy,0.0);
    // X
    for c in &colliders {
        if out.max_y <= c.min_y || out.min_y >= c.max_y || out.max_z <= c.min_z || out.min_z >= c.max_z { continue; }
        if dx > 0.0 && out.max_x <= c.min_x { let d = c.min_x - out.max_x; if d < dx { dx = d; collided_x=true; } }
        if dx < 0.0 && out.min_x >= c.max_x { let d = c.max_x - out.min_x; if d > dx { dx = d; collided_x=true; } }
    }
    out = out.offset(dx,0.0,0.0);
    // Z
    for c in &colliders {
        if out.max_y <= c.min_y || out.min_y >= c.max_y || out.max_x <= c.min_x || out.min_x >= c.max_x { continue; }
        if dz > 0.0 && out.max_z <= c.min_z { let d = c.min_z - out.max_z; if d < dz { dz = d; collided_z=true; } }
        if dz < 0.0 && out.min_z >= c.max_z { let d = c.max_z - out.min_z; if d > dz { dz = d; collided_z=true; } }
    }
    out = out.offset(0.0,0.0,dz);
    let on_ground = collided_y && orig_dy < 0.0;
    MoveResult { x: (out.min_x + out.max_x)/2.0, y: out.min_y + 1.62, z: (out.min_z + out.max_z)/2.0, on_ground, collided_x, collided_y, collided_z }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    fn flat_world() -> World {
        let mut w = World::new();
        // generate a simple chunk with floor at y=4
        let mut c = crate::world::Chunk::new(0,0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x,4,z,2).unwrap(); for y in 0..4 { c.set_block_id(x,y,z,3).unwrap(); } } }
        c.recalc_heightmap().unwrap();
        w.put_chunk(c);
        w
    }

    #[test]
    fn lands_on_floor() {
        let w = flat_world();
        let mut y = 10.0f64;
        let mut vy = 0.0f64;
        let mut on_ground = false;
        for _ in 0..200 {
            vy -= 0.08; vy *= 0.98;
            let aabb = player_aabb(8.5, y, 8.5);
            let r = move_aabb(&w, aabb, 0.0, vy, 0.0);
            y = r.y; on_ground = r.on_ground; if r.collided_y { vy = 0.0; }
            if on_ground { break; }
        }
        assert!(on_ground);
        assert!((y - 6.62).abs() < 0.01, "y={y}"); // floor top 5.0 + 1.62
    }

    #[test]
    fn stopped_by_wall() {
        let mut w = flat_world();
        // wall at x=10
        for y in 5..8 { let _ = w.set_block(10,y,8,1,0); }
        let mut x = 8.5f64;
        let y = 6.62f64;
        for _ in 0..200 {
            let aabb = player_aabb(x, y, 8.5);
            let r = move_aabb(&w, aabb, 0.2, 0.0, 0.0);
            x = r.x;
        }
        assert!(x < 9.8, "x should be stopped before wall, got {x}");
    }

    #[test]
    fn jump_height() {
        let w = flat_world();
        let mut y = 6.62f64; // on floor
        let mut vy = 0.42f64; // jump
        let mut max_y = y;
        for _ in 0..200 {
            let aabb = player_aabb(8.5, y, 8.5);
            let r = move_aabb(&w, aabb, 0.0, vy, 0.0);
            y = r.y; if r.collided_y { vy = 0.0; }
            if y > max_y { max_y = y; }
            vy -= 0.08; vy *= 0.98;
            if r.on_ground && max_y > 6.7 { break; }
        }
        let h = max_y - 6.62;
        assert!(h > 1.0 && h < 1.3, "jump height {h}");
    }
}
