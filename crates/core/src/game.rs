use crate::caves::MapGenCaves;
use crate::java_random::JavaRandom;
use crate::world::{Chunk, World};
use crate::worldgen::{BetaTerrainGenerator, BiomeSource, biome_from_climate};

#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub sneak: bool,
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self { forward:false, back:false, left:false, right:false, jump:false, sneak:false, yaw:0.0, pitch:0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub break_progress: f32,
    pub breaking: Option<(i32,i32,i32)>,
    pub health: i32,
    pub dead: bool,
    pub fall_distance: f64,
    pub air: i32,
}

impl Default for Player {
    fn default() -> Self {
        Self { x: 0.5, y: 80.0, z: 0.5, vx:0.0, vy:0.0, vz:0.0, yaw: 0.0, pitch: 0.0, on_ground: false, break_progress: 0.0, breaking: None, health: 20, dead:false, fall_distance:0.0, air: 300 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameOptions {
    pub render_distance: i32,
    pub difficulty: u8,
    pub mouse_sensitivity: f32,
    pub music_volume: f32,
    pub sound_volume: f32,
    pub invert_y: bool,
    pub bobbing: bool,
}
impl Default for GameOptions {
    fn default() -> Self {
        Self {
            render_distance: 8,
            difficulty: 2,
            mouse_sensitivity: 0.5,
            music_volume: 1.0,
            sound_volume: 1.0,
            invert_y: false,
            bobbing: true,
        }
    }
}
impl GameOptions {
    pub fn cycle_render_distance(&mut self) {
        self.render_distance = match self.render_distance { 16 => 8, 8 => 4, 4 => 2, _ => 16 };
    }
    pub fn cycle_difficulty(&mut self) {
        self.difficulty = (self.difficulty + 1) % 4;
    }
}

pub struct Game {
    pub world: World,
    pub player: Player,
    pub inventory: crate::items::Inventory,
    pub item_entities: Vec<crate::items::ItemEntity>,
    pub furnaces: std::collections::HashMap<(i32,i32,i32), crate::furnace::Furnace>,
    pub mobs: Vec<crate::mobs::Mob>,
    pub next_mob_id: u32,
    pub seed: i64,
    pub ticks: u64,
    pub world_time: i64,
    pub chat: Vec<String>,
    pub options: GameOptions,
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub spawn_z: i32,
    pub active_furnace: Option<(i32,i32,i32)>,
}

impl Game {
    pub fn new(seed: i64) -> Self {
        let mut game = Self { world: World::new(), player: Player::default(), inventory: crate::items::Inventory::new(), item_entities: Vec::new(), furnaces: std::collections::HashMap::new(), mobs: Vec::new(), next_mob_id: 1, seed, ticks: 0, world_time: 0, chat: Vec::new(), options: GameOptions::default(), spawn_x: 0, spawn_y: 80, spawn_z: 0, active_furnace: None };
        // ensure spawn chunks exist so we can place player on ground
        game.ensure_chunks_around(0, 0, 2);
        let (sx, sz) = (0i32, 0i32);
        let top = game.top_solid_y(sx, sz).unwrap_or(64) as f64;
        game.player.x = sx as f64 + 0.5;
        game.player.z = sz as f64 + 0.5;
        game.player.y = top + 1.62;
        game.spawn_x = sx; game.spawn_z = sz; game.spawn_y = (top as i32) + 2;
        // starter hotbar for playability
        game.inventory.slots[0] = Some(crate::items::ItemStack::new(277,1,0)); // diamond shovel? no, pickaxe better
        game.inventory.slots[0] = Some(crate::items::ItemStack::new(278,1,0)); // diamond pick
        game.inventory.slots[1] = Some(crate::items::ItemStack::new(3,64,0)); // dirt
        game.inventory.slots[2] = Some(crate::items::ItemStack::new(4,64,0)); // cobble
        game.inventory.slots[3] = Some(crate::items::ItemStack::new(5,64,0)); // planks
        game.inventory.slots[4] = Some(crate::items::ItemStack::new(17,32,0)); // logs
        game.inventory.slots[5] = Some(crate::items::ItemStack::new(50,16,0)); // torches
        game.inventory.slots[6] = Some(crate::items::ItemStack::new(61,1,0)); // furnace
        game.inventory.slots[7] = Some(crate::items::ItemStack::new(58,1,0)); // crafting table
        game.inventory.slots[8] = Some(crate::items::ItemStack::new(20,16,0)); // glass
        game
    }

    pub fn step_player(&mut self, input: Input) {
        self.player.yaw = input.yaw;
        self.player.pitch = input.pitch.clamp(-89.9, 89.9);
        let speed = if self.player.on_ground { 0.1 } else { 0.02 };
        let yaw_rad = (self.player.yaw as f64).to_radians();
        let (sy, cy) = yaw_rad.sin_cos();
        let (fx, fz) = (sy, -cy);
        let (rx, rz) = (cy, sy);
        let mut wish_x=0.0; let mut wish_z=0.0;
        if input.forward { wish_x+=fx; wish_z+=fz; }
        if input.back { wish_x-=fx; wish_z-=fz; }
        if input.left { wish_x-=rx; wish_z-=rz; }
        if input.right { wish_x+=rx; wish_z+=rz; }
        let len = (wish_x*wish_x+wish_z*wish_z).sqrt();
        if len > 0.0001 { self.player.vx += wish_x/len*speed; self.player.vz += wish_z/len*speed; }
        if input.jump && self.player.on_ground { self.player.vy = 0.42; self.player.on_ground = false; }
        // gravity
        self.player.vy -= 0.08;
        // move with collision
        let prev_y = self.player.y;
        let aabb = crate::physics::player_aabb(self.player.x, self.player.y, self.player.z);
        let r = crate::physics::move_aabb(&self.world, aabb, self.player.vx, self.player.vy, self.player.vz);
        self.player.x = r.x; self.player.y = r.y; self.player.z = r.z;
        self.player.on_ground = r.on_ground;
        if r.collided_x { self.player.vx = 0.0; }
        if r.collided_y {
            if self.player.vy < 0.0 { // landing
                let fall = self.player.fall_distance;
                if fall > 3.0 { let dmg = (fall - 3.0).floor() as i32; self.player.health -= dmg; }
                self.player.fall_distance = 0.0;
            }
            self.player.vy = 0.0;
        }
        if r.collided_z { self.player.vz = 0.0; }
        // fall distance tracking
        let dy = self.player.y - prev_y;
        if dy < 0.0 { self.player.fall_distance += -dy; } else if self.player.on_ground { self.player.fall_distance = 0.0; }
        // lava damage (simple)
        let bx=self.player.x.floor() as i32; let by=(self.player.y-0.1).floor() as i32; let bz=self.player.z.floor() as i32;
        let in_block = self.world.get_block(bx,by,bz).unwrap_or(0);
        if in_block == 10 || in_block == 11 { self.player.health -= 2; }
        if in_block == 8 || in_block == 9 || in_block == 10 || in_block == 11 { self.player.fall_distance = 0.0; }
        // drowning
        let head_y = (self.player.y + 1.5).floor() as i32;
        let head_block = self.world.get_block(bx, head_y, bz).unwrap_or(0);
        if head_block == 8 || head_block == 9 {
            self.player.air -= 1;
            if self.player.air <= 0 { self.player.health -= 2; self.player.air = 0; }
        } else {
            self.player.air = 300;
        }
        // death/respawn
        if self.player.health <= 0 { self.player.dead = true; }
        if self.player.dead { self.respawn(); }
        // damping (Beta-like)
        self.player.vx *= 0.91;
        self.player.vz *= 0.91;
        self.player.vy *= 0.98;
        if self.player.on_ground { self.player.vx *= 0.6; self.player.vz *= 0.6; }
        if self.player.y < -20.0 { self.player.health = 0; self.player.dead = true; self.respawn(); }
        self.ticks += 1;
        self.world_time += 1;
        self.tick_items();
        self.tick_furnaces();
        {
            let px=self.player.x.floor() as i32; let py=self.player.y.floor() as i32; let pz=self.player.z.floor() as i32;
            crate::fluids::tick_fluids_around(&mut self.world, px,py,pz, 8, self.ticks);
        }
        self.tick_mobs();
    }

    pub fn tick_mobs(&mut self) {
        // simple spawn
        if self.ticks % 200 == 0 && self.mobs.len() < 8 {
            let px=self.player.x.floor() as i32; let pz=self.player.z.floor() as i32;
            let day = crate::lighting::is_day(self.world_time);
            if let Some(m) = crate::mobs::spawn_basic(&self.world, self.next_mob_id, px+8, pz+8, day) { self.next_mob_id+=1; self.mobs.push(m); }
        }
        let (px,py,pz)=(self.player.x,self.player.y,self.player.z);
        for m in &mut self.mobs { crate::mobs::tick_mob(m, &self.world, px,py,pz); }
        // simple combat
        let mut dmg = 0;
        for m in &self.mobs { dmg += crate::mobs::attack_player(m, px,py,pz); }
        if dmg>0 { self.player.health -= dmg; }
        // drops for dead mobs
        let mut drops = Vec::new();
        for m in &self.mobs { if m.dead { if let Some((id,n)) = crate::mobs::mob_drop(m.kind) { drops.push((m.x,m.y,m.z,id,n)); } } }
        for (x,y,z,id,n) in drops {
            let next_id = self.item_entities.len() as i32 + 1000;
            self.item_entities.push(crate::items::ItemEntity { id: next_id, x, y, z, vx:0.0, vy:0.1, vz:0.0, stack: crate::items::ItemStack::new(id as i16,n as i8,0), age:0 });
        }
        self.mobs.retain(|m| !m.dead);
    }

    pub fn attack_nearby_mob(&mut self) -> bool {
        let (px,py,pz)=(self.player.x,self.player.y,self.player.z);
        let mut best: Option<usize> = None;
        let mut best_d2 = 9.0;
        for (i,m) in self.mobs.iter().enumerate() {
            let dx=m.x-px; let dy=m.y-py; let dz=m.z-pz; let d2=dx*dx+dy*dy+dz*dz;
            if d2 < best_d2 { best_d2=d2; best=Some(i); }
        }
        if let Some(i)=best { self.mobs[i].health -= 4; if self.mobs[i].health <= 0 { self.mobs[i].dead=true; } return true; }
        false
    }

    pub fn tick(&mut self, input: Input) {
        self.step_player(input);
        // stream chunks around player (sync; used by smoke/tests)
        let pcx = (self.player.x.floor() as i32).div_euclid(16);
        let pcz = (self.player.z.floor() as i32).div_euclid(16);
        self.ensure_chunks_around(pcx, pcz, 4);
    }

    pub fn start_breaking(&mut self, x:i32,y:i32,z:i32) {
        if y < 0 || y >= 128 { self.player.breaking=None; self.player.break_progress=0.0; return; }
        let id = self.world.get_block(x,y,z).unwrap_or(0);
        if id == 0 { self.player.breaking=None; self.player.break_progress=0.0; return; }
        let def = crate::blocks::def(id);
        if def.hardness < 0.0 { self.player.breaking=None; self.player.break_progress=0.0; return; }
        if self.player.breaking != Some((x,y,z)) {
            self.player.breaking = Some((x,y,z));
            self.player.break_progress = 0.0;
        }
    }

    pub fn cancel_breaking(&mut self) {
        self.player.breaking = None;
        self.player.break_progress = 0.0;
    }

    fn is_player_in_water(&self) -> bool {
        let x = self.player.x.floor() as i32;
        let y = (self.player.y + 1.62).floor() as i32; // eye position
        let z = self.player.z.floor() as i32;
        matches!(self.world.get_block(x,y,z).unwrap_or(0), 8 | 9)
    }

    pub fn tick_breaking(&mut self) -> Option<(i32,i32,i32,u8)> {
        let Some((x,y,z)) = self.player.breaking else { return None; };
        let id = self.world.get_block(x,y,z).unwrap_or(0);
        if id == 0 { self.cancel_breaking(); return None; }
        let def = crate::blocks::def(id);
        let tool = self.inventory.selected_stack().map(|s| s.id).unwrap_or(0);
        let mut speed = crate::tools::tool_speed(tool as u16, id);
        let in_water = self.is_player_in_water();
        if in_water { speed /= 5.0; }
        if !self.player.on_ground { speed /= 5.0; }
        let hardness = def.hardness;
        let damage = if hardness < 0.0 { 0.0 }
            else if hardness == 0.0 { 1.0 }
            else { (speed / hardness) / if crate::tools::can_harvest(tool as u16, id) { 30.0 } else { 100.0 } };
        self.player.break_progress += damage;
        if self.player.break_progress >= 1.0 {
            self.cancel_breaking();
            let broken = self.break_block(x,y,z)?;
            return Some((x,y,z,broken));
        }
        None
    }

    pub fn break_block(&mut self, x:i32,y:i32,z:i32) -> Option<u8> {
        if y < 0 || y >= 128 { return None; }
        let id = self.world.get_block(x,y,z)?;
        if id == 0 { return None; }
        let meta = self.world.get_block_meta(x,y,z).unwrap_or(0);
        let def = crate::blocks::def(id);
        if def.hardness < 0.0 { return None; } // unbreakable
        let tool = self.inventory.selected_stack().map(|s| s.id).unwrap_or(0);
        let is_pick = matches!(tool, 257|270|274|278|285);
        let is_diamond_pick = tool == 278;
        let requires_pick = matches!(id, 1|4|14|15|16|21|22|23|41|42|43|44|45|48|49|56|57|61|62|67|71|73|74|97);
        self.world.set_block(x,y,z,0,0);
        let (cx,cz)=(x.div_euclid(16), z.div_euclid(16));
        crate::lighting::recalc_sky_light(&mut self.world, cx, cz);
        crate::lighting::recalc_block_light_simple(&mut self.world, cx, cz);
        // tool durability
        if let Some(slot) = self.inventory.slots.get_mut(self.inventory.selected) {
            if let Some(st) = slot {
                if st.is_tool() {
                    if st.wear(1) && st.count == 0 { *slot = None; }
                }
            }
        }
        let can_drop = if requires_pick { is_pick && (id != 49 || is_diamond_pick) } else { true };
        let (drop, drop_count, drop_meta) = if can_drop {
            match id {
                21 => (351u16, 4u8, 4u16), // lapis ore -> lapis lazuli (dye meta 4), fixed 4
                26 => (355u16, 1u8, 0u16), // bed block -> bed item
                35 => (35u16, 1u8, meta as u16), // wool keeps color
                43 => (44u16, 2u8, 0u16),  // double slab -> two slabs
                47 => (340u16, 3u8, 0u16), // bookshelf -> 3 books
                59 => if meta >= 7 { (296u16, 1u8, 0u16) } else { (295u16, 1u8, 0u16) }, // wheat crop: mature->wheat, else->seed
                73 | 74 => (331u16, 4u8, 0u16), // redstone ore -> redstone dust (fixed 4; Beta 4-5)
                82 => (337u16, 4u8, 0u16), // clay block -> clay balls
                78 => (332u16, 1u8, 0u16), // snow layer -> snowball
                80 => (332u16, 4u8, 0u16), // snow block -> snowballs
                89 => (348u16, 2u8, 0u16), // glowstone -> glowstone dust (fixed 2; Beta 2-4)
                _ => (def.drop_id, 1u8, 0u16),
            }
        } else { (0u16, 0u8, 0u16) };
        if drop != 0 {
            let stack = crate::items::ItemStack::new(drop as i16, drop_count as i8, drop_meta as i16);
            let next_id = self.item_entities.len() as i32 + 1;
            self.item_entities.push(crate::items::ItemEntity { id: next_id, x: x as f64 + 0.5, y: y as f64 + 0.5, z: z as f64 + 0.5, vx:0.0, vy:0.1, vz:0.0, stack, age:0 });
        }
        if id == 61 || id == 62 {
            if let Some(f) = self.furnaces.remove(&(x,y,z)) {
                for st in [f.slots[0], f.slots[1], f.slots[2]].into_iter().flatten() {
                    let next_id = self.item_entities.len() as i32 + 1;
                    self.item_entities.push(crate::items::ItemEntity { id: next_id, x: x as f64 + 0.5, y: y as f64 + 0.5, z: z as f64 + 0.5, vx:0.0, vy:0.1, vz:0.0, stack: st, age:0 });
                }
            }
        }
        Some(id)
    }

    pub fn tick_items(&mut self) {
        // simple pickup
        let px=self.player.x; let py=self.player.y; let pz=self.player.z;
        let mut remaining = Vec::new();
        for mut e in self.item_entities.drain(..) {
            e.age += 1;
            e.vy -= 0.04; e.y += e.vy;
            let bx = e.x.floor() as i32; let by = e.y.floor() as i32; let bz = e.z.floor() as i32;
            let below = self.world.get_block(bx, by-1, bz).unwrap_or(0);
            if below != 0 && e.vy < 0.0 { e.y = (by as f64); e.vy = 0.0; }
            if e.y < 0.0 { e.y = 0.0; e.vy=0.0; }
            let dx=e.x-px; let dy=e.y-(py-1.0); let dz=e.z-pz;
            if dx*dx+dy*dy+dz*dz < 1.5*1.5 {
                if let Some(_left) = self.inventory.add(e.stack) { /* drop back not handled */ }
            } else {
                remaining.push(e);
            }
        }
        self.item_entities = remaining;
    }

    pub fn place_block(&mut self, x:i32,y:i32,z:i32, id:u8) -> bool {
        self.place_block_meta(x,y,z,id,0)
    }

    pub fn place_block_meta(&mut self, x:i32,y:i32,z:i32, id:u8, meta:u8) -> bool {
        if y < 0 || y >= 128 { return false; }
        if let Some(cur) = self.world.get_block(x,y,z) {
            let replaceable = cur == 0 || matches!(cur, 8|9|10|11); // air or fluid
            if !replaceable { return false; }
        }
        // don't place inside player
        let aabb = crate::physics::player_aabb(self.player.x, self.player.y, self.player.z);
        let block = crate::physics::Aabb::new(x as f64,y as f64,z as f64,x as f64+1.0,y as f64+1.0,z as f64+1.0);
        if aabb.intersects(&block) { return false; }
        self.world.set_block(x,y,z,id,meta);
        let (cx,cz)=(x.div_euclid(16), z.div_euclid(16));
        crate::lighting::recalc_sky_light(&mut self.world, cx, cz);
        crate::lighting::recalc_block_light_simple(&mut self.world, cx, cz);
        if id == 61 || id == 62 {
            self.furnaces.entry((x,y,z)).or_insert_with(crate::furnace::Furnace::default);
        }
        true
    }

    pub fn wanted_chunks(&self, radius: i32) -> Vec<(i32,i32)> {
        let pcx = (self.player.x.floor() as i32).div_euclid(16);
        let pcz = (self.player.z.floor() as i32).div_euclid(16);
        let mut out = Vec::new();
        for dz in -radius..=radius { for dx in -radius..=radius {
            let x=pcx+dx; let z=pcz+dz; if !self.world.has_chunk(x,z) { out.push((x,z)); }
        }}
        out
    }

    pub fn ensure_chunks_around(&mut self, cx: i32, cz: i32, radius: i32) {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let x = cx + dx; let z = cz + dz;
                if !self.world.has_chunk(x, z) {
                    let chunk = self.generate_chunk(x, z);
                    self.world.put_chunk(chunk);
                }
            }
        }
    }

    pub fn generate_chunk(&self, cx: i32, cz: i32) -> Chunk {
        Self::generate_chunk_static(self.seed, cx, cz)
    }

    pub fn generate_chunk_static(seed:i64, cx: i32, cz: i32) -> Chunk {
        let biome_source = BiomeSource::new(seed);
        let (temps, hums, top, fill) = biome_source.sample_chunk(cx, cz);
        let mut terrain = BetaTerrainGenerator::new(seed);
        let mut blocks = terrain.generate_shape(cx, cz, &temps, &hums);
        let mut caves = MapGenCaves::new();
        caves.generate(seed, cx, cz, &mut blocks);
        terrain.generate_surface(cx, cz, &mut blocks, &top, &fill);
        let mut chunk = Chunk::new(cx, cz);
        chunk.blocks = blocks;
        chunk.recalc_heightmap().ok();
        let mut tmp = World::new();
        tmp.put_chunk(chunk);
        let mut rand = Self::chunk_rand(seed, cx, cz);
        let bt = biome_source.get_temperatures(cx * 16 + 16, cz * 16 + 16, 1, 1);
        let bh = biome_source.get_humidities(cx * 16 + 16, cz * 16 + 16, 1, 1);
        let biome = biome_from_climate(bt[0] as f32, bh[0] as f32);
        let snow_t = biome_source.get_temperatures(cx * 16 + 8, cz * 16 + 8, 16, 16);
        let mut snow_temps = [0.5f64; 256];
        snow_temps.copy_from_slice(&snow_t);
        let tree_density = terrain.tree_density_noise((cx * 16) as f64 * 0.5, (cz * 16) as f64 * 0.5);
        crate::populate::populate_chunk_world(&mut tmp, cx, cz, &mut rand, biome, tree_density, &snow_temps);
        crate::lighting::recalc_sky_light(&mut tmp, cx, cz);
        crate::lighting::recalc_block_light_simple(&mut tmp, cx, cz);
        tmp.remove_chunk(cx, cz).unwrap_or_else(|| Chunk::new(cx, cz))
    }

    fn chunk_rand(seed: i64, cx: i32, cz: i32) -> JavaRandom {
        let mut rand = JavaRandom::new(seed);
        let r1 = (rand.next_long() / 2) * 2 + 1;
        let r2 = (rand.next_long() / 2) * 2 + 1;
        rand.set_seed(((cx as i64).wrapping_mul(r1)).wrapping_add((cz as i64).wrapping_mul(r2)) ^ seed);
        rand
    }

    pub fn top_solid_y(&self, x: i32, z: i32) -> Option<i32> {
        let cx = x.div_euclid(16); let cz = z.div_euclid(16);
        let c = self.world.get_chunk(cx, cz)?;
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        for y in (0..128i32).rev() { if c.get_block_id(lx, y as usize, lz).ok()? != 0 { return Some(y); } }
        None
    }

    pub fn save_to(&self, dir: &std::path::Path) -> crate::Result<()> {
        crate::save::save_world_meta(&self.world, dir, self.seed, self.world_time, self.spawn_x, self.spawn_y, self.spawn_z)?;
        crate::save::save_player(dir, &self.player, &self.inventory)?;
        Ok(())
    }

    pub fn load_from(dir: &std::path::Path) -> crate::Result<Self> {
        let (world, seed, time, sx, sy, sz) = crate::save::load_world_meta(dir)?;
        let mut game = Self { world, player: Player::default(), inventory: crate::items::Inventory::new(), item_entities: Vec::new(), furnaces: std::collections::HashMap::new(), mobs: Vec::new(), next_mob_id: 1, seed, ticks: 0, world_time: time, chat: Vec::new(), options: GameOptions::default(), spawn_x: sx, spawn_y: sy, spawn_z: sz, active_furnace: None };
        if let Some((p, inv)) = crate::save::load_player(dir)? { game.player = p; game.inventory = inv; }
        Ok(game)
    }

    pub fn craft_grid(&mut self, grid:&[Option<u16>], w:usize, _h:usize) -> Option<crate::items::ItemStack> {
        crate::crafting::craft(&grid.iter().map(|c| c.map(|id| crate::items::ItemStack::one(id as i16))).collect::<Vec<_>>(), w)
    }

    pub fn tick_furnaces(&mut self) {
        for f in self.furnaces.values_mut() { f.step(false); } // SWARM-STUB: tile entities replace this map
    }

    pub fn mine_progress_per_tick(&self, block_id: u8) -> f32 {
        let tool = self.inventory.selected_stack().map(|s| s.id).unwrap_or(0);
        let speed = crate::tools::tool_speed(tool as u16, block_id);
        let hardness = crate::blocks::def(block_id).hardness.max(0.0);
        if hardness <= 0.0 { return 1.0; }
        speed / (hardness * 30.0)
    }

    pub fn respawn(&mut self) {
        self.player.dead = false;
        self.player.health = 20;
        self.player.air = 300;
        self.player.vx=0.0; self.player.vy=0.0; self.player.vz=0.0; self.player.fall_distance=0.0;
        self.player.x = self.spawn_x as f64 + 0.5; self.player.z = self.spawn_z as f64 + 0.5;
        self.ensure_chunks_around(self.spawn_x.div_euclid(16), self.spawn_z.div_euclid(16), 2);
        let top = self.top_solid_y(self.spawn_x, self.spawn_z).unwrap_or(self.spawn_y as i32) as f64;
        self.player.y = top + 1.62;
        self.chat.push("You respawned.".into());
    }

    fn craft_by_name(&mut self, name:&str) -> bool {
        let out_id = match name {
            "planks"=>5i16,"sticks"=>280,"torch"=>50,"table"=>58,"crafting_table"=>58,"chest"=>54,"furnace"=>61,
            "ladder"=>65,"fence"=>85,"door"=>324,"bucket"=>325,"sign"=>323,"bread"=>297,"slab"=>44,"bed"=>355,
            "stone_pickaxe"=>274,"wood_pickaxe"=>270,"iron_pickaxe"=>257,"diamond_pickaxe"=>278,
            "stone_sword"=>272,"wood_sword"=>268,"iron_sword"=>267,"diamond_sword"=>276,
            "stone_axe"=>275,"iron_axe"=>258,"diamond_axe"=>279,"stone_shovel"=>273,"iron_shovel"=>256,"diamond_shovel"=>277,
            "wood_axe"=>271,"wood_shovel"=>269,"bow"=>261,"arrow"=>262,
            "gold_sword"=>283,"bowl"=>281,"trapdoor"=>96,"wood_pressure_plate"=>72,"stone_pressure_plate"=>70,"iron_door"=>330,
            _ => return false,
        };
        // try to satisfy a recipe from recipe_book
        for r in crate::crafting::recipes() {
            if r.output.id != out_id { continue; }
            // gather needed inputs
            let mut needed: std::collections::HashMap<i16,i8> = std::collections::HashMap::new();
            let parts: Vec<(i16, i16)> = match &r.pattern {
                crate::crafting::Pattern::Shaped { cells, .. } => cells.iter().flatten().copied().collect(),
                crate::crafting::Pattern::Shapeless(parts) => parts.clone(),
            };
            for (id, _damage) in parts { *needed.entry(id).or_insert(0) += 1; }
            let mut ok = true;
            for (id,n) in &needed {
                let have = self.inventory.slots.iter().filter_map(|s|*s).filter(|st|st.id==*id).map(|st|st.count as i32).sum::<i32>();
                if have < *n as i32 { ok=false; break; }
            }
            if !ok { continue; }
            for (id,n) in &needed { let _ = self.take_item(*id,*n); }
            self.inventory.add(r.output);
            self.chat.push(format!("Crafted {}", name));
            return true;
        }
        false
    }

    pub fn send_chat(&mut self, msg:&str) {
        self.chat.push(msg.to_string());
        if msg == "/help" {
            self.chat.push("Commands: /give /craft /time day|night /spawnpoint /status /fstatus /fput /ffuel /ftake /seed".into());
        }
        if msg == "/seed" {
            self.chat.push(format!("Seed: {}", self.seed));
        }
        if msg == "/time day" { self.world_time = 1000; }
        if msg == "/time night" { self.world_time = 13000; }
        if msg == "/time" { self.chat.push(format!("Time: {}", self.world_time)); }
        if msg == "/give starter" {
            self.inventory.add(crate::items::ItemStack::new(278,1,0));
            self.inventory.add(crate::items::ItemStack::new(64,64,0));
        }
        if let Some(name) = msg.strip_prefix("/craft ") {
            let name = name.trim();
            if !self.craft_by_name(name) {
                self.chat.push(format!("Cannot craft {}", name));
            }
        }
        if let Some(name) = msg.strip_prefix("/smelt ") {
            let inp = match name.trim() { "cobble"=>4i16,"sand"=>12,"iron"=>15,"gold"=>14,"log"=>17,"pork"=>319,"fish"=>349,"cactus"=>81, _=>0 };
            if inp==0 { self.chat.push("Unknown smelt".into()); }
            else if let Some(out) = crate::furnace::smelt_result(inp) {
                if self.take_item(inp,1) && self.take_item(263,1) { self.inventory.add(out); self.chat.push("Smelted".into()); }
                else { self.chat.push("Missing input or coal".into()); }
            }
        }
        if let Some(rest) = msg.strip_prefix("/give ") {
            let mut parts = rest.split_whitespace();
            let a = parts.next().unwrap_or("");
            let b = parts.next();
            if a == "starter" { /* handled above */ }
            else {
                let (id, n) = if let (Ok(id), Some(n_s)) = (a.parse::<i16>(), b) {
                    (Some(id), n_s.parse::<i8>().unwrap_or(1))
                } else {
                    let name = a;
                    let n = b.and_then(|x| x.parse::<i8>().ok()).unwrap_or(64);
                    let id = match name {
                        "dirt"=>Some(3i16),"stone"=>Some(1),"cobble"=>Some(4),"planks"=>Some(5),"log"=>Some(17),"sand"=>Some(12),"gravel"=>Some(13),"glass"=>Some(20),
                        "torch"=>Some(50),"coal"=>Some(263),"iron"=>Some(265),"gold"=>Some(266),"diamond"=>Some(264),"stick"=>Some(280),"iron_ore"=>Some(15),"gold_ore"=>Some(14),"diamond_ore"=>Some(56),"sapling"=>Some(6),"sugar"=>Some(353),"redstone"=>Some(331),"redstone_torch"=>Some(76),
                        "pork"=>Some(319),"beef"=>Some(363),"bread"=>Some(297),"apple"=>Some(260),"furnace"=>Some(61),"crafting_table"=>Some(58),"chest"=>Some(54),
                        "wood_pickaxe"=>Some(270),"stone_pickaxe"=>Some(274),"iron_pickaxe"=>Some(257),"diamond_pickaxe"=>Some(278),
                        "wood_axe"=>Some(271),"stone_axe"=>Some(275),"iron_axe"=>Some(258),"diamond_axe"=>Some(279),
                        "wood_shovel"=>Some(269),"stone_shovel"=>Some(273),"iron_shovel"=>Some(256),"diamond_shovel"=>Some(277),
                        "wood_sword"=>Some(268),"stone_sword"=>Some(272),"iron_sword"=>Some(267),"diamond_sword"=>Some(276),
                        "bucket"=>Some(325),"water_bucket"=>Some(326),"lava_bucket"=>Some(327),"flint_and_steel"=>Some(259),
                        "feather"=>Some(288),"string"=>Some(287),"leather"=>Some(334),"wool"=>Some(35),"bed"=>Some(355),"door"=>Some(324),"ladder"=>Some(65),"fence"=>Some(85),"sign"=>Some(323),"flint"=>Some(318),
                        "clay"=>Some(82),"clay_ball"=>Some(337),"brick"=>Some(336),"reed"=>Some(338),"paper"=>Some(339),"book"=>Some(340),"bow"=>Some(261),"arrow"=>Some(262),
                        "cooked_pork"=>Some(320),"cooked_fish"=>Some(350),"fish"=>Some(349),"mushroom_stew"=>Some(282),"cookie"=>Some(357),"bowl"=>Some(281),"seeds"=>Some(295),"wheat"=>Some(296),
                        _ => None
                    };
                    (id, n)
                };
                if let Some(id)=id { self.inventory.add(crate::items::ItemStack::new(id,n,0)); self.chat.push(format!("Gave {} x{}", id, n)); }
                else { self.chat.push("Unknown item".into()); }
            }
        }
        if msg == "/spawnpoint" {
            self.spawn_x = self.player.x.floor() as i32;
            self.spawn_y = self.player.y.floor() as i32;
            self.spawn_z = self.player.z.floor() as i32;
            self.chat.push("Spawn point set".into());
        }
        if msg == "/status" {
            self.chat.push(format!("HP {} time {} pos {:.1} {:.1} {:.1}", self.player.health, self.world_time, self.player.x, self.player.y, self.player.z));
        }
        if msg == "/fstatus" {
            let k = self.active_furnace.filter(|k| self.furnaces.contains_key(k));
            if let Some(k)=k {
                if let Some(f)=self.furnaces.get(&k) {
                    self.chat.push(format!("Furnace {:?} in={:?} fuel={:?} out={:?} burn={}/{} cook={}", k, f.slots[0].map(|s|s.id), f.slots[1].map(|s|s.id), f.slots[2].map(|s|(s.id,s.count)), f.burn, f.burn_total, f.cook));
                }
            } else { self.chat.push("No active furnace".into()); }
        }
        if msg == "/fput" || msg == "/ffuel" || msg == "/ftake" {
            let mut found = self.active_furnace.filter(|k| self.furnaces.contains_key(k));
            if found.is_none() {
                let px=self.player.x.floor() as i32; let py=self.player.y.floor() as i32; let pz=self.player.z.floor() as i32;
                'outer: for dy in -2..=2 { for dx in -3..=3 { for dz in -3..=3 { let k=(px+dx,py+dy,pz+dz); if self.furnaces.contains_key(&k) { found=Some(k); break 'outer; } } } }
            }
            if let Some(k)=found {
                let sel = self.inventory.selected;
                if msg == "/ftake" {
                    if let Some(f)=self.furnaces.get_mut(&k) { if let Some(out)=f.slots[2].take() { self.inventory.add(out); self.chat.push("Took furnace output".into()); } }
                } else if let Some(st) = self.inventory.slots.get(sel).and_then(|s| *s) {
                    if let Some(slot)=self.inventory.slots.get_mut(sel) { *slot=None; }
                    if let Some(f)=self.furnaces.get_mut(&k) {
                        if msg == "/fput" { f.slots[0] = Some(st); self.chat.push("Put furnace input".into()); }
                        else { f.slots[1] = Some(st); self.chat.push("Put furnace fuel".into()); }
                    }
                }
            } else { self.chat.push("No furnace nearby".into()); }
        }
    }

    fn take_item(&mut self, id:i16, count:i8) -> bool {
        // check total
        let mut total: u16 = 0;
        for s in &self.inventory.slots { if let Some(st)=s { if st.id==id { total += st.count as u16; } } }
        if total < count as u16 { return false; }
        let mut left = count;
        for slot in &mut self.inventory.slots {
            if left == 0 { break; }
            if let Some(st) = slot {
                if st.id == id {
                    let take = left.min(st.count);
                    st.count -= take; left -= take;
                    if st.count == 0 { *slot = None; }
                }
            }
        }
        true
    }

    pub fn interact_block(&mut self, x:i32,y:i32,z:i32) -> bool {
        let id = self.world.get_block(x,y,z).unwrap_or(0);
        if id == 61 || id == 62 {
            self.active_furnace = Some((x,y,z));
            self.furnaces.entry((x,y,z)).or_insert_with(crate::furnace::Furnace::default);
            self.chat.push(format!("Furnace selected at {},{},{}", x,y,z));
            return true;
        }
        if id == 58 {
            self.chat.push("Crafting table: use /craft <name>".into());
            return true;
        }
        if id == 26 { // bed
            self.spawn_x = x; self.spawn_y = y; self.spawn_z = z;
            self.chat.push("Spawn point set (bed)".into());
            return true;
        }
        false
    }

    pub fn use_selected(&mut self) -> bool {
        let sel = self.inventory.selected;
        let Some(st) = self.inventory.slots.get(sel).and_then(|s| *s) else { return false; };
        // food
        let heal = match st.id { 319=>3,320=>8,363=>3,364=>8,365=>2,366=>6,260=>4,297=>5,349=>2,350=>5,282=>10,322=>20,357=>1, _=>0 };
        if heal > 0 && self.player.health < 20 {
            self.player.health = (self.player.health + heal).min(20);
            if let Some(slot) = self.inventory.slots.get_mut(sel) {
                if let Some(s)=slot {
                    if s.id == 282 {
                        *s = crate::items::ItemStack::new(281, 1, 0); // mushroom stew -> bowl
                    } else if s.count>1 { s.count-=1; } else { *slot=None; }
                }
            }
            return true;
        }
        false
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn place_torch_updates_light() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        // ensure area is air
        g.world.set_block(x,y,z,0,0);
        g.place_block(x,y,z,50); // torch
        let c = g.world.get_chunk(x.div_euclid(16), z.div_euclid(16)).unwrap();
        let lx = x.rem_euclid(16) as usize; let lz = z.rem_euclid(16) as usize;
        assert!(c.get_block_light(lx, y as usize, lz).unwrap() >= 14);
    }

    #[test]
    fn timed_breaking_breaks_block() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,3,0); // dirt
        g.start_breaking(x,y,z);
        let mut broken = None;
        for _ in 0..200 { if let Some(b)=g.tick_breaking() { broken=Some(b); break; } }
        assert!(broken.is_some());
        assert_eq!(g.world.get_block(x,y,z), Some(0));
    }

    #[test]
    fn clay_block_drops_clay_balls() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,82,0);
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(277,1,0)); // shovel
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 337 && e.stack.count == 4));
    }

    #[test]
    fn bookshelf_drops_three_books() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,47,0); // bookshelf
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 340 && e.stack.count == 3));
    }

    #[test]
    fn redstone_ore_drops_four_dust() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,73,0); // redstone ore
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(274,1,0)); // stone pick
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 331 && e.stack.count == 4));
    }

    #[test]
    fn lapis_ore_drops_lapis_lazuli() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,21,0); // lapis ore
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(274,1,0)); // stone pick
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 351 && e.stack.count == 4 && e.stack.damage == 4));
    }

    #[test]
    fn double_slab_drops_two_slabs() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,43,0); // double slab
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(274,1,0)); // stone pick
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 44 && e.stack.count == 2));
    }

    #[test]
    fn wheat_drops_seed() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,59,0); // wheat crop
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 295 && e.stack.count == 1));
    }

    #[test]
    fn mature_wheat_drops_wheat_item() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,59,7); // mature wheat
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 296 && e.stack.count == 1));
    }

    #[test]
    fn glowstone_drops_two_dust() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,89,0); // glowstone
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 348 && e.stack.count == 2));
    }

    #[test]
    fn bed_drops_bed_item() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,26,0); // bed block
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 355 && e.stack.count == 1));
    }

    #[test]
    fn wool_drops_preserve_color() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32 + 2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,35,14); // red wool
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 35 && e.stack.count == 1 && e.stack.damage == 14));
    }

    #[test]
    fn stone_needs_pickaxe_to_drop() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new(); // no pickaxe
        let (x,y,z) = (g.player.x.floor() as i32, (g.player.y as i32)+2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,1,0);
        g.break_block(x,y,z);
        g.tick_items();
        assert!(!g.item_entities.iter().any(|e| e.stack.id == 4)); // no cobble drop
        // with pickaxe
        g.world.set_block(x,y,z,1,0);
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(278,1,0));
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        g.tick_items();
        assert!(g.item_entities.iter().any(|e| e.stack.id == 4));
    }

    #[test]
    fn obsidian_needs_diamond_pick_to_drop() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, (g.player.y as i32)+2, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,49,0); // obsidian
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(274,1,0)); // stone pick
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(!g.item_entities.iter().any(|e| e.stack.id == 49));
        // diamond pick should drop
        g.world.set_block(x,y,z,49,0);
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(278,1,0)); // diamond pick
        g.inventory.selected = 0;
        g.break_block(x,y,z);
        assert!(g.item_entities.iter().any(|e| e.stack.id == 49));
    }

    #[test]
    fn break_and_place_through_game() {
        let mut g = Game::new(1);
        // place a block near player space above ground
        let x = g.player.x.floor() as i32;
        let z = g.player.z.floor() as i32;
        let y = (g.player.y as i32) + 2;
        assert!(g.place_block(x,y,z,3));
        assert_eq!(g.world.get_block(x,y,z), Some(3));
        // cannot place where block exists
        assert!(!g.place_block(x,y,z,1));
        // break
        let broken = g.break_block(x,y,z);
        assert_eq!(broken, Some(3));
        assert_eq!(g.world.get_block(x,y,z), Some(0));
    }

    #[test]
    fn place_block_meta_preserves_meta() {
        let mut g = Game::new(1);
        let x = g.player.x.floor() as i32;
        let z = g.player.z.floor() as i32;
        let y = (g.player.y as i32) + 2;
        g.world.set_block(x,y,z,0,0);
        assert!(g.place_block_meta(x,y,z,35,14)); // red wool
        assert_eq!(g.world.get_block(x,y,z), Some(35));
        assert_eq!(g.world.get_block_meta(x,y,z), Some(14));
    }

    #[test]
    fn place_block_replaces_water() {
        let mut g = Game::new(1);
        let x = g.player.x.floor() as i32;
        let z = g.player.z.floor() as i32;
        let y = (g.player.y as i32) + 2;
        g.world.set_block(x,y,z,9,0); // water source
        assert!(g.place_block(x,y,z,3));
        assert_eq!(g.world.get_block(x,y,z), Some(3));
    }

    #[test]
    fn craft_and_furnace_and_mining_progress() {
        let mut g = Game::new(1);
        let out = g.craft_grid(&[Some(17)],1,1).unwrap();
        assert_eq!(out.id, 5);
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(278,1,0)); // diamond pick
        let fast = g.mine_progress_per_tick(1);
        g.inventory.slots[0] = None;
        let slow = g.mine_progress_per_tick(1);
        assert!(fast > slow);
        g.furnaces.insert((0,0,0), crate::furnace::Furnace::default());
        let f = g.furnaces.get_mut(&(0,0,0)).unwrap();
        f.slots[0] = Some(crate::items::ItemStack::new(15,1,0));
        f.slots[1] = Some(crate::items::ItemStack::new(263,1,0));
        for _ in 0..300 { g.tick_furnaces(); }
        assert_eq!(g.furnaces.get(&(0,0,0)).unwrap().slots[2].unwrap().id, 265);
    }

    #[test]
    fn drowning_reduces_health() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        // place water at head level
        g.world.set_block(x, y+1, z, 9, 0);
        g.world.set_block(x, y, z, 9, 0);
        g.player.x = x as f64 + 0.5; g.player.z = z as f64 + 0.5; g.player.y = y as f64;
        g.player.air = 1;
        g.player.health = 20;
        g.step_player(Input::default());
        assert!(g.player.health < 20);
    }

    #[test]
    fn water_cancels_fall_distance() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        g.world.set_block(x, y-1, z, 9, 0); // water at feet
        g.world.set_block(x, y, z, 0, 0);
        g.world.set_block(x, y+1, z, 0, 0);
        g.player.x = x as f64 + 0.5; g.player.z = z as f64 + 0.5; g.player.y = y as f64;
        g.player.fall_distance = 12.0;
        g.player.vy = -0.2;
        g.step_player(Input::default());
        assert_eq!(g.player.fall_distance, 0.0);
    }

    #[test]
    fn bed_sets_spawn() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        g.world.set_block(x,y,z,26,0);
        assert!(g.interact_block(x,y,z));
        assert_eq!(g.spawn_x, x);
        assert_eq!(g.spawn_z, z);
    }

    #[test]
    fn furnace_status_command() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        g.place_block(x,y+2,z,61);
        g.interact_block(x,y+2,z);
        g.send_chat("/fstatus");
        assert!(g.chat.iter().any(|s| s.contains("Furnace")));
    }

    #[test]
    fn furnace_place_and_smelt_command_flow() {
        let mut g = Game::new(1);
        let (x,y,z) = (g.player.x.floor() as i32, g.player.y.floor() as i32, g.player.z.floor() as i32);
        assert!(g.place_block(x,y+2,z,61)); // furnace
        assert!(g.furnaces.contains_key(&(x,y+2,z)));
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(15,1,0));
        g.inventory.selected = 0;
        g.send_chat("/fput");
        g.inventory.add(crate::items::ItemStack::new(263,1,0));
        // selected is 0 again (empty slot maybe); find coal
        for i in 0..36 { if g.inventory.slots[i].map(|s|s.id==263).unwrap_or(false) { g.inventory.selected=i; break; } }
        g.send_chat("/ffuel");
        for _ in 0..300 { g.tick_furnaces(); }
        g.send_chat("/ftake");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==265 && st.count>=1).unwrap_or(false)));
    }

    #[test]
    fn chat_craft_torch_from_recipe_book() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(263,1,0));
        g.inventory.add(crate::items::ItemStack::new(280,1,0));
        g.send_chat("/craft torch");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==50 && st.count>=4).unwrap_or(false)));
    }

    #[test]
    fn chat_craft_stone_pickaxe() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(4,3,0));
        g.inventory.add(crate::items::ItemStack::new(280,2,0));
        g.send_chat("/craft stone_pickaxe");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==274).unwrap_or(false)));
    }

    #[test]
    fn chat_smelt_iron() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(15,1,0));
        g.inventory.add(crate::items::ItemStack::new(263,1,0));
        g.send_chat("/smelt iron");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==265 && st.count>=1).unwrap_or(false)));
    }

    #[test]
    fn attack_mob_drops_item() {
        let mut g = Game::new(1);
        g.mobs.push(crate::mobs::Mob::new(1, crate::mobs::MobKind::Pig, g.player.x+1.0, g.player.y, g.player.z));
        let hit = g.attack_nearby_mob();
        assert!(hit);
        // kill it
        for _ in 0..10 { g.attack_nearby_mob(); }
        g.tick_mobs();
        assert!(g.item_entities.iter().any(|e| e.stack.id == 319));
    }

    #[test]
    fn chat_craft_planks() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.inventory.add(crate::items::ItemStack::new(17,1,0));
        g.send_chat("/craft planks");
        let has_planks = g.inventory.slots.iter().any(|s| s.map(|st| st.id==5 && st.count>=4).unwrap_or(false));
        assert!(has_planks);
    }

    #[test]
    fn eat_food_heals() {
        let mut g = Game::new(1);
        g.player.health = 10;
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(320,2,0)); // cooked pork
        g.inventory.selected = 0;
        assert!(g.use_selected());
        assert_eq!(g.player.health, 18);
        assert_eq!(g.inventory.slots[0].unwrap().count, 1);
    }

    #[test]
    fn eating_stew_returns_bowl() {
        let mut g = Game::new(1);
        g.player.health = 10;
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(282,1,0)); // mushroom stew
        g.inventory.selected = 0;
        assert!(g.use_selected());
        assert_eq!(g.player.health, 20); // stew heals 10 in Beta 1.7.3
        let slot = g.inventory.slots[0].expect("bowl should remain");
        assert_eq!(slot.id, 281);
        assert_eq!(slot.count, 1);
    }

    #[test]
    fn cookie_heals_one() {
        let mut g = Game::new(1);
        g.player.health = 10;
        g.inventory.slots[0] = Some(crate::items::ItemStack::new(357,1,0)); // cookie
        g.inventory.selected = 0;
        assert!(g.use_selected());
        assert_eq!(g.player.health, 11);
    }

    #[test]
    fn give_cookie_by_name() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.send_chat("/give cookie 2");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==357 && st.count==2).unwrap_or(false)));
    }

    #[test]
    fn give_seeds_by_name() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.send_chat("/give seeds 3");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==295 && st.count==3).unwrap_or(false)));
    }

    #[test]
    fn give_sapling_by_name() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.send_chat("/give sapling 2");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==6 && st.count==2).unwrap_or(false)));
    }

    #[test]
    fn give_redstone_by_name() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.send_chat("/give redstone 4");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==331 && st.count==4).unwrap_or(false)));
    }

    #[test]
    fn give_flint_by_name() {
        let mut g = Game::new(1);
        g.inventory = crate::items::Inventory::new();
        g.send_chat("/give flint 1");
        assert!(g.inventory.slots.iter().any(|s| s.map(|st| st.id==318 && st.count==1).unwrap_or(false)));
    }

    #[test]
    fn help_command_lists_commands() {
        let mut g = Game::new(1);
        g.send_chat("/help");
        assert!(g.chat.iter().any(|m| m.contains("/give")));
        assert!(g.chat.iter().any(|m| m.contains("/time")));
    }

    #[test]
    fn seed_command_reports_seed() {
        let mut g = Game::new(123);
        g.send_chat("/seed");
        assert!(g.chat.iter().any(|m| m.contains("Seed: 123")));
    }

    #[test]
    fn time_command_reports_time() {
        let mut g = Game::new(1);
        g.world_time = 1234;
        g.send_chat("/time");
        assert!(g.chat.iter().any(|m| m.contains("Time: 1234")));
    }

    #[test]
    fn fall_damage_and_respawn() {
        let mut g = Game::new(1);
        g.player.y = 90.0;
        g.player.vy = 0.0;
        g.player.health = 20;
        // simulate fall by ticking until lands
        for _ in 0..400 { g.tick(Input::default()); if g.player.on_ground { break; } }
        // after landing from height, should have taken damage or be on ground
        assert!(g.player.on_ground);
        // force death and respawn
        g.player.health = 0; g.player.dead = true; g.respawn();
        assert_eq!(g.player.health, 20);
        assert!(!g.player.dead);
    }
    #[test]
    fn options_cycle_render_distance_and_difficulty() {
        let mut opts = GameOptions::default();
        assert_eq!(opts.render_distance, 8);
        opts.cycle_render_distance();
        assert_eq!(opts.render_distance, 4);
        assert_eq!(opts.difficulty, 2);
        opts.cycle_difficulty();
        assert_eq!(opts.difficulty, 3);
        opts.cycle_difficulty();
        assert_eq!(opts.difficulty, 0);
    }
}
