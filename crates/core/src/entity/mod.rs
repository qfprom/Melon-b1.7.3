//! Entities: the state they share, the exact Beta movement step, and how one acts on another.
//!
//! `World::entities` owns every entity. One that is being ticked is taken out of the list while a stand-in
//! ([`EntityKind::None`]) holds its place, so code can use `&mut Entity` and `&mut World` side by side.
//! Entities refer to each other by ID; [`with_entity`] gives access to another one. What a kind does
//! differently goes through [`Behavior`].
mod behavior;
pub mod env;
pub mod kind;
pub mod living;
pub mod mobs;
pub mod objects;
pub mod pathfinding;
pub mod player;
pub mod spawner;
pub mod unseeded;

pub use behavior::{base_lightning, Behavior};
pub use env::*;
pub use kind::*;
pub use living::{Attacker, Living};
pub use player::{new_player, PlayerData};

use crate::item::ItemStack;
use crate::java_random::JavaRandom;
use crate::math_helper::{abs_max, cos, sin, sqrt_d, sqrt_f};
use crate::physics::{Aabb, BlockHit, Vec3};
use crate::world::World;

/// Bits of `Entity::flags`, as sent in entity metadata.
pub const FLAG_BURNING: u8 = 0;
pub const FLAG_SNEAKING: u8 = 1;
pub const FLAG_RIDING: u8 = 2;

pub const FULL_AIR: i32 = 300;

#[derive(Debug, Clone)]
pub struct Entity {
    /// Picked by the world when it is 0 on spawning.
    pub id: i32,
    /// Position. `y` is `y_offset` above the bottom of the box (the eyes, for a player).
    pub x: f64, pub y: f64, pub z: f64,
    /// Position one tick ago.
    pub prev_x: f64, pub prev_y: f64, pub prev_z: f64,
    pub motion_x: f64, pub motion_y: f64, pub motion_z: f64,
    pub yaw: f32, pub pitch: f32, pub prev_yaw: f32, pub prev_pitch: f32,
    pub width: f32, pub height: f32, pub y_offset: f32,
    /// Highest ledge it walks up without jumping.
    pub step_height: f32,
    /// How far the body has sunk while gliding up a step or sneaking. Fades by itself.
    pub y_slide: f32,
    pub aabb: Aabb,
    pub on_ground: bool,
    pub collided_horizontally: bool, pub collided_vertically: bool,
    /// Set while touching a web; slows the next move.
    pub in_web: bool,
    pub in_water: bool,
    /// False: touching anything cancels the whole move instead of sliding along it.
    pub slides: bool,
    pub no_clip: bool,
    /// Share of a push from another entity that is ignored.
    pub push_resistance: f32,
    pub fall_distance: f32,
    /// Ticks left burning. Negative while not on fire: ticks it can stand in fire before burning.
    pub fire: i32,
    pub fire_resistance: i32,
    pub fire_immune: bool,
    pub air: i32,
    pub walked: f32, pub prev_walked: f32,
    /// `walked` at which the next step sound plays.
    pub next_step: i32,
    /// Ticks in which only a stronger hit counts, and then only the difference. Starts at 20, ends at 10.
    pub hurt_resist: i32,
    pub ticks_existed: i32,
    pub first_tick: bool,
    /// Motion changed by a hit and must be sent to clients.
    pub velocity_changed: bool,
    pub flags: u8,
    /// Nothing can be placed over it.
    pub prevents_spawning: bool,
    /// Turn of the vehicle the rider's view has not followed yet.
    pub ride_yaw: f64, pub ride_pitch: f64,
    pub rand: JavaRandom,
    pub dead: bool,
    pub rider: Option<i32>,
    pub vehicle: Option<i32>,
    /// Only meaningful when [`Entity::is_living`].
    pub living: Living,
    pub kind: EntityKind,
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: 0, x: 0.0, y: 0.0, z: 0.0, prev_x: 0.0, prev_y: 0.0, prev_z: 0.0,
            motion_x: 0.0, motion_y: 0.0, motion_z: 0.0, yaw: 0.0, pitch: 0.0, prev_yaw: 0.0, prev_pitch: 0.0,
            width: 0.6, height: 1.8, y_offset: 0.0, step_height: 0.0, y_slide: 0.0, aabb: Aabb::default(),
            on_ground: false, collided_horizontally: false, collided_vertically: false, in_web: false, in_water: false,
            slides: true, no_clip: false, push_resistance: 0.0, fall_distance: 0.0,
            fire: 0, fire_resistance: 1, fire_immune: false, air: FULL_AIR, walked: 0.0, prev_walked: 0.0, next_step: 1,
            hurt_resist: 0, ticks_existed: 0, first_tick: true, velocity_changed: false, flags: 0, prevents_spawning: false,
            ride_yaw: 0.0, ride_pitch: 0.0, rand: JavaRandom::new(0), dead: false, rider: None, vehicle: None,
            living: Living::default(), kind: EntityKind::None,
        }
    }
}

