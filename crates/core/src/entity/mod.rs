// SWARM-STUB: this file is owned by agent 5 (player). It is a working base entity written by agent 6 so the
// mobs can run against the oracle before agent 5 lands. On merge take agent 5's version and keep the module
// lines for `mobs`, `pathfinding`, `spawner` and `unseeded`.
use crate::java_random::JavaRandom;
use crate::math_helper::{cos, floor, sin, sqrt};
use crate::physics::Aabb;
use crate::world::World;

pub mod behavior;
pub mod env;
pub mod kind;
pub mod living;
pub mod mobs;
pub mod pathfinding;
pub mod player;
pub mod spawner;
pub mod unseeded;

pub use behavior::Behavior;
pub use kind::*;
pub use living::{Attacker, Living};
use env::stack;

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: i32,
    pub x: f64, pub y: f64, pub z: f64,
    pub prev_x: f64, pub prev_y: f64, pub prev_z: f64,
    pub motion_x: f64, pub motion_y: f64, pub motion_z: f64,
    pub yaw: f32, pub pitch: f32, pub prev_yaw: f32, pub prev_pitch: f32,
    pub width: f32, pub height: f32, pub y_offset: f32, pub step_height: f32,
    /// How far the body has sunk while gliding up a step.
    pub y_slide: f32,
    pub aabb: Aabb,
    pub on_ground: bool,
    pub collided_horizontally: bool, pub collided_vertically: bool,
    pub in_web: bool, pub in_water: bool,
    pub fall_distance: f32,
    pub fire: i32, pub fire_resistance: i32, pub fire_immune: bool,
    pub air: i32,
    pub walked: f32, next_step: i32,
    /// Ticks until the next full hit counts.
    pub hurt_resist: i32,
    pub ticks_existed: i32,
    pub first_tick: bool,
    pub velocity_changed: bool,
    ride_yaw: f64, ride_pitch: f64,
    pub rand: JavaRandom,
    pub dead: bool,
    pub rider: Option<i32>,
    pub vehicle: Option<i32>,
    pub living: Living,
    pub kind: EntityKind,
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: 0, x: 0.0, y: 0.0, z: 0.0, prev_x: 0.0, prev_y: 0.0, prev_z: 0.0,
            motion_x: 0.0, motion_y: 0.0, motion_z: 0.0, yaw: 0.0, pitch: 0.0, prev_yaw: 0.0, prev_pitch: 0.0,
            width: 0.6, height: 1.8, y_offset: 0.0, step_height: 0.0, y_slide: 0.0,
            aabb: Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            on_ground: false, collided_horizontally: false, collided_vertically: false, in_web: false, in_water: false,
            fall_distance: 0.0, fire: 0, fire_resistance: 1, fire_immune: false, air: 300, walked: 0.0, next_step: 1,
            hurt_resist: 0, ticks_existed: 0, first_tick: true, velocity_changed: false, ride_yaw: 0.0, ride_pitch: 0.0,
            rand: JavaRandom::new(0), dead: false, rider: None, vehicle: None,
            living: Living::default(), kind: EntityKind::None,
        }
    }
}

impl Entity {
    /// A bare entity with a fresh random source.
    pub fn new(kind: EntityKind) -> Self {
        let mut e = Self { rand: unseeded::new_random(), kind, ..Self::default() };
        e.set_position(0.0, 0.0, 0.0);
        e
    }

    pub fn is_player(&self) -> bool { matches!(self.kind, EntityKind::Player(_)) }
    pub fn is_living(&self) -> bool { self.kind.is_living() }
    pub fn behavior(&self) -> &'static dyn Behavior { behavior::of(&self.kind) }
    pub fn is_alive(&self) -> bool { !self.dead && (!self.is_living() || self.living.health > 0) }

    pub fn bounding_box(&self) -> Aabb { self.aabb }

