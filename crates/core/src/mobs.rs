use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobKind { Pig, Zombie, Cow, Sheep, Chicken }

#[derive(Debug, Clone)]
pub struct Mob {
    pub id: u32,
    pub kind: MobKind,
    pub x: f64, pub y: f64, pub z: f64,
    pub vx: f64, pub vy: f64, pub vz: f64,
    pub yaw: f32,
    pub health: i32,
    pub dead: bool,
}

impl Mob {
    pub fn new(id:u32, kind:MobKind, x:f64,y:f64,z:f64)->Self {
        let health = match kind { MobKind::Pig=>10, MobKind::Zombie=>20, MobKind::Cow=>10, MobKind::Sheep=>10, MobKind::Chicken=>4 };
        Self { id, kind, x,y,z, vx:0.0,vy:0.0,vz:0.0, yaw:0.0, health, dead:false }
    }
    pub fn is_hostile(&self)->bool { matches!(self.kind, MobKind::Zombie) }
}

pub fn spawn_basic(world:&World, next_id:u32, x:i32, z:i32, day: bool) -> Option<Mob> {
    let top = top_solid_y(world,x,z)? as f64;
    let kind = if day {
        match (next_id % 4) { 0=>MobKind::Pig, 1=>MobKind::Cow, 2=>MobKind::Sheep, _=>MobKind::Chicken }
    } else { MobKind::Zombie };
    Some(Mob::new(next_id, kind, x as f64 + 0.5, top + 1.0, z as f64 + 0.5))
}

fn top_solid_y(world:&World, x:i32, z:i32) -> Option<i32> {
    let cx = x.div_euclid(16); let cz = z.div_euclid(16);
    let c = world.get_chunk(cx,cz)?;
    let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
    for y in (0..128i32).rev() { if c.get_block_id(lx, y as usize, lz).ok()? != 0 { return Some(y+1); } }
    None
}

pub fn tick_mob(m:&mut Mob, world:&World, player_x:f64, player_y:f64, player_z:f64) {
    if m.dead { return; }
    let (dx,dz) = (player_x-m.x, player_z-m.z);
    let dist2 = dx*dx+dz*dz;
    if m.is_hostile() && dist2 < 256.0 {
        let d = dist2.sqrt().max(0.001);
        m.vx = dx/d * 0.03; m.vz = dz/d * 0.03;
        m.yaw = (dx.atan2(-dz) as f32).to_degrees();
    } else {
        // wander simple
        m.vx *= 0.8; m.vz *= 0.8;
    }
    // gravity
    m.vy -= 0.08;
    // move (simple, no full AABB)
    let nx = m.x + m.vx; let nz = m.z + m.vz; let ny = m.y + m.vy;
    let below = world.get_block(nx.floor() as i32, (ny-0.01).floor() as i32, nz.floor() as i32).unwrap_or(0);
    if below != 0 && m.vy <= 0.0 { m.y = (ny.floor()) + 1.0; m.vy = 0.0; } else { m.y = ny; }
    let bx = world.get_block(nx.floor() as i32, m.y.floor() as i32, nz.floor() as i32).unwrap_or(0);
    if bx == 0 { m.x = nx; m.z = nz; } else { m.vx=0.0; m.vz=0.0; }
    if m.health <= 0 { m.dead = true; }
}

pub fn attack_player(m:&Mob, player_x:f64, player_y:f64, player_z:f64) -> i32 {
    if !m.is_hostile() || m.dead { return 0; }
    let dx=m.x-player_x; let dy=m.y-player_y; let dz=m.z-player_z;
    if dx*dx+dy*dy+dz*dz < 2.0*2.0 { 2 } else { 0 }
}

pub fn mob_drop(kind: MobKind) -> Option<(u16,u8)> {
    match kind {
        MobKind::Pig => Some((319,1)), // raw pork
        MobKind::Zombie => Some((288,1)), // feather
        MobKind::Cow => Some((334,1)), // leather
        MobKind::Sheep => Some((35,1)), // wool
        MobKind::Chicken => Some((288,1)), // feather
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    #[test]
    fn spawn_and_basic_ai() {
        let mut w = World::new();
        let mut c = Chunk::new(0,0);
        for x in 0..16 { for z in 0..16 { c.set_block_id(x,40,z,2).unwrap(); for y in 0..40 { c.set_block_id(x,y,z,3).unwrap(); } } }
        w.put_chunk(c);
        let mut m = spawn_basic(&w,1,8,8,false).unwrap();
        assert_eq!(m.kind, MobKind::Zombie);
        let x0=m.x;
        for _ in 0..40 { tick_mob(&mut m, &w, 0.0, 41.0, 0.0); }
        assert!(m.x < x0); // moved toward player
    }
    #[test]
    fn zombie_attacks() {
        let m = Mob::new(1, MobKind::Zombie, 0.0, 0.0, 0.0);
        assert_eq!(attack_player(&m, 0.5, 0.0, 0.0), 2);
        let p = Mob::new(2, MobKind::Pig, 0.0,0.0,0.0);
        assert_eq!(attack_player(&p,0.5,0.0,0.0),0);
    }
}