impl Entity {
    /// A new entity at the origin with its kind's size, health and settings. Place it with [`Entity::place`]
    /// and hand it to `World::spawn_entity`. Random details of a kind (item hop, egg timer) are up to its module.
    pub fn new(kind: EntityKind) -> Self {
        let mut e = Self { rand: unseeded::new_random(), ..Self::default() };
        let size = kind.dimensions();
        (e.width, e.height) = (size.width, size.height);
        e.y_offset = match size.anchor { Anchor::Feet => 0.0, Anchor::Center => size.height / 2.0, Anchor::Eyes => 1.62 };
        e.fire_immune = kind.immune_to_fire();
        e.prevents_spawning = kind.prevents_spawning();
        if kind.is_living() { living::set_up(&mut e, &kind); }
        e.kind = kind;
        e.set_position(0.0, 0.0, 0.0);
        e
    }

    pub fn behavior(&self) -> &'static dyn Behavior { behavior::of(&self.kind) }
    pub fn is_player(&self) -> bool { matches!(self.kind, EntityKind::Player(_)) }
    pub fn is_minecart(&self) -> bool { matches!(self.kind, EntityKind::Minecart(_)) }
    pub fn is_living(&self) -> bool { self.kind.is_living() }
    /// Neither removed nor dying.
    pub fn is_alive(&self) -> bool { !self.dead && (!self.is_living() || self.living.health > 0) }
    pub fn bounding_box(&self) -> Aabb { self.aabb }

    pub fn flag(&self, bit: u8) -> bool { self.flags & (1 << bit) != 0 }
    pub fn set_flag(&mut self, bit: u8, on: bool) { self.flags = self.flags & !(1 << bit) | (on as u8) << bit; }
    pub fn is_sneaking(&self) -> bool { self.behavior().is_sneaking(self) }
    /// Nothing can be built where it stands.
    pub fn blocks_building(&self) -> bool { self.prevents_spawning }
    pub fn is_sleeping(&self) -> bool { matches!(&self.kind, EntityKind::Player(p) if p.sleeping) }
    /// In bed for long enough to skip the night.
    pub fn is_fully_asleep(&self) -> bool { matches!(&self.kind, EntityKind::Player(p) if p.sleeping && p.sleep_timer >= player::FULL_SLEEP) }
    /// Morning: get up, and respawn at this bed from now on.
    pub fn wake_up(&mut self, world: &mut World) { if self.is_player() { player::wake_up(self, world, false, true); } }
    pub fn is_burning(&self) -> bool { self.fire > 0 || self.flag(FLAG_BURNING) }

    // --- shortcuts to what the kind does ---

    /// One game tick.
    pub fn tick(&mut self, world: &mut World) { self.behavior().tick(self, world) }
    /// In a bed.
    pub fn is_sleeping(&self) -> bool { matches!(&self.kind, EntityKind::Player(p) if p.sleeping) }
    /// In a bed for long enough to skip the night.
    pub fn is_fully_asleep(&self) -> bool { matches!(&self.kind, EntityKind::Player(p) if p.sleeping && p.sleep_timer >= 100) }
    /// Blocks may not be placed inside this entity.
    pub fn blocks_building(&self) -> bool { self.prevents_spawning }
    /// Get out of bed because morning came.
    pub fn wake_up(&mut self, world: &mut World) { player::wake_up(self, world, false, true) }

