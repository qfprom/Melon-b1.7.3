// SWARM-STUB: owned by agent 5 (player). A working base (movement, water, fire, riding) that the
// objects in `objects/` need. On merge, take agent 5's version of this file and keep `objects`.
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::World;
use crate::Vec3d;

pub mod kind;
pub mod objects;
pub mod player;
pub mod unseeded;
pub use kind::*;
use crate::math_helper::{cos, sin};
use objects::geom::{grow, sqrt_f, stretch};

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: i32,
    pub x: f64, pub y: f64, pub z: f64,
    pub prev_x: f64, pub prev_y: f64, pub prev_z: f64,
    pub motion_x: f64, pub motion_y: f64, pub motion_z: f64,
    pub yaw: f32, pub pitch: f32, pub prev_yaw: f32, pub prev_pitch: f32,
    pub width: f32, pub height: f32, pub y_offset: f32, pub step_height: f32, pub y_size: f32,
    pub aabb: Aabb,
    pub on_ground: bool, pub collided_h: bool, pub collided_v: bool,
    pub no_clip: bool, pub in_web: bool, pub velocity_changed: bool,
    pub in_water: bool, pub first_update: bool, pub immune_to_fire: bool,
    pub fall_distance: f32, pub fire: i32, pub air: i32, pub push_resistance: f32,
    pub walked: f32, pub next_step: i32,
    pub ticks_existed: i32,
    pub rand: JavaRandom,
    pub dead: bool,
    pub rider: Option<i32>,
    pub vehicle: Option<i32>,
    pub ride_yaw: f64, pub ride_pitch: f64,
    pub kind: EntityKind,
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: 0, x: 0.0, y: 0.0, z: 0.0, prev_x: 0.0, prev_y: 0.0, prev_z: 0.0,
            motion_x: 0.0, motion_y: 0.0, motion_z: 0.0, yaw: 0.0, pitch: 0.0, prev_yaw: 0.0, prev_pitch: 0.0,
            width: 0.6, height: 1.8, y_offset: 0.0, step_height: 0.0, y_size: 0.0,
            aabb: Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            on_ground: false, collided_h: false, collided_v: false, no_clip: false, in_web: false, velocity_changed: false,
            in_water: false, first_update: true, immune_to_fire: false,
            fall_distance: 0.0, fire: 0, air: 300, push_resistance: 0.0, walked: 0.0, next_step: 1,
            ticks_existed: 0, rand: JavaRandom::new(0), dead: false, rider: None, vehicle: None,
            ride_yaw: 0.0, ride_pitch: 0.0, kind: EntityKind::None,
        }
    }
}

impl Entity {
    pub fn is_player(&self) -> bool { matches!(self.kind, EntityKind::Player(_)) }
    /// Any animal or monster, but not a player.
    pub fn is_mob(&self) -> bool { self.kind.is_mob() }
    pub fn is_living(&self) -> bool { self.kind.is_living() }
    pub fn is_minecart(&self) -> bool { matches!(self.kind, EntityKind::Minecart(_)) }

    pub fn holds_fishing_rod(&self) -> bool {
        matches!(&self.kind, EntityKind::Player(p) if p.inventory.selected_stack().is_some_and(|s| s.id == 346))
    }

    /// Unit vector of the view. Only living things have one.
    pub fn look_vector(&self) -> Option<Vec3d> {
        if !self.is_living() { return None; }
        let turn = |deg: f32| -deg * 0.017453292;
        let yaw = turn(self.yaw) - std::f32::consts::PI;
        let flat = -cos(turn(self.pitch));
        Some(Vec3d::new((sin(yaw) * flat) as f64, sin(turn(self.pitch)) as f64, (cos(yaw) * flat) as f64))
    }

    pub fn struck_by_lightning(&mut self, world: &mut World) {
        self.attack(world, None, 5);
        self.fire += 1;
        if self.fire == 0 { self.fire = 300; }
    }