    pub fn set_size(&mut self, width: f32, height: f32) { (self.width, self.height) = (width, height); }

    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        (self.x, self.y, self.z) = (x, y, z);
        let half = (self.width / 2.0) as f64;
        let bottom = y - self.y_offset as f64 + self.y_slide as f64;
        self.aabb = Aabb::new(x - half, bottom, z - half, x + half, bottom + self.height as f64, z + half);
    }

    /// Put the feet here, facing this way, with no movement to interpolate.
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        let y = y + self.y_offset as f64;
        (self.prev_x, self.prev_y, self.prev_z) = (x, y, z);
        (self.yaw, self.pitch) = (yaw, pitch);
        self.set_position(x, y, z);
    }

    pub fn distance_sq(&self, x: f64, y: f64, z: f64) -> f64 {
        let (dx, dy, dz) = (self.x - x, self.y - y, self.z - z);
        dx * dx + dy * dy + dz * dz
    }

    pub fn distance_to(&self, o: &Entity) -> f32 {
        let (dx, dy, dz) = ((self.x - o.x) as f32, (self.y - o.y) as f32, (self.z - o.z) as f32);
        ((dx * dx + dy * dy + dz * dz) as f64).sqrt() as f32
    }

    pub fn eye_height(&self) -> f32 { if self.is_living() { self.behavior().eye_height(self) } else { 0.0 } }

    pub fn play_sound(&self, world: &mut World, name: &'static str, volume: f32, pitch: f32) {
        world.play_sound(self.x, self.y - self.y_offset as f64, self.z, name, volume, pitch);
    }

    /// Voice pitch: one plus a small wobble.
    pub fn wobble(&mut self) -> f32 { (self.rand.next_f32() - self.rand.next_f32()) * 0.2 + 1.0 }

    pub fn brightness(&self, world: &World) -> f32 {
        let y = floor(self.y - self.y_offset as f64 + (self.aabb.max_y - self.aabb.min_y) * 0.66);
        let b = &self.aabb;
        let loaded = world.area_loaded(floor(b.min_x), floor(b.min_y), floor(b.min_z), floor(b.max_x), floor(b.max_y), floor(b.max_z));
        if loaded { brightness_at(world, floor(self.x), y, floor(self.z)) } else { 0.0 }
    }

    /// Is the entity standing in rain or water?
    pub fn is_wet(&self, world: &World) -> bool { self.in_water || raining_at(world, floor(self.x), floor(self.y), floor(self.z)) }

    pub fn in_lava(&self, world: &World) -> bool {
        any_block(world, &grow(&self.aabb, -0.10000000149011612, -0.4000000059604645, -0.10000000149011612), |id, _, _| matches!(id, 10 | 11))
    }

    /// Are the eyes under the water surface?
    pub fn eyes_in_water(&self, world: &World) -> bool {
        let eye = self.y + self.eye_height() as f64;
        let (x, y, z) = (floor(self.x), floor(floor(eye) as f32 as f64), floor(self.z));
        matches!(world.block_id(x, y, z), 8 | 9) && {
            let gap = liquid_gap(world.block_meta(x, y, z)) - 0.11111111;
            eye < ((y + 1) as f32 - gap) as f64
        }
    }

    pub fn is_inside_block(&self, world: &World) -> bool {
        (0..8).any(|i| {
            let side = |bit: i32, len: f32| ((i >> bit & 1) as f32 - 0.5) * len;
            let dx = side(0, self.width) * 0.9;
            let dy = side(1, 0.1);
            let dz = side(2, self.width) * 0.9;
            is_normal_cube(world, floor(self.x + dx as f64), floor(self.y + self.eye_height() as f64 + dy as f64), floor(self.z + dz as f64))
        })
    }

    /// Would the body be free of blocks and liquid after moving this far?
    pub fn fits_after(&self, world: &World, dx: f64, dy: f64, dz: f64) -> bool {
        let b = self.aabb.offset(dx, dy, dz);
        world.collision_boxes(&b).is_empty() && !any_liquid(world, &b)
    }

    pub fn accelerate(&mut self, strafe: f32, forward: f32, speed: f32) {
        let len = ((strafe * strafe + forward * forward) as f64).sqrt() as f32;
        if len < 0.01 { return; }
        let k = speed / len.max(1.0);
        let (strafe, forward) = (strafe * k, forward * k);
        let (s, c) = (sin(self.yaw * 3.1415927 / 180.0), cos(self.yaw * 3.1415927 / 180.0));
        self.motion_x += (strafe * c - forward * s) as f64;
        self.motion_z += (forward * c + strafe * s) as f64;
    }

    /// Stop riding, then ride `other` if given.
    pub fn mount(&mut self, world: &mut World, other: Option<i32>) {
        (self.ride_yaw, self.ride_pitch) = (0.0, 0.0);
        let old = self.vehicle.take();
        if let Some(v) = old.and_then(|v| world.entity_mut(v)) {
            v.rider = None;
            let (x, y, z) = (v.x, v.aabb.min_y + v.height as f64, v.z);
            if other.is_none() || other == old { self.place(x, y, z, self.yaw, self.pitch); }
        }
        let Some(id) = other.filter(|_| other != old) else { return };
        let Some(v) = world.entity_mut(id) else { return };
        let bumped = v.rider.replace(self.id);
        if let Some(b) = bumped.and_then(|b| world.entity_mut(b)) { b.vehicle = None; }
        self.vehicle = Some(id);
    }

    /// Get on `vehicle`, or off it when already riding it. For when both are out of the world's list.
    pub fn mount_on(&mut self, vehicle: &mut Entity, world: &mut World) {
        (self.ride_yaw, self.ride_pitch) = (0.0, 0.0);
        if self.vehicle == Some(vehicle.id) {
            (self.vehicle, vehicle.rider) = (None, None);
            return self.place(vehicle.x, vehicle.aabb.min_y + vehicle.height as f64, vehicle.z, self.yaw, self.pitch);
        }
        if let Some(old) = self.vehicle.and_then(|v| world.entity_mut(v)) { old.rider = None; }
        if let Some(r) = vehicle.rider.and_then(|r| world.entity_mut(r)) { r.vehicle = None; }
        (self.vehicle, vehicle.rider) = (Some(vehicle.id), Some(self.id));
    }

    pub fn move_entity(&mut self, world: &mut World, mut dx: f64, mut dy: f64, mut dz: f64) {
        self.y_slide *= 0.4;
        let (old_x, old_z) = (self.x, self.z);
        if self.in_web {
            self.in_web = false;
            dx *= 0.25; dy *= 0.05000000074505806; dz *= 0.25;
            (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        }
        let want = (dx, dy, dz);
        let start = self.aabb;
        let slide = |boxes: &[Aabb], b: &mut Aabb, d: &mut (f64, f64, f64)| {
            for c in boxes { d.1 = clip(c, b, d.1, 1); }
            *b = b.offset(0.0, d.1, 0.0);
            for c in boxes { d.0 = clip(c, b, d.0, 0); }
            *b = b.offset(d.0, 0.0, 0.0);
            for c in boxes { d.2 = clip(c, b, d.2, 2); }
            *b = b.offset(0.0, 0.0, d.2);
        };
        let mut d = want;
        let boxes = world.collision_boxes(&sweep(&start, d.0, d.1, d.2));
        slide(&boxes, &mut self.aabb, &mut d);
        let grounded = self.on_ground || want.1 != d.1 && want.1 < 0.0;
        if self.step_height > 0.0 && grounded && self.y_slide < 0.05 && (want.0 != d.0 || want.2 != d.2) {
            let (flat, flat_box) = (d, self.aabb);
            d = (want.0, self.step_height as f64, want.2);
            self.aabb = start;
            let boxes = world.collision_boxes(&sweep(&start, d.0, d.1, d.2));
            slide(&boxes, &mut self.aabb, &mut d);
            d.1 = -self.step_height as f64;
            for c in &boxes { d.1 = clip(c, &self.aabb, d.1, 1); }
            self.aabb = self.aabb.offset(0.0, d.1, 0.0);
            if flat.0 * flat.0 + flat.2 * flat.2 >= d.0 * d.0 + d.2 * d.2 {
                d = flat;
                self.aabb = flat_box;
            } else {
                let rise = self.aabb.min_y - self.aabb.min_y as i32 as f64;
                if rise > 0.0 { self.y_slide = (self.y_slide as f64 + rise + 0.01) as f32; }
            }
        }
        (dx, dy, dz) = d;
        self.x = (self.aabb.min_x + self.aabb.max_x) / 2.0;
        self.y = self.aabb.min_y + self.y_offset as f64 - self.y_slide as f64;
        self.z = (self.aabb.min_z + self.aabb.max_z) / 2.0;
        self.collided_horizontally = want.0 != dx || want.2 != dz;
        self.collided_vertically = want.1 != dy;
        self.on_ground = want.1 != dy && want.1 < 0.0;
        self.settle_fall(world, dy);
        if want.0 != dx { self.motion_x = 0.0; }
        if want.1 != dy { self.motion_y = 0.0; }
        if want.2 != dz { self.motion_z = 0.0; }
        if self.makes_steps() && self.vehicle.is_none() { self.step_on(world, self.x - old_x, self.z - old_z); }
        self.touch_blocks(world);

        let wet = self.is_wet(world);
        if any_block(world, &grow(&self.aabb, -0.001, -0.001, -0.001), |id, _, _| matches!(id, 10 | 11 | 51)) {
            if !self.fire_immune { self.hurt(world, None, 1); }
            if !wet {
                self.fire += 1;
                if self.fire == 0 { self.fire = 300; }
            }
        } else if self.fire <= 0 {
            self.fire = -self.fire_resistance;
        }
        if wet && self.fire > 0 {
            let pitch = 1.6 + (self.rand.next_f32() - self.rand.next_f32()) * 0.4;
            self.play_sound(world, "random.fizz", 0.7, pitch);
            self.fire = -self.fire_resistance;
        }
    }

    fn makes_steps(&self) -> bool { self.is_living() && self.behavior().makes_steps() }

    fn step_on(&mut self, world: &mut World, dx: f64, dz: f64) {
        self.walked = (self.walked as f64 + sqrt(dx * dx + dz * dz) as f64 * 0.6) as f32;
        let (x, y, z) = (floor(self.x), floor(self.y - 0.20000000298023224 - self.y_offset as f64), floor(self.z));
        let mut id = world.block_id(x, y, z);
        if world.block_id(x, y - 1, z) == 85 { id = world.block_id(x, y - 1, z); }
        if self.walked > self.next_step as f32 && id > 0 {
            self.next_step += 1;
            let snow = world.block_id(x, y + 1, z) == 78;
            if snow || !matches!(id, 8..=11) {
                let (name, volume, pitch) = step_sound(if snow { 78 } else { id });
                self.play_sound(world, name, volume * 0.15, pitch);
            }
        }
    }

    fn touch_blocks(&mut self, world: &mut World) {
        let b = grow(&self.aabb, -0.001, -0.001, -0.001);
        let (lo, hi) = ([floor(b.min_x), floor(b.min_y), floor(b.min_z)], [floor(b.max_x), floor(b.max_y), floor(b.max_z)]);
        if !world.area_loaded(lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]) { return; }
        for x in lo[0]..=hi[0] { for y in lo[1]..=hi[1] { for z in lo[2]..=hi[2] {
            let id = world.block_id(x, y, z);
            if id > 0 { crate::block::on_entity_collide(world, x, y, z, id, self); }
        }}}
    }

    fn settle_fall(&mut self, world: &mut World, dy: f64) {
        if self.on_ground {
            if self.fall_distance > 0.0 {
                let d = std::mem::take(&mut self.fall_distance);
                self.land(world, d);
            }
        } else if dy < 0.0 {
            self.fall_distance = (self.fall_distance as f64 - dy) as f32;
        }
    }

    fn land(&mut self, world: &mut World, distance: f32) {
        if self.is_living() { self.behavior().land(self, world, distance); } else { pass_fall(self, world, distance); }
    }

    /// The part of a tick every entity shares.
    pub fn base_tick(&mut self, world: &mut World) {
        if self.vehicle.is_some_and(|v| world.entity(v).is_none_or(|v| v.dead)) { self.vehicle = None; }
        self.ticks_existed += 1;
        (self.prev_x, self.prev_y, self.prev_z) = (self.x, self.y, self.z);
        (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
        if any_block(world, &grow(&grow(&self.aabb, 0.0, -0.4000000059604645, 0.0), -0.001, -0.001, -0.001), |id, _, _| matches!(id, 8 | 9)) {
            if !self.in_water && !self.first_tick { self.splash(world); }
            self.fall_distance = 0.0;
            self.in_water = true;
            self.fire = 0;
        } else {
            self.in_water = false;
        }
        if self.fire > 0 {
            if self.fire_immune {
                self.fire = (self.fire - 4).max(0);
            } else {
                if self.fire % 20 == 0 { self.hurt(world, None, 1); }
                self.fire -= 1;
            }
        }
        if self.in_lava(world) && !self.fire_immune {
            self.hurt(world, None, 4);
            self.fire = 600;
        }
        if self.y < -64.0 {
            if self.is_living() { self.hurt(world, None, 4); } else { self.dead = true; }
        }
        self.first_tick = false;
    }

    fn splash(&mut self, world: &mut World) {
        let (mx, my, mz) = (self.motion_x, self.motion_y, self.motion_z);
        let volume = (sqrt(mx * mx * 0.20000000298023224 + my * my + mz * mz * 0.20000000298023224) * 0.2).min(1.0);
        let pitch = 1.0 + (self.rand.next_f32() - self.rand.next_f32()) * 0.4;
        self.play_sound(world, "random.splash", volume, pitch);
        let y = (floor(self.aabb.min_y) as f32 + 1.0) as f64;
        for name in ["bubble", "splash"] {
            let mut i = 0;
            while (i as f32) < 1.0 + self.width * 20.0 {
                let dx = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let dz = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let vy = if name == "bubble" { my - (self.rand.next_f32() * 0.2) as f64 } else { my };
                world.spawn_particle(name, self.x + dx as f64, y, self.z + dz as f64, mx, vy, mz);
                i += 1;
            }
        }
    }

    /// One game tick.
    pub fn tick(&mut self, world: &mut World) { self.behavior().tick(self, world) }

    /// Tick while riding `self.vehicle`.
    pub fn tick_ridden(&mut self, world: &mut World) {
        if self.vehicle.is_none_or(|v| world.entity(v).is_none_or(|v| v.dead)) { self.vehicle = None; return; }
        (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        self.tick(world);
        let Some(v) = self.vehicle.and_then(|v| world.entity(v)) else { return };
        let sunk = if self.is_player() { self.y_offset - 0.5 } else { self.y_offset };
        let seat = v.y + v.seat_height() + sunk as f64;
        let (x, z) = (v.x, v.z);
        self.ride_yaw += (v.yaw - v.prev_yaw) as f64;
        self.ride_pitch += (v.pitch - v.prev_pitch) as f64;
        self.set_position(x, seat, z);
        let turn = |left: &mut f64| {
            while *left >= 180.0 { *left -= 360.0; }
            while *left < -180.0 { *left += 360.0; }
            let step = (*left * 0.5).clamp(-10.0, 10.0);
            *left -= step;
            step
        };
        self.yaw = (self.yaw as f64 + turn(&mut self.ride_yaw)) as f32;
        self.pitch = (self.pitch as f64 + turn(&mut self.ride_pitch)) as f32;
        // Living riders forget their stride.
        self.living.stride = 0.0;
    }

    pub fn seat_height(&self) -> f64 { self.behavior().seat_height(self) }

    pub fn hurt(&mut self, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
        if self.is_living() { return self.behavior().hurt(self, world, by, damage); }
        self.velocity_changed = true;
        false
    }

    /// Mark as gone. The world drops it at the end of its turn.
    pub fn remove(&mut self, world: &mut World) { self.behavior().remove(self, world) }

    pub fn drop_item(&mut self, world: &mut World, id: i32, count: i32, damage: i32, lift: f32) -> i32 {
        let mut item = ItemData::new(stack(id, count, damage));
        item.pickup_delay = 10;
        let mut e = Entity::new(EntityKind::Item(item));
        unseeded::math_random(); // bobbing phase, only drawn on screen
        e.set_size(0.25, 0.25);
        e.y_offset = e.height / 2.0;
        e.set_position(self.x, self.y + lift as f64, self.z);
        e.yaw = (unseeded::math_random() * 360.0) as f32;
        e.motion_x = (unseeded::math_random() * 0.20000000298023224 - 0.10000000149011612) as f32 as f64;
        e.motion_y = 0.20000000298023224;
        e.motion_z = (unseeded::math_random() * 0.20000000298023224 - 0.10000000149011612) as f32 as f64;
        world.spawn_entity(e)
    }
}

/// SWARM-STUB: agent 7 owns item entities.
fn tick_item(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    let EntityKind::Item(item) = &mut e.kind else { return };
    item.age += 1;
    item.pickup_delay -= (item.pickup_delay > 0) as i32;
    if item.age >= 6000 { e.dead = true; }
    e.motion_y -= 0.03999999910593033;
    e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
    let mut drag = 0.98f32;
    if e.on_ground {
        let id = world.block_id(floor(e.x), floor(e.aabb.min_y) - 1, floor(e.z));
        drag = if id > 0 { slipperiness(id) * 0.98 } else { 0.58800006 };
    }
    e.motion_x *= drag as f64;
    e.motion_y *= 0.9800000190734863;
    e.motion_z *= drag as f64;
    if e.on_ground { e.motion_y *= -0.5; }
}

pub(crate) fn pass_fall(e: &Entity, world: &mut World, distance: f32) {
    let Some(id) = e.rider else { return };
    with_entity(world, id, |r, w| r.land(w, distance));
}

/// Take an entity out of the world, let `f` change both, and put it back.
pub fn with_entity<R>(world: &mut World, id: i32, f: impl FnOnce(&mut Entity, &mut World) -> R) -> Option<R> {
    let i = world.entities.iter().position(|e| e.id == id)?;
    let hollow = Entity { id, ..Entity::default() };
    let mut e = std::mem::replace(&mut world.entities[i], hollow);
    let r = f(&mut e, world);
    let i = world.entities.iter().position(|e| e.id == id)?;
    world.entities[i] = e;
    Some(r)
}

/// SWARM-STUB: agent 2 owns the entity loop of a world tick.
pub fn tick_all(world: &mut World) {
    let mut i = 0;
    while i < world.entities.len() {
        let id = world.entities[i].id;
        if let Some(v) = world.entities[i].vehicle {
            if world.entity(v).is_some_and(|v| !v.dead && v.rider == Some(id)) { i += 1; continue; }
            if let Some(v) = world.entity_mut(v) { v.rider = None; }
            world.entities[i].vehicle = None;
        }
        if !world.entities[i].dead { tick_one(world, id, false); }
        let i_now = world.entities.iter().position(|e| e.id == id).unwrap_or(i);
        if world.entities[i_now].dead { world.entities.remove(i_now); world.events.push(crate::events::Event::EntityRemoved { id }); i = i_now; } else { i = i_now + 1; }
    }
}

fn tick_one(world: &mut World, id: i32, riding: bool) {
    let Some(e) = world.entity(id) else { return };
    let (x, z) = (floor(e.x), floor(e.z));
    if !world.area_loaded(x - 32, 0, z - 32, x + 32, 127, z + 32) { return; }
    with_entity(world, id, |e, w| {
        (e.prev_yaw, e.prev_pitch) = (e.yaw, e.pitch);
        if riding { e.tick_ridden(w); } else { e.tick(w); }
    });
    let Some(rider) = world.entity(id).and_then(|e| e.rider) else { return };
    if world.entity(rider).is_some_and(|r| !r.dead && r.vehicle == Some(id)) {
        tick_one(world, rider, true);
    } else {
        if let Some(r) = world.entity_mut(rider) { r.vehicle = None; }
        if let Some(e) = world.entity_mut(id) { e.rider = None; }
    }
}

// --- block facts and box helpers ---

/// Does the block's material stop movement?
pub fn blocks_movement(id: u8) -> bool {
    !matches!(id, 0 | 6 | 8..=11 | 27 | 28 | 31 | 32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94)
}
pub fn is_liquid(id: u8) -> bool { matches!(id, 8..=11) }
/// A full cube of a solid material: mobs may stand on it and choke in it.
pub fn is_normal_cube(world: &World, x: i32, y: i32, z: i32) -> bool {
    matches!(world.block_id(x, y, z), 1..=5 | 7 | 12..=17 | 19 | 21..=25 | 35 | 41..=43 | 45 | 47..=49 | 52 | 54 | 56..=58 | 61 | 62 | 73 | 74 | 80 | 82 | 84 | 86..=89 | 91 | 95)
}
pub fn slipperiness(id: u8) -> f32 { if id == 79 { 0.98 } else { 0.6 } }

fn step_sound(id: u8) -> (&'static str, f32, f32) {
    match id {
        2 | 6 | 18 | 19 | 31 | 32 | 37..=40 | 46 | 59 | 83 => ("step.grass", 1.0, 1.0),
        3 | 13 | 60 | 82 => ("step.gravel", 1.0, 1.0),
        5 | 17 | 47 | 50 | 51 | 53 | 54 | 58 | 63..=65 | 68 | 69 | 72 | 75 | 76 | 85 | 86 | 91 | 93..=96 => ("step.wood", 1.0, 1.0),
        12 | 88 => ("step.sand", 1.0, 1.0),
        35 | 78 | 80 | 81 | 92 => ("step.cloth", 1.0, 1.0),
        27 | 28 | 41 | 42 | 52 | 57 | 66 | 71 => ("step.stone", 1.0, 1.5),
        _ => ("step.stone", 1.0, 1.0),
    }
}

/// Share of the block above the liquid's surface.
fn liquid_gap(meta: u8) -> f32 { (if meta >= 8 { 0 } else { meta } + 1) as f32 / 9.0 }

/// SWARM-STUB: agent 2 owns the light table and the half-slab rule.
pub fn brightness_at(world: &World, x: i32, y: i32, z: i32) -> f32 {
    let dark = 1.0 - world.light_value(x, y, z) as f32 / 15.0;
    (1.0 - dark) / (dark * 3.0 + 1.0) * 0.95 + 0.05
}
/// SWARM-STUB: agent 2 owns the weather.
pub fn raining_at(_world: &World, _x: i32, _y: i32, _z: i32) -> bool { false }

pub fn grow(b: &Aabb, x: f64, y: f64, z: f64) -> Aabb {
    Aabb::new(b.min_x - x, b.min_y - y, b.min_z - z, b.max_x + x, b.max_y + y, b.max_z + z)
}

fn sweep(b: &Aabb, x: f64, y: f64, z: f64) -> Aabb {
    Aabb::new(b.min_x + x.min(0.0), b.min_y + y.min(0.0), b.min_z + z.min(0.0), b.max_x + x.max(0.0), b.max_y + y.max(0.0), b.max_z + z.max(0.0))
}

/// Shorten a move along one axis so `b` stops at the wall `c`.
fn clip(c: &Aabb, b: &Aabb, d: f64, axis: usize) -> f64 {
    let lo = |a: &Aabb| [a.min_x, a.min_y, a.min_z];
    let hi = |a: &Aabb| [a.max_x, a.max_y, a.max_z];
    let (cl, ch, bl, bh) = (lo(c), hi(c), lo(b), hi(b));
    if (0..3).any(|i| i != axis && (bh[i] <= cl[i] || bl[i] >= ch[i])) { return d; }
    if d > 0.0 && bh[axis] <= cl[axis] { return d.min(cl[axis] - bh[axis]); }
    if d < 0.0 && bl[axis] >= ch[axis] { return d.max(ch[axis] - bl[axis]); }
    d
}

pub fn any_block(world: &World, b: &Aabb, test: impl Fn(u8, u8, i32) -> bool) -> bool {
    let (x0, y0, z0) = (floor(b.min_x), floor(b.min_y), floor(b.min_z));
    let (x1, y1, z1) = (floor(b.max_x + 1.0), floor(b.max_y + 1.0), floor(b.max_z + 1.0));
    (x0..x1).any(|x| (y0..y1).any(|y| (z0..z1).any(|z| test(world.block_id(x, y, z), world.block_meta(x, y, z), y))))
}

pub fn any_liquid(world: &World, b: &Aabb) -> bool {
    let low = |v: f64| floor(v) - (v < 0.0) as i32;
    (low(b.min_x)..floor(b.max_x + 1.0)).any(|x| (low(b.min_y)..floor(b.max_y + 1.0)).any(|y| {
        (low(b.min_z)..floor(b.max_z + 1.0)).any(|z| is_liquid(world.block_id(x, y, z)))
    }))
}

/// The closest player within `range`, or at any distance when `range` is negative.
pub fn closest_player(world: &World, x: f64, y: f64, z: f64, range: f64) -> Option<&Entity> {
    let mut best: Option<(&Entity, f64)> = None;
    for p in world.entities.iter().filter(|e| e.is_player()) {
        let d = p.distance_sq(x, y, z);
        if (range < 0.0 || d < range * range) && best.is_none_or(|(_, b)| d < b) { best = Some((p, d)); }
    }
    best.map(|(p, _)| p)
}

/// Do any entities that block placement stand here?
pub fn is_occupied(world: &World, area: &Aabb) -> bool {
    world.entities_in_aabb(area).into_iter().any(|id| world.entity(id).is_some_and(|e| !e.dead && e.kind.prevents_spawning()))
}

/// SWARM-STUB: `World::ray_trace` (agents 2 and 3) replaces this. Is the straight line free of blocks?
pub fn clear_line(world: &World, from: (f64, f64, f64), to: (f64, f64, f64)) -> bool {
    let mut p = [from.0, from.1, from.2];
    let end = [to.0, to.1, to.2];
    let mut cell = p.map(floor);
    let goal = end.map(floor);
    let solid = |c: [i32; 3]| {
        let id = world.block_id(c[0], c[1], c[2]);
        id != 0 && !is_liquid(id) && id != 51
    };
    if solid(cell) { return false; }
    for _ in 0..=200 {
        if cell == goal { return true; }
        let d = [end[0] - p[0], end[1] - p[1], end[2] - p[2]];
        let mut plane = [999.0; 3];
        let mut t = [999.0; 3];
        for i in 0..3 {
            if goal[i] == cell[i] { continue; }
            plane[i] = cell[i] as f64 + (goal[i] > cell[i]) as i32 as f64;
            t[i] = (plane[i] - p[i]) / d[i];
        }
        let axis = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
        for i in 0..3 { p[i] = if i == axis { plane[i] } else { p[i] + d[i] * t[axis] }; }
        let backwards = goal[axis] < cell[axis];
        cell = p.map(floor);
        cell[axis] -= backwards as i32;
        if solid(cell) { return false; }
    }
    true
}

/// SWARM-STUB: agent 2 owns the weather.
pub fn thundering(_world: &World) -> bool { false }

/// Light of a block with the sun at full strength.
pub fn full_light(world: &World, x: i32, y: i32, z: i32) -> i32 {
    if y < 0 { return 0; }
    let y = y.min(127);
    world.sky_light(x, y, z).max(world.block_light(x, y, z)) as i32
}

/// SWARM-STUB: agent 7 owns explosions.
pub fn explode(_world: &mut World, _source: &mut Entity, _power: f32) {}