    /// One game tick while riding `self.vehicle`.
    pub fn tick_ridden(&mut self, world: &mut World) { self.behavior().tick_ridden(self, world) }
    pub fn move_entity(&mut self, world: &mut World, dx: f64, dy: f64, dz: f64) { self.behavior().move_entity(self, world, dx, dy, dz) }
    pub fn hurt(&mut self, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool { self.behavior().hurt(self, world, by, damage) }
    pub fn remove(&mut self, world: &mut World) { self.behavior().remove(self, world) }
    pub fn eye_height(&self) -> f32 { self.behavior().eye_height(self) }
    pub fn pos(&self) -> Vec3 { Vec3::new(self.x, self.y, self.z) }
    pub fn eyes(&self) -> Vec3 { Vec3::new(self.x, self.y + self.eye_height() as f64, self.z) }
    pub fn seat_height(&self) -> f64 { self.behavior().seat_height(self) }

    // --- position ---

    pub fn set_size(&mut self, width: f32, height: f32) { (self.width, self.height) = (width, height); }

    /// Move the entity and its box there, through anything.
    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        (self.x, self.y, self.z) = (x, y, z);
        let half = (self.width / 2.0) as f64;
        let bottom = y - self.y_offset as f64 + self.y_slide as f64;
        self.aabb = Aabb::new(x - half, bottom, z - half, x + half, bottom + self.height as f64, z + half);
    }

    pub fn set_rotation(&mut self, yaw: f32, pitch: f32) { (self.yaw, self.pitch) = (yaw % 360.0, pitch % 360.0); }