    pub fn bounding_box(&self) -> Aabb { self.aabb }

    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        (self.x, self.y, self.z) = (x, y, z);
        let half = (self.width / 2.0) as f64;
        let bottom = y - self.y_offset as f64 + self.y_size as f64;
        self.aabb = Aabb::new(x - half, bottom, z - half, x + half, bottom + self.height as f64, z + half);
    }

    pub fn set_rotation(&mut self, yaw: f32, pitch: f32) { (self.yaw, self.pitch) = (yaw % 360.0, pitch % 360.0); }

    /// Place at (x,y,z) with `y` the bottom of the entity, forgetting the previous position.
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        let y = y + self.y_offset as f64;
        (self.prev_x, self.prev_y, self.prev_z) = (x, y, z);
        (self.yaw, self.pitch) = (yaw, pitch);
        self.set_position(x, y, z);
    }

    pub fn eye_height(&self) -> f32 { if self.is_player() { 0.12 } else { 0.0 } }

    /// One game tick. Dispatches on `kind`.
    pub fn tick(&mut self, world: &mut World) {
        if self.is_living() { return; }
        objects::tick(self, world);
    }

    /// Tick while riding `self.vehicle`.
    pub fn tick_ridden(&mut self, world: &mut World) {
        let vehicle = self.vehicle;
        if vehicle.and_then(|v| world.entity(v)).is_none_or(|v| v.dead) { self.vehicle = None; return; }
        (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        self.tick(world);
        let Some(v) = self.vehicle.and_then(|v| world.entity(v)) else { return };
        v.seat(self);
        self.ride_yaw += (v.yaw - v.prev_yaw) as f64;
        self.ride_pitch += (v.pitch - v.prev_pitch) as f64;
        let wrap = |mut a: f64| { while a >= 180.0 { a -= 360.0; } while a < -180.0 { a += 360.0; } a };
        self.ride_yaw = wrap(self.ride_yaw);
        self.ride_pitch = wrap(self.ride_pitch);
        let (dy, dp) = ((self.ride_yaw * 0.5).clamp(-10.0, 10.0), (self.ride_pitch * 0.5).clamp(-10.0, 10.0));
        self.ride_yaw -= dy;
        self.ride_pitch -= dp;
        self.yaw = (self.yaw as f64 + dy) as f32;
        self.pitch = (self.pitch as f64 + dp) as f32;
    }

    /// Move `rider` onto this vehicle's seat.
    pub fn seat(&self, rider: &mut Entity) {
        objects::seat(self, rider);
    }

    pub fn set_dead(&mut self, world: &mut World) {
        objects::on_death(self, world);
        self.dead = true;
    }

    /// Hurt by `attacker` (or by the world). Returns whether the blow connected.
    pub fn attack(&mut self, world: &mut World, attacker: Option<i32>, damage: i32) -> bool {
        objects::attack(self, world, attacker, damage)
    }

    /// Can arrows, fists and other rays hit this?
    pub fn can_be_hit(&self) -> bool {
        objects::can_be_hit(self) || self.is_living() && !self.dead
    }

    pub fn can_be_pushed(&self) -> bool {
        objects::is_vehicle(self) || self.is_living() && !self.dead
    }

    pub fn add_velocity(&mut self, world: &mut World, x: f64, y: f64, z: f64) {
        if matches!(self.kind, EntityKind::Painting(_)) { objects::shaken(self, world, x, y, z); return; }
        self.push(x, y, z);
    }

    pub fn push(&mut self, x: f64, y: f64, z: f64) {
        self.motion_x += x;
        self.motion_y += y;
        self.motion_z += z;
    }

    /// `other` bumped into this: both are pushed apart.
    pub fn collide_with(&mut self, world: &World, other: &mut Entity) {
        if self.is_minecart() { objects::minecart::collide(self, world, other); return; }
        if other.rider == Some(self.id) || other.vehicle == Some(self.id) { return; }
        let (dx, dz) = (other.x - self.x, other.z - self.z);
        let far = dx.abs().max(dz.abs());
        if far < 0.01f32 as f64 { return; }
        let far = sqrt_f(far) as f64;
        let near = (1.0 / far).min(1.0);
        let push = |d: f64| d / far * near * 0.05f32 as f64 * (1.0 - self.push_resistance) as f64;
        let (px, pz) = (push(dx), push(dz));
        self.push(-px, 0.0, -pz);
        other.push(px, 0.0, pz);
    }

    /// Blocks may not be placed inside this entity.
    pub fn blocks_building(&self) -> bool { self.kind.prevents_spawning() }
    pub fn is_sleeping(&self) -> bool { false }
    pub fn is_fully_asleep(&self) -> bool { false }
    pub fn wake_up(&mut self, _world: &mut World) {}

    // --- base behaviour ---

    pub fn is_wet(&self, world: &World) -> bool {
        self.in_water || world.is_rained_on(floor(self.x), floor(self.y), floor(self.z))
    }

    /// Start-of-tick housekeeping: water entry, fire, lava, the void.
    pub fn base_tick(&mut self, world: &mut World) {
        if self.vehicle.and_then(|v| world.entity(v)).is_some_and(|v| v.dead) { self.vehicle = None; }
        self.ticks_existed += 1;
        (self.prev_x, self.prev_y, self.prev_z) = (self.x, self.y, self.z);
        (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
        let area = match self.kind {
            EntityKind::Item(_) => self.aabb,
            _ => grow(&grow(&self.aabb, 0.0, -0.4f32 as f64, 0.0), -0.001, -0.001, -0.001),
        };
        if push_by_water(world, &area, self) {
            if !self.in_water && !self.first_update { self.splash(world); }
            self.fall_distance = 0.0;
            self.in_water = true;
            self.fire = 0;
        } else {
            self.in_water = false;
        }
        if world.remote { self.fire = 0; }
        else if self.fire > 0 {
            if self.immune_to_fire { self.fire = (self.fire - 4).max(0); }
            else {
                if self.fire % 20 == 0 { self.attack(world, None, 1); }
                self.fire -= 1;
            }
        }
        let lava = grow(&self.aabb, -0.1f32 as f64, -0.4f32 as f64, -0.1f32 as f64);
        if touches(world, &lava, |id| id == 10 || id == 11) && !self.immune_to_fire {
            self.attack(world, None, 4);
            self.fire = 600;
        }
        if self.y < -64.0 { self.set_dead(world); }
        self.first_update = false;
    }

    fn splash(&mut self, world: &mut World) {
        let v = self.motion_x * self.motion_x * 0.2f32 as f64 + self.motion_y * self.motion_y + self.motion_z * self.motion_z * 0.2f32 as f64;
        let pitch = 1.0 + (self.rand.next_f32() - self.rand.next_f32()) * 0.4;
        world.play_sound(self.x, self.y - self.y_offset as f64, self.z, "random.splash", (sqrt_f(v) * 0.2).min(1.0), pitch);
        self.splash_particles(world);
    }

    pub fn splash_particles(&mut self, world: &mut World) {
        let y = (floor(self.aabb.min_y) as f32 + 1.0) as f64;
        for name in ["bubble", "splash"] {
            let mut i = 0;
            while (i as f32) < 1.0 + self.width * 20.0 {
                let dx = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let dz = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let drop = if name == "bubble" { (self.rand.next_f32() * 0.2) as f64 } else { 0.0 };
                world.spawn_particle(name, self.x + dx as f64, y, self.z + dz as f64, self.motion_x, self.motion_y - drop, self.motion_z);
                i += 1;
            }
        }
    }

    fn colliders(&self, world: &World, area: &Aabb) -> Vec<Aabb> {
        let mut out = world.collision_boxes(area);
        for id in world.entities_in_aabb(&grow(area, 0.25, 0.25, 0.25)) {
            if id == self.id { continue; }
            let Some(other) = world.entity(id) else { continue };
            // Boats are solid for everybody; boats and minecarts bump into every entity.
            let solid = matches!(other.kind, EntityKind::Boat(_));
            let bumps = objects::is_vehicle(self);
            for _ in 0..solid as u8 + bumps as u8 {
                if other.aabb.intersects(area) { out.push(other.aabb); }
            }
        }
        out
    }

    /// Move by (dx,dy,dz), stopping at whatever is solid, then touch the blocks reached.
    pub fn move_entity(&mut self, world: &mut World, dx: f64, dy: f64, dz: f64) {
        if self.no_clip {
            self.aabb = self.aabb.offset(dx, dy, dz);
            self.center_on_box();
            return;
        }
        self.y_size *= 0.4;
        let (x0, z0) = (self.x, self.z);
        let (mut dx, mut dy, mut dz) = (dx, dy, dz);
        if self.in_web {
            self.in_web = false;
            (dx, dy, dz) = (dx * 0.25, dy * 0.05f32 as f64, dz * 0.25);
            (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        }
        let want = (dx, dy, dz);
        let start = self.aabb;
        let boxes = self.colliders(world, &stretch(&start, dx, dy, dz));
        let (moved, got) = slide(start, &boxes, want);
        self.aabb = moved;
        (dx, dy, dz) = got;
        let grounded = self.on_ground || (want.1 != dy && want.1 < 0.0);
        if self.step_height > 0.0 && grounded && self.y_size < 0.05 && (want.0 != dx || want.2 != dz) {
            let up = (want.0, self.step_height as f64, want.2);
            let boxes = self.colliders(world, &stretch(&start, up.0, up.1, up.2));
            let (raised, high) = slide(start, &boxes, up);
            let down = boxes.iter().fold(-self.step_height as f64, |v, b| limit_y(b, &raised, v));
            let landed = raised.offset(0.0, down, 0.0);
            if high.0 * high.0 + high.2 * high.2 > dx * dx + dz * dz {
                self.aabb = landed;
                (dx, dy, dz) = (high.0, down, high.2);
                let above = self.aabb.min_y - self.aabb.min_y as i32 as f64;
                if above > 0.0 { self.y_size = (self.y_size as f64 + above + 0.01) as f32; }
            }
        }
        self.center_on_box();
        self.collided_h = want.0 != dx || want.2 != dz;
        self.collided_v = want.1 != dy;
        self.on_ground = want.1 != dy && want.1 < 0.0;
        if self.on_ground { self.fall_distance = 0.0; }
        else if dy < 0.0 { self.fall_distance = (self.fall_distance as f64 - dy) as f32; }
        if want.0 != dx { self.motion_x = 0.0; }
        if want.1 != dy { self.motion_y = 0.0; }
        if want.2 != dz { self.motion_z = 0.0; }
        let (gone_x, gone_z) = (self.x - x0, self.z - z0);
        if self.makes_steps() && self.vehicle.is_none() {
            self.walked = (self.walked as f64 + sqrt_f(gone_x * gone_x + gone_z * gone_z) as f64 * 0.6) as f32;
            // Step sounds are the real owner's business.
        }
        let b = grow(&self.aabb, -0.001, -0.001, -0.001);
        let (lo, hi) = ((floor(b.min_x), floor(b.min_y), floor(b.min_z)), (floor(b.max_x), floor(b.max_y), floor(b.max_z)));
        if world.area_loaded(lo.0, lo.1, lo.2, hi.0, hi.1, hi.2) {
            for x in lo.0..=hi.0 { for y in lo.1..=hi.1 { for z in lo.2..=hi.2 {
                let id = world.block_id(x, y, z);
                if id != 0 { crate::block::on_entity_collide(world, x, y, z, id, self); }
            } } }
        }
        let wet = self.is_wet(world);
        if touches(world, &b, |id| matches!(id, 10 | 11 | 51)) {
            if !self.immune_to_fire || matches!(self.kind, EntityKind::Item(_)) { self.attack(world, None, 1); }
            if !wet {
                self.fire += 1;
                if self.fire == 0 { self.fire = 300; }
            }
        } else if self.fire <= 0 { self.fire = -1; }
        if wet && self.fire > 0 {
            let pitch = 1.6 + (self.rand.next_f32() - self.rand.next_f32()) * 0.4;
            world.play_sound(self.x, self.y - self.y_offset as f64, self.z, "random.fizz", 0.7, pitch);
            self.fire = -1;
        }
    }

    fn makes_steps(&self) -> bool { objects::makes_steps(self) }

    fn center_on_box(&mut self) {
        self.x = (self.aabb.min_x + self.aabb.max_x) / 2.0;
        self.y = self.aabb.min_y + self.y_offset as f64 - self.y_size as f64;
        self.z = (self.aabb.min_z + self.aabb.max_z) / 2.0;
    }

    /// Nudge the entity out of the full block it is stuck in. Uses its random only when stuck.
    pub fn push_out_of_block(&mut self, world: &World, x: f64, y: f64, z: f64) {
        let (bx, by, bz) = (floor(x), floor(y), floor(z));
        if !is_full_cube(world, bx, by, bz) { return; }
        let (fx, fy, fz) = (x - bx as f64, y - by as f64, z - bz as f64);
        let ways = [
            ((-1, 0, 0), fx), ((1, 0, 0), 1.0 - fx), ((0, -1, 0), fy), ((0, 1, 0), 1.0 - fy), ((0, 0, -1), fz), ((0, 0, 1), 1.0 - fz),
        ];
        let mut best: Option<((i32, i32, i32), f64)> = None;
        for (dir, far) in ways {
            if !is_full_cube(world, bx + dir.0, by + dir.1, bz + dir.2) && far < best.map_or(9999.0, |b| b.1) { best = Some((dir, far)); }
        }
        let speed = self.rand.next_f32() * 0.2 + 0.1;
        match best.map(|b| b.0) {
            Some((d, 0, 0)) => self.motion_x = (d as f32 * speed) as f64,
            Some((0, d, 0)) => self.motion_y = (d as f32 * speed) as f64,
            Some((0, 0, d)) => self.motion_z = (d as f32 * speed) as f64,
            _ => {}
        }
    }
}

pub fn floor(v: f64) -> i32 { v.floor() as i32 }

fn limit(axis: [f64; 4], v: f64) -> f64 {
    let [lo, hi, wall_lo, wall_hi] = axis;
    if v > 0.0 && hi <= wall_lo { v.min(wall_lo - hi) } else if v < 0.0 && lo >= wall_hi { v.max(wall_hi - lo) } else { v }
}
fn limit_x(w: &Aabb, b: &Aabb, v: f64) -> f64 {
    if b.max_y <= w.min_y || b.min_y >= w.max_y || b.max_z <= w.min_z || b.min_z >= w.max_z { return v; }
    limit([b.min_x, b.max_x, w.min_x, w.max_x], v)
}
fn limit_y(w: &Aabb, b: &Aabb, v: f64) -> f64 {
    if b.max_x <= w.min_x || b.min_x >= w.max_x || b.max_z <= w.min_z || b.min_z >= w.max_z { return v; }
    limit([b.min_y, b.max_y, w.min_y, w.max_y], v)
}
fn limit_z(w: &Aabb, b: &Aabb, v: f64) -> f64 {
    if b.max_x <= w.min_x || b.min_x >= w.max_x || b.max_y <= w.min_y || b.min_y >= w.max_y { return v; }
    limit([b.min_z, b.max_z, w.min_z, w.max_z], v)
}

/// Move a box past the walls: vertical first, then x, then z.
fn slide(b: Aabb, walls: &[Aabb], want: (f64, f64, f64)) -> (Aabb, (f64, f64, f64)) {
    let y = walls.iter().fold(want.1, |v, w| limit_y(w, &b, v));
    let b = b.offset(0.0, y, 0.0);
    let x = walls.iter().fold(want.0, |v, w| limit_x(w, &b, v));
    let b = b.offset(x, 0.0, 0.0);
    let z = walls.iter().fold(want.2, |v, w| limit_z(w, &b, v));
    (b.offset(0.0, 0.0, z), (x, y, z))
}

pub fn is_full_cube(world: &World, x: i32, y: i32, z: i32) -> bool {
    let id = world.block_id(x, y, z);
    crate::block::info(id).solid_cube()
}

fn cells(b: &Aabb) -> impl Iterator<Item = (i32, i32, i32)> {
    let (x0, x1) = (floor(b.min_x), floor(b.max_x + 1.0));
    let (y0, y1) = (floor(b.min_y), floor(b.max_y + 1.0));
    let (z0, z1) = (floor(b.min_z), floor(b.max_z + 1.0));
    (x0..x1).flat_map(move |x| (y0..y1).flat_map(move |y| (z0..z1).map(move |z| (x, y, z))))
}

/// Does any block cell under the box hold a matching block?
pub fn touches(world: &World, b: &Aabb, want: impl Fn(u8) -> bool) -> bool {
    cells(b).any(|(x, y, z)| want(world.block_id(x, y, z)))
}

/// Is the box in water, counting how high each cell is filled?
pub fn in_water_level(world: &World, b: &Aabb) -> bool {
    cells(b).any(|(x, y, z)| {
        if !matches!(world.block_id(x, y, z), 8 | 9) { return false; }
        let meta = world.block_meta(x, y, z);
        let top = (y + 1) as f64 - if meta < 8 { meta as f64 / 8.0 } else { 0.0 };
        top >= b.min_y
    })
}

/// Is the entity in water? Flowing water also carries it along.
fn push_by_water(world: &World, b: &Aabb, e: &mut Entity) -> bool {
    let (y1, mut wet) = (floor(b.max_y + 1.0), false);
    let mut flow = Vec3d::default();
    for (x, y, z) in cells(b) {
        if !matches!(world.block_id(x, y, z), 8 | 9) { continue; }
        let meta = world.block_meta(x, y, z);
        let empty = (if meta >= 8 { 0 } else { meta } + 1) as f32 / 9.0;
        if (y1 as f64) < ((y + 1) as f32 - empty) as f64 { continue; }
        wet = true;
        flow = flow.add(objects::water_flow(world, x, y, z));
    }
    let len = sqrt_f(flow.x * flow.x + flow.y * flow.y + flow.z * flow.z) as f64;
    if len > 0.0 {
        let unit = if len < 1.0E-4 { Vec3d::default() } else { Vec3d::new(flow.x / len, flow.y / len, flow.z / len) };
        e.push(unit.x * 0.014, unit.y * 0.014, unit.z * 0.014);
    }
    wet
}


pub mod spawner {
    // SWARM-STUB: owned by agent 6 (mobs).
    use crate::world::World;
    pub fn spawn_tick(_world: &mut World, _hostile: bool, _peaceful: bool) {}
    pub fn disturb_sleepers(_world: &mut World) -> bool { false }
}

pub fn struck_by_lightning(world: &mut World, id: i32) { world.with_entity(id, |e, world| e.struck_by_lightning(world)); }