    /// Put the feet here, facing this way, with no movement to interpolate.
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        let y = y + self.y_offset as f64;
        (self.prev_x, self.prev_y, self.prev_z) = (x, y, z);
        (self.yaw, self.pitch) = (yaw, pitch);
        self.set_position(x, y, z);
    }

    /// Like [`Entity::place`] with `y` taken as the entity's own `y`, as position packets do.
    pub fn place_exactly(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        (self.prev_x, self.prev_y, self.prev_z) = (x, y, z);
        self.y_slide = 0.0;
        self.set_position(x, y, z);
        self.set_rotation(yaw, pitch);
        (self.prev_yaw, self.prev_pitch) = (yaw, pitch);
    }

    /// Mouse look, in the game's units of 0.15 degrees. The pitch stops straight up and down.
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        let (old_yaw, old_pitch) = (self.yaw, self.pitch);
        self.yaw = (self.yaw as f64 + yaw as f64 * 0.15) as f32;
        self.pitch = ((self.pitch as f64 - pitch as f64 * 0.15) as f32).clamp(-90.0, 90.0);
        self.prev_pitch += self.pitch - old_pitch;
        self.prev_yaw += self.yaw - old_yaw;
    }

    /// Lift the entity until it is clear of blocks, then stop it.
    pub fn rise_clear(&mut self, world: &World) {
        while self.y > 0.0 {
            self.set_position(self.x, self.y, self.z);
            if obstacles(world, self, &self.aabb).is_empty() { break; }
            self.y += 1.0;
        }
        (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        self.pitch = 0.0;
    }

    pub fn distance_sq(&self, x: f64, y: f64, z: f64) -> f64 {
        let (dx, dy, dz) = (self.x - x, self.y - y, self.z - z);
        dx * dx + dy * dy + dz * dz
    }
    pub fn distance_to(&self, o: &Entity) -> f32 {
        let (dx, dy, dz) = ((self.x - o.x) as f32, (self.y - o.y) as f32, (self.z - o.z) as f32);
        sqrt_f(dx * dx + dy * dy + dz * dz)
    }

    // --- sounds ---

    pub fn play_sound(&self, world: &mut World, name: &'static str, volume: f32, pitch: f32) {
        world.play_sound(self.x, self.y - self.y_offset as f64, self.z, name, volume, pitch);
    }
    /// Difference of two random floats, in -1..1.
    pub fn spread(&mut self) -> f32 {
        let a = self.rand.next_f32();
        a - self.rand.next_f32()
    }
    /// Voice pitch: one plus a small wobble.
    pub fn wobble(&mut self) -> f32 { self.spread() * 0.2 + 1.0 }

    // --- surroundings ---

    pub fn brightness(&self, world: &World) -> f32 {
        let y = floor(self.y - self.y_offset as f64 + (self.aabb.max_y - self.aabb.min_y) * 0.66);
        let b = &self.aabb;
        let loaded = world.area_loaded(floor(b.min_x), floor(b.min_y), floor(b.min_z), floor(b.max_x), floor(b.max_y), floor(b.max_z));
        if loaded { brightness_at(world, floor(self.x), y, floor(self.z)) } else { 0.0 }
    }

    /// Standing in rain or water?
    pub fn is_wet(&self, world: &World) -> bool { self.in_water || raining_at(world, floor(self.x), floor(self.y), floor(self.z)) }

    pub fn in_lava(&self, world: &World) -> bool {
        any_block(world, &self.aabb.expand(-0.10000000149011612, -0.4000000059604645, -0.10000000149011612), |id, _, _| is_lava(id))
    }

    /// Are the eyes under the surface of a liquid that passes `test`?
    pub fn eyes_in(&self, world: &World, test: fn(u8) -> bool) -> bool {
        let eye = self.y + self.eye_height() as f64;
        let (x, y, z) = (floor(self.x), floor(eye), floor(self.z));
        test(world.block_id(x, y, z)) && {
            let gap = liquid_gap(world.block_meta(x, y, z)) - 0.11111111;
            eye < ((y + 1) as f32 - gap) as f64
        }
    }
    pub fn eyes_in_water(&self, world: &World) -> bool { self.eyes_in(world, is_water) }

    pub fn is_inside_block(&self, world: &World) -> bool { self.behavior().is_inside_block(self, world) }

    /// Is any corner of a small box around the eyes inside a full block?
    pub fn base_is_inside_block(&self, world: &World) -> bool {
        (0..8).any(|i| {
            let side = |bit: i32, length: f32| ((i >> bit & 1) as f32 - 0.5) * length;
            let (dx, dy, dz) = (side(0, self.width) * 0.9, side(1, 0.1), side(2, self.width) * 0.9);
            is_normal_cube(world, floor(self.x + dx as f64), floor(self.y + self.eye_height() as f64 + dy as f64), floor(self.z + dz as f64))
        })
    }

    /// Would the body be free of blocks and liquid after moving this far?
    pub fn fits_after(&self, world: &World, dx: f64, dy: f64, dz: f64) -> bool {
        let b = self.aabb.offset(dx, dy, dz);
        obstacles(world, self, &b).is_empty() && !any_liquid(world, &b)
    }

    // --- the part of a tick every entity shares ---

    pub fn base_tick(&mut self, world: &mut World) {
        if self.vehicle.is_some_and(|v| world.entity(v).is_none_or(|v| v.dead)) { self.vehicle = None; }
        self.ticks_existed += 1;
        self.prev_walked = self.walked;
        (self.prev_x, self.prev_y, self.prev_z) = (self.x, self.y, self.z);
        (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
        if self.behavior().touch_water(self, world) {
            if !self.in_water && !self.first_tick { self.splash(world); }
            self.fall_distance = 0.0;
            self.in_water = true;
            self.fire = 0;
        } else {
            self.in_water = false;
        }
        if world.remote {
            self.fire = 0;
        } else if self.fire > 0 {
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
        if self.y < -64.0 { self.behavior().fall_into_void(self, world); }
        if !world.remote {
            self.set_flag(FLAG_BURNING, self.fire > 0);
            self.set_flag(FLAG_RIDING, self.vehicle.is_some());
        }
        self.first_tick = false;
    }

    pub fn base_touch_water(&mut self, world: &World) -> bool {
        let b = self.aabb.expand(0.0, -0.4000000059604645, 0.0).contract(0.001, 0.001, 0.001);
        wade(world, &b, self)
    }

    fn splash(&mut self, world: &mut World) {
        let (mx, my, mz) = (self.motion_x, self.motion_y, self.motion_z);
        let volume = (sqrt_d(mx * mx * 0.20000000298023224 + my * my + mz * mz * 0.20000000298023224) * 0.2).min(1.0);
        let pitch = 1.0 + self.spread() * 0.4;
        self.play_sound(world, "random.splash", volume, pitch);
        self.splash_particles(world);
    }

    pub fn splash_particles(&mut self, world: &mut World) {
        let (mx, my, mz) = (self.motion_x, self.motion_y, self.motion_z);
        let y = (floor(self.aabb.min_y) as f32 + 1.0) as f64;
        let drops = (1.0 + self.width * 20.0).ceil() as i32;
        for name in ["bubble", "splash"] {
            for _ in 0..drops {
                let dx = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let dz = (self.rand.next_f32() * 2.0 - 1.0) * self.width;
                let vy = if name == "bubble" { my - (self.rand.next_f32() * 0.2) as f64 } else { my };
                world.spawn_particle(name, self.x + dx as f64, y, self.z + dz as f64, mx, vy, mz);
            }
        }
    }

    // --- moving ---

    /// Add walking speed in the direction the entity faces.
    pub fn accelerate(&mut self, strafe: f32, forward: f32, speed: f32) {
        let len = sqrt_f(strafe * strafe + forward * forward);
        if len < 0.01 { return; }
        let k = speed / len.max(1.0);
        let (strafe, forward) = (strafe * k, forward * k);
        let angle = self.yaw * 3.1415927 / 180.0;
        let (s, c) = (sin(angle), cos(angle));
        self.motion_x += (strafe * c - forward * s) as f64;
        self.motion_z += (forward * c + strafe * s) as f64;
    }

    /// Move by up to (dx, dy, dz): stop at blocks, climb steps, keep sneakers on ledges. Then everything
    /// contact causes: landing, step sounds, cactus, fire.
    pub fn base_move(&mut self, world: &mut World, mut dx: f64, mut dy: f64, mut dz: f64) {
        if self.no_clip {
            self.aabb = self.aabb.offset(dx, dy, dz);
            self.follow_box();
            return;
        }
        self.y_slide *= 0.4;
        let (old_x, old_z) = (self.x, self.z);
        if self.in_web {
            self.in_web = false;
            dx *= 0.25;
            dy *= 0.05000000074505806;
            dz *= 0.25;
            (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
        }
        let careful = self.on_ground && self.is_sneaking();
        if careful {
            // Shorten the move until there is something to stand on one block down.
            while dx != 0.0 && obstacles(world, self, &self.aabb.offset(dx, -1.0, 0.0)).is_empty() { dx = shorten(dx); }
            while dz != 0.0 && obstacles(world, self, &self.aabb.offset(0.0, -1.0, dz)).is_empty() { dz = shorten(dz); }
        }

        let want = [dx, dy, dz];
        let start = self.aabb;
        let (mut moved, landed) = self.slide(&obstacles(world, self, &start.stretch(dx, dy, dz)), want, want);
        let standing = self.on_ground || landed;
        let blocked = |m: &[f64; 3]| want[0] != m[0] || want[2] != m[2];
        if self.step_height > 0.0 && standing && (careful || self.y_slide < 0.05) && blocked(&moved) {
            // Try again from the start, a step higher, and keep whichever got further.
            let (flat, flat_box) = (moved, self.aabb);
            let up = self.step_height as f64;
            let boxes = obstacles(world, self, &start.stretch(dx, up, dz));
            self.aabb = start;
            (moved, _) = self.slide(&boxes, [dx, up, dz], want);
            if !self.slides && want[1] != moved[1] {
                moved = [0.0; 3];
            } else {
                moved[1] = boxes.iter().fold(-up, |d, b| b.clip_y(&self.aabb, d));
                self.aabb = self.aabb.offset(0.0, moved[1], 0.0);
            }
            if flat[0] * flat[0] + flat[2] * flat[2] >= moved[0] * moved[0] + moved[2] * moved[2] {
                moved = flat;
                self.aabb = flat_box;
            } else {
                let rise = self.aabb.min_y - self.aabb.min_y as i32 as f64;
                if rise > 0.0 { self.y_slide = (self.y_slide as f64 + (rise + 0.01)) as f32; }
            }
        }

        self.follow_box();
        self.collided_horizontally = blocked(&moved);
        self.collided_vertically = want[1] != moved[1];
        self.on_ground = self.collided_vertically && want[1] < 0.0;
        self.track_fall(world, moved[1]);
        if want[0] != moved[0] { self.motion_x = 0.0; }
        if want[1] != moved[1] { self.motion_y = 0.0; }
        if want[2] != moved[2] { self.motion_z = 0.0; }

        let (walked_x, walked_z) = (self.x - old_x, self.z - old_z);
        if self.behavior().makes_steps() && !careful && self.vehicle.is_none() { self.step_on(world, walked_x, walked_z); }
        self.touch_blocks(world);
        self.touch_fire(world);
    }

    /// Move the box by `d` as far as the obstacles allow: up or down first, then along x, then z. Returns the
    /// distance moved, and whether a downward `want` was cut short.
    fn slide(&mut self, boxes: &[Aabb], mut d: [f64; 3], want: [f64; 3]) -> ([f64; 3], bool) {
        let stop = |d: &mut [f64; 3], axis: usize, slides: bool| if !slides && want[axis] != d[axis] { *d = [0.0; 3]; };
        d[1] = boxes.iter().fold(d[1], |d, b| b.clip_y(&self.aabb, d));
        self.aabb = self.aabb.offset(0.0, d[1], 0.0);
        stop(&mut d, 1, self.slides);
        let landed = want[1] != d[1] && want[1] < 0.0;
        d[0] = boxes.iter().fold(d[0], |d, b| b.clip_x(&self.aabb, d));
        self.aabb = self.aabb.offset(d[0], 0.0, 0.0);
        stop(&mut d, 0, self.slides);
        d[2] = boxes.iter().fold(d[2], |d, b| b.clip_z(&self.aabb, d));
        self.aabb = self.aabb.offset(0.0, 0.0, d[2]);
        stop(&mut d, 2, self.slides);
        (d, landed)
    }

    /// Set the position from the box.
    pub fn follow_box(&mut self) {
        self.x = (self.aabb.min_x + self.aabb.max_x) / 2.0;
        self.y = self.aabb.min_y + self.y_offset as f64 - self.y_slide as f64;
        self.z = (self.aabb.min_z + self.aabb.max_z) / 2.0;
    }

    fn track_fall(&mut self, world: &mut World, dy: f64) {
        if self.on_ground {
            if self.fall_distance > 0.0 {
                self.behavior().land(self, world, self.fall_distance);
                self.fall_distance = 0.0;
            }
        } else if dy < 0.0 {
            self.fall_distance = (self.fall_distance as f64 - dy) as f32;
        }
    }

    /// Count the distance walked. About once per block, make a step sound and tell the block.
    fn step_on(&mut self, world: &mut World, dx: f64, dz: f64) {
        self.walked = (self.walked as f64 + sqrt_d(dx * dx + dz * dz) as f64 * 0.6) as f32;
        let (x, y, z) = (floor(self.x), floor(self.y - 0.20000000298023224 - self.y_offset as f64), floor(self.z));
        let id = if world.block_id(x, y - 1, z) == FENCE { FENCE } else { world.block_id(x, y, z) };
        if self.walked <= self.next_step as f32 || id == 0 { return; }
        self.next_step += 1;
        let snowy = world.block_id(x, y + 1, z) == SNOW_LAYER;
        if snowy || !is_liquid(id) {
            let (name, volume, pitch) = step_sound(if snowy { SNOW_LAYER } else { id });
            self.play_sound(world, name, volume * 0.15, pitch);
        }
        crate::block::on_entity_walk(world, x, y, z, id, self);
    }

    /// Tell every block the body reaches into: cactus, web, portal, pressure plate.
    fn touch_blocks(&mut self, world: &mut World) {
        let b = self.aabb;
        let lo = [b.min_x, b.min_y, b.min_z].map(|v| floor(v + 0.001));
        let hi = [b.max_x, b.max_y, b.max_z].map(|v| floor(v - 0.001));
        if !world.area_loaded(lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]) { return; }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let id = world.block_id(x, y, z);
                    if id > 0 { crate::block::on_entity_collide(world, x, y, z, id, self); }
                }
            }
        }
    }

    fn touch_fire(&mut self, world: &mut World) {
        let wet = self.is_wet(world);
        if is_burning(world, &self.aabb.contract(0.001, 0.001, 0.001)) {
            self.behavior().burn(self, world, 1);
            if !wet {
                self.fire += 1;
                if self.fire == 0 { self.fire = 300; }
            }
        } else if self.fire <= 0 {
            self.fire = -self.fire_resistance;
        }
        if wet && self.fire > 0 {
            let pitch = 1.6 + self.spread() * 0.4;
            self.play_sound(world, "random.fizz", 0.7, pitch);
            self.fire = -self.fire_resistance;
        }
    }

    /// Two bodies overlap: move them apart, harder the closer they are.
    pub fn base_push(&mut self, _world: &mut World, other: &mut Entity) {
        if other.rider == Some(self.id) || other.vehicle == Some(self.id) { return; }
        let (dx, dz) = (other.x - self.x, other.z - self.z);
        let far = abs_max(dx, dz);
        if far < 0.009999999776482582 { return; }
        let root = sqrt_d(far) as f64;
        let near = (1.0 / root).min(1.0);
        let give = (1.0 - self.push_resistance) as f64;
        let share = |d: f64| d / root * near * 0.05000000074505806 * give;
        let (dx, dz) = (share(dx), share(dz));
        self.behavior().add_velocity(self, -dx, 0.0, -dz);
        other.behavior().add_velocity(other, dx, 0.0, dz);
    }

    /// Nudge an entity whose centre is stuck in a full block towards the nearest open side.
    pub fn push_out_of_block(&mut self, world: &World, x: f64, y: f64, z: f64) {
        let (bx, by, bz) = (floor(x), floor(y), floor(z));
        if !is_normal_cube(world, bx, by, bz) { return; }
        let (fx, fy, fz) = (x - bx as f64, y - by as f64, z - bz as f64);
        let ways = [([-1, 0, 0], fx), ([1, 0, 0], 1.0 - fx), ([0, -1, 0], fy), ([0, 1, 0], 1.0 - fy), ([0, 0, -1], fz), ([0, 0, 1], 1.0 - fz)];
        let mut best = ([0, 0, 0], 9999.0);
        for (way, far) in ways {
            if far < best.1 && !is_normal_cube(world, bx + way[0], by + way[1], bz + way[2]) { best = (way, far); }
        }
        let speed = self.rand.next_f32() * 0.2 + 0.1;
        for (motion, way) in [&mut self.motion_x, &mut self.motion_y, &mut self.motion_z].into_iter().zip(best.0) {
            if way != 0 { *motion = (way as f32 * speed) as f64; }
        }
    }

    // --- riding ---

    /// Stop riding, then ride `other`. Mounting the current vehicle again, or `None`, only dismounts.
    pub fn mount(&mut self, world: &mut World, other: Option<i32>) {
        (self.ride_yaw, self.ride_pitch) = (0.0, 0.0);
        let old = self.vehicle.take();
        if let Some(v) = old.and_then(|v| world.entity_mut(v)) {
            v.rider = None;
            let (x, y, z) = (v.x, v.aabb.min_y + v.height as f64, v.z);
            if other.is_none() || other == old { self.place(x, y, z, self.yaw, self.pitch); }
        }
        let Some(v) = other.filter(|_| other != old).and_then(|id| world.entity_mut(id)) else { return };
        let bumped = v.rider.replace(self.id);
        self.vehicle = other;
        if let Some(b) = bumped.and_then(|b| world.entity_mut(b)) { b.vehicle = None; }
    }

    /// Mount `vehicle`, which is itself taken out of the world (it is handling a right click).
    pub fn mount_held(&mut self, world: &mut World, vehicle: &mut Entity) {
        (self.ride_yaw, self.ride_pitch) = (0.0, 0.0);
        if self.vehicle == Some(vehicle.id) {
            self.vehicle = None;
            vehicle.rider = None;
            self.place(vehicle.x, vehicle.aabb.min_y + vehicle.height as f64, vehicle.z, self.yaw, self.pitch);
            return;
        }
        if let Some(v) = self.vehicle.and_then(|v| world.entity_mut(v)) { v.rider = None; }
        if let Some(r) = vehicle.rider.and_then(|r| world.entity_mut(r)) { r.vehicle = None; }
        self.vehicle = Some(vehicle.id);
        vehicle.rider = Some(self.id);
    }

    pub fn base_tick_ridden(&mut self, world: &mut World) {
        (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
        if self.vehicle.is_none_or(|v| world.entity(v).is_none_or(|v| v.dead)) { self.vehicle = None; }
        if self.vehicle.is_some() {
            (self.motion_x, self.motion_y, self.motion_z) = (0.0, 0.0, 0.0);
            self.tick(world);
            if let Some(v) = self.vehicle.and_then(|v| world.entity(v)) {
                v.behavior().seat_rider(v, self);
                self.ride_yaw += (v.yaw - v.prev_yaw) as f64;
                self.ride_pitch += (v.pitch - v.prev_pitch) as f64;
                // The view follows half of the turn that is left, 10 degrees at most.
                let follow = |left: &mut f64| {
                    while *left >= 180.0 { *left -= 360.0; }
                    while *left < -180.0 { *left += 360.0; }
                    let step = (*left * 0.5).clamp(-10.0, 10.0);
                    *left -= step;
                    step
                };
                self.yaw = (self.yaw as f64 + follow(&mut self.ride_yaw)) as f32;
                self.pitch = (self.pitch as f64 + follow(&mut self.ride_pitch)) as f32;
            }
        }
        if self.is_living() {
            self.living.prev_stride = self.living.stride;
            self.living.stride = 0.0;
        }
    }

    pub fn base_seat_rider(&self, rider: &mut Entity) {
        let y = self.y + self.seat_height() + rider.behavior().riding_height(rider);
        rider.set_position(self.x, y, self.z);
    }

    // --- dropping things ---

    /// An item stack at a point, with the usual small random hop.
    pub fn new_item(x: f64, y: f64, z: f64, stack: ItemStack) -> Self {
        let mut data = ItemData::new(stack);
        let mut e = Self { rand: unseeded::new_random(), ..Self::default() };
        data.hover_start = (unseeded::math_random() * std::f64::consts::PI * 2.0) as f32;
        let hop = |r: f64| (r * 0.20000000298023224 - 0.10000000149011612) as f32 as f64;
        e.yaw = (unseeded::math_random() * 360.0) as f32;
        e.motion_x = hop(unseeded::math_random());
        e.motion_y = 0.20000000298023224;
        e.motion_z = hop(unseeded::math_random());
        e.set_size(0.25, 0.25);
        e.y_offset = e.height / 2.0;
        e.kind = EntityKind::Item(data);
        e.set_position(x, y, z);
        e
    }

    /// Drop a stack `lift` above the entity's position. Returns the item's ID.
    pub fn drop_stack(&mut self, world: &mut World, stack: ItemStack, lift: f32) -> i32 {
        let mut item = Self::new_item(self.x, self.y + lift as f64, self.z, stack);
        if let EntityKind::Item(data) = &mut item.kind { data.pickup_delay = 10; }
        world.spawn_entity(item)
    }
    pub fn drop_item(&mut self, world: &mut World, id: i32, count: i32, damage: i32, lift: f32) -> i32 {
        self.drop_stack(world, stack(id, count, damage), lift)
    }
}

/// A lightning bolt hit entity `id`: fire, damage, and what pigs and creepers turn into.
pub fn struck_by_lightning(world: &mut World, id: i32) {
    with_entity(world, id, |e, w| e.behavior().struck_by_lightning(e, w));
}

pub fn floor(v: f64) -> i32 { crate::math_helper::floor_d(v) }

/// Take 0.05 off a sneaking step, or end it.
fn shorten(d: f64) -> f64 {
    if (-0.05..0.05).contains(&d) { 0.0 } else if d > 0.0 { d - 0.05 } else { d + 0.05 }
}

/// A lightning bolt hit entity `id`: fire, damage, pigs and creepers change.
pub fn struck_by_lightning(world: &mut World, id: i32) {
    world.with_entity(id, |e, world| e.behavior().struck_by_lightning(e, world));
}
