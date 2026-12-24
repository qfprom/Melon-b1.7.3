//! Rules shared by players and mobs: walking, swimming, climbing, taking hits, drowning, dying, looking around.
//!
//! These functions are the defaults of [`Behavior`]; overrides call them for the common part.
use super::*;
use crate::events::Event;
use crate::math_helper::{atan2, wrap_degrees};

const PI: f32 = std::f32::consts::PI;

/// State shared by players and mobs.
#[derive(Debug, Clone)]
pub struct Living {
    pub health: i32,
    /// Health before the last full hit, for the blinking hearts.
    pub prev_health: i32,
    /// Strength of the hit the current resistance window started with.
    pub last_damage: i32,
    /// Ticks left of the red flash, and what it started at.
    pub hurt_time: i32, pub max_hurt_time: i32,
    pub death_time: i32,
    /// Ticks until the next own attack.
    pub attack_time: i32,
    /// Direction the last hit came from, relative to the view.
    pub attacked_yaw: f32,
    /// Ticks since something last kept this creature from despawning.
    pub idle_ticks: i32,
    pub strafe: f32, pub forward: f32, pub turn: f32,
    pub jumping: bool,
    /// Walking speed towards a target.
    pub speed: f32,
    pub body_yaw: f32, pub prev_body_yaw: f32,
    pub limb_swing: f32, pub limb_speed: f32, pub prev_limb_speed: f32,
    /// How much it is walking, 0..=1, smoothed.
    pub stride: f32, pub prev_stride: f32,
    /// Phase of the arm swing, 0..1.
    pub swing: f32, pub prev_swing: f32,
    /// View tilt from jumping and falling.
    pub camera_pitch: f32, pub prev_camera_pitch: f32,
    pub look_target: Option<i32>,
    pub look_ticks: i32,
    /// Grows until the next idle sound.
    pub talk_timer: i32,
    /// Moved by a server: does not decide anything itself.
    pub puppet: bool,
    /// Position a server sent, reached over the next `lerp.steps` ticks.
    pub lerp: Lerp,
    /// Walkers: who to chase, along which path, and whether to circle instead of closing in.
    pub target: Option<i32>,
    pub path: Option<pathfinding::Path>,
    pub circling: bool,
}

impl Default for Living {
    fn default() -> Self {
        Self {
            health: 10, prev_health: 0, last_damage: 0, hurt_time: 0, max_hurt_time: 0, death_time: 0, attack_time: 0,
            attacked_yaw: 0.0, idle_ticks: 0, strafe: 0.0, forward: 0.0, turn: 0.0, jumping: false, speed: 0.7,
            body_yaw: 0.0, prev_body_yaw: 0.0, limb_swing: 0.0, limb_speed: 0.0, prev_limb_speed: 0.0,
            stride: 0.0, prev_stride: 0.0, swing: 0.0, prev_swing: 0.0, camera_pitch: 0.0, prev_camera_pitch: 0.0,
            look_target: None, look_ticks: 0, talk_timer: 0, puppet: false, lerp: Lerp::default(),
            target: None, path: None, circling: false,
        }
    }
}

/// Who dealt a blow. A copy, because the attacker is usually out of the world, being ticked.
#[derive(Debug, Clone)]
pub struct Attacker {
    pub id: i32,
    pub x: f64, pub z: f64,
    pub yaw: f32, pub pitch: f32,
    pub kind: EntityKind,
    /// Whoever fired the projectile.
    pub owner: Option<Box<Attacker>>,
}

impl Attacker {
    pub fn of(e: &Entity) -> Self { Self { id: e.id, x: e.x, z: e.z, yaw: e.yaw, pitch: e.pitch, kind: e.kind.clone(), owner: None } }
    pub fn player_name(&self) -> Option<&str> { if let EntityKind::Player(p) = &self.kind { Some(&p.name) } else { None } }
}

/// Construction shared by everything alive: health, step height and a random heading.
pub(super) fn set_up(e: &mut Entity, kind: &EntityKind) {
    for _ in 0..3 { unseeded::math_random(); } // three variations only the renderer sees
    e.yaw = (unseeded::math_random() * PI as f64 * 2.0) as f32;
    e.step_height = 0.5;
    e.living.health = kind.start_health();
    e.living.speed = kind.move_speed();
}

pub fn tick(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    b.base_tick(e, world);
    b.update(e, world);
    turn_body(e);
}

/// Say something in character.
pub fn talk(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    if let Some(name) = b.idle_sound(e) { say(e, world, name, b.volume(), 1.0); }
}

/// Make a sound with the usual wobble in pitch.
pub fn say(e: &mut Entity, world: &mut World, name: &'static str, volume: f32, pitch: f32) {
    let pitch = e.wobble() * pitch;
    e.play_sound(world, name, volume, pitch);
}

pub fn base_tick(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    e.living.prev_swing = e.living.swing;
    e.base_tick(world);

    let timer = e.living.talk_timer;
    e.living.talk_timer += 1;
    if e.rand.next_i32_bound(1000) < timer {
        e.living.talk_timer = -b.talk_interval();
        talk(e, world);
    }
    if e.is_alive() && e.is_inside_block(world) { e.hurt(world, None, 1); }
    if e.fire_immune || world.remote { e.fire = 0; }
    if e.is_alive() && e.eyes_in_water(world) && !b.breathes_water() {
        e.air -= 1;
        if e.air == -20 {
            e.air = 0;
            for _ in 0..8 {
                let (dx, dy, dz) = (e.spread() as f64, e.spread() as f64, e.spread() as f64);
                world.spawn_particle("bubble", e.x + dx, e.y + dy, e.z + dz, e.motion_x, e.motion_y, e.motion_z);
            }
            e.hurt(world, None, 2);
        }
        e.fire = 0;
    } else {
        e.air = FULL_AIR;
    }

    e.living.prev_camera_pitch = e.living.camera_pitch;
    for t in [&mut e.living.attack_time, &mut e.living.hurt_time, &mut e.hurt_resist] { if *t > 0 { *t -= 1; } }
    if e.living.health <= 0 {
        e.living.death_time += 1;
        if e.living.death_time > 20 {
            e.remove(world);
            puff(e, world, 0.0);
        }
    }
    e.living.prev_body_yaw = e.living.body_yaw;
    (e.prev_yaw, e.prev_pitch) = (e.yaw, e.pitch);
}

/// The burst of white smoke of a creature appearing or vanishing.
pub fn puff(e: &mut Entity, world: &mut World, spread: f64) {
    for _ in 0..20 {
        let v = [0; 3].map(|_| e.rand.next_gaussian() * 0.02);
        let x = e.x + (e.rand.next_f32() * e.width * 2.0) as f64 - e.width as f64 - v[0] * spread;
        let y = e.y + (e.rand.next_f32() * e.height) as f64 - v[1] * spread;
        let z = e.z + (e.rand.next_f32() * e.width * 2.0) as f64 - e.width as f64 - v[2] * spread;
        world.spawn_particle("explode", x, y, z, v[0], v[1], v[2]);
    }
}

pub fn update(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    follow_server(e, world);
    if b.is_frozen(e) {
        e.living.jumping = false;
        (e.living.strafe, e.living.forward, e.living.turn) = (0.0, 0.0, 0.0);
    } else if !e.living.puppet {
        b.act(e, world);
    }
    let floating = b.in_water(e, world) || e.in_lava(world);
    if e.living.jumping {
        if floating { e.motion_y += 0.03999999910593033; } else if e.on_ground { b.jump(e); }
    }
    e.living.strafe *= 0.98;
    e.living.forward *= 0.98;
    e.living.turn *= 0.9;
    b.travel(e, world);
    for id in world.entities_in_aabb(&e.aabb.expand(0.20000000298023224, 0.0, 0.20000000298023224)) {
        if id == e.id || world.entity(id).is_none_or(|o| !o.behavior().is_pushable(o)) { continue; }
        with_entity(world, id, |o, w| o.behavior().push(o, w, e));
    }
}

/// Glide towards the position a server sent, and step out of the ground at the end of it.
fn follow_server(e: &mut Entity, world: &World) {
    if !glide(e) { return; }
    let ground = obstacles(world, e, &e.aabb.contract(0.03125, 0.0, 0.03125));
    if !ground.is_empty() {
        let (x, y, z) = (e.x, e.y, e.z);
        let top = ground.iter().fold(0.0, |top: f64, b| top.max(b.max_y));
        e.set_position(x, y + (top - e.aabb.min_y), z);
    }
}

/// One step towards the position a server sent. False when there was nothing left to do.
pub fn glide(e: &mut Entity) -> bool {
    let to = e.living.lerp.clone();
    if to.steps <= 0 { return false; }
    let n = to.steps as f64;
    let (x, y, z) = (e.x + (to.x - e.x) / n, e.y + (to.y - e.y) / n, e.z + (to.z - e.z) / n);
    let mut turn = to.yaw - e.yaw as f64;
    while turn < -180.0 { turn += 360.0; }
    while turn >= 180.0 { turn -= 360.0; }
    let yaw = (e.yaw as f64 + turn / n) as f32;
    let pitch = (e.pitch as f64 + (to.pitch - e.pitch as f64) / n) as f32;
    e.living.lerp.steps -= 1;
    e.set_position(x, y, z);
    e.set_rotation(yaw, pitch);
    true
}

pub fn jump(e: &mut Entity) { e.motion_y = 0.41999998688697815; }

/// Share of horizontal speed kept each tick on the block below, or in the air.
pub fn ground_drag(e: &Entity, world: &World) -> f32 {
    if !e.on_ground { return 0.91; }
    let id = world.block_id(floor(e.x), floor(e.aabb.min_y) - 1, floor(e.z));
    if id > 0 { slipperiness(id) * 0.91 } else { 0.54600006 }
}

pub fn at_ladder(e: &Entity, world: &World) -> bool { world.block_id(floor(e.x), floor(e.aabb.min_y), floor(e.z)) == LADDER }

/// Swim, climb or walk by the current wishes, and fall.
pub fn walk(e: &mut Entity, world: &mut World) {
    let (b, strafe, forward) = (e.behavior(), e.living.strafe, e.living.forward);
    let liquid_drag = if b.in_water(e, world) { Some(0.800000011920929) } else if e.in_lava(world) { Some(0.5) } else { None };
    if let Some(drag) = liquid_drag {
        let y = e.y;
        e.accelerate(strafe, forward, 0.02);
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
        e.motion_x *= drag;
        e.motion_y *= drag;
        e.motion_z *= drag;
        e.motion_y -= 0.02;
        // Climb out onto a bank that is low enough.
        if e.collided_horizontally && e.fits_after(world, e.motion_x, e.motion_y + 0.6000000238418579 - e.y + y, e.motion_z) {
            e.motion_y = 0.30000001192092896;
        }
    } else {
        let drag = ground_drag(e, world);
        let grip = 0.16277136 / (drag * drag * drag);
        e.accelerate(strafe, forward, if e.on_ground { 0.1 * grip } else { 0.02 });
        let drag = ground_drag(e, world) as f64;
        if b.on_ladder(e, world) {
            e.motion_x = e.motion_x.clamp(-0.15000000596046448, 0.15000000596046448);
            e.motion_z = e.motion_z.clamp(-0.15000000596046448, 0.15000000596046448);
            e.fall_distance = 0.0;
            if e.motion_y < -0.15 { e.motion_y = -0.15; }
            if e.is_sneaking() && e.motion_y < 0.0 { e.motion_y = 0.0; }
        }
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
        if e.collided_horizontally && b.on_ladder(e, world) { e.motion_y = 0.2; }
        e.motion_y -= 0.08;
        e.motion_y *= 0.9800000190734863;
        e.motion_x *= drag;
        e.motion_z *= drag;
    }
    swing_limbs(e);
}

pub fn swing_limbs(e: &mut Entity) {
    e.living.prev_limb_speed = e.living.limb_speed;
    let (dx, dz) = (e.x - e.prev_x, e.z - e.prev_z);
    let speed = (sqrt_d(dx * dx + dz * dz) * 4.0).min(1.0);
    e.living.limb_speed += (speed - e.living.limb_speed) * 0.4;
    e.living.limb_swing += e.living.limb_speed;
}

/// The body follows the direction of travel and never strays far from the head.
pub(super) fn turn_body(e: &mut Entity) {
    let (dx, dz) = (e.x - e.prev_x, e.z - e.prev_z);
    let moved = sqrt_d(dx * dx + dz * dz);
    let l = &mut e.living;
    l.prev_stride = l.stride;
    let mut want = l.body_yaw;
    let mut stride = 0.0;
    if moved > 0.05 {
        stride = 1.0;
        want = atan2(dz, dx) as f32 * 180.0 / PI - 90.0;
    }
    if l.swing > 0.0 { want = e.yaw; }
    if !e.on_ground { stride = 0.0; }
    l.stride += (stride - l.stride) * 0.3;
    l.body_yaw += wrap_degrees(want - l.body_yaw) * 0.3;
    let lag = wrap_degrees(e.yaw - l.body_yaw).clamp(-75.0, 75.0);
    l.body_yaw = e.yaw - lag;
    if lag * lag > 2500.0 { l.body_yaw += lag * 0.2; }
    // Keep each old angle within half a turn of the new one, for smooth drawing.
    let near = |angle: f32, old: &mut f32| {
        while angle - *old < -180.0 { *old -= 360.0; }
        while angle - *old >= 180.0 { *old += 360.0; }
    };
    near(e.yaw, &mut e.prev_yaw);
    near(l.body_yaw, &mut l.prev_body_yaw);
    near(e.pitch, &mut e.prev_pitch);
}

pub fn heal(e: &mut Entity, by: i32) {
    if e.living.health <= 0 { return; }
    e.living.health = (e.living.health + by).min(20);
    e.hurt_resist = 10;
}

/// Turn red for a moment.
pub fn flash(e: &mut Entity) {
    (e.living.hurt_time, e.living.max_hurt_time) = (10, 10);
    e.living.attacked_yaw = 0.0;
}

/// Damage rules shared by all living entities. For half a second after a hit only a stronger one counts, and
/// then only for the difference, without knockback or sound.
pub fn hurt(e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
    if world.remote { return false; }
    e.living.idle_ticks = 0;
    if e.living.health <= 0 { return false; }
    let b = e.behavior();
    e.living.limb_speed = 1.5;
    let fresh = e.hurt_resist <= 10;
    if fresh {
        e.living.last_damage = damage;
        e.living.prev_health = e.living.health;
        e.hurt_resist = 20;
        b.lose_health(e, damage);
        flash(e);
    } else {
        if damage <= e.living.last_damage { return false; }
        b.lose_health(e, damage - e.living.last_damage);
        e.living.last_damage = damage;
        e.living.attacked_yaw = 0.0;
    }
    if fresh {
        world.events.push(Event::EntityStatus { id: e.id, status: 2 });
        e.velocity_changed = true;
        if let Some(a) = by {
            let (mut dx, mut dz) = (a.x - e.x, a.z - e.z);
            let nudge = || { let a = unseeded::math_random(); (a - unseeded::math_random()) * 0.01 };
            while dx * dx + dz * dz < 1.0e-4 { (dx, dz) = (nudge(), nudge()); }
            e.living.attacked_yaw = (atan2(dz, dx) * 180.0 / PI as f64) as f32 - e.yaw;
            knock_back(e, dx, dz);
        } else {
            e.living.attacked_yaw = ((unseeded::math_random() * 2.0) as i32 * 180) as f32;
        }
    }
    let dead = e.living.health <= 0;
    if fresh {
        let pitch = e.wobble();
        if let Some(name) = if dead { b.death_sound() } else { b.hurt_sound() } { e.play_sound(world, name, b.volume(), pitch); }
    }
    if dead { b.die(e, world, by); }
    true
}

/// Throw back from a hit that came from direction (dx, dz).
pub fn knock_back(e: &mut Entity, dx: f64, dz: f64) {
    const PUSH: f64 = 0.4000000059604645;
    let len = sqrt_d(dx * dx + dz * dz) as f64;
    e.motion_x = e.motion_x / 2.0 - dx / len * PUSH;
    e.motion_y = (e.motion_y / 2.0 + PUSH).min(PUSH);
    e.motion_z = e.motion_z / 2.0 - dz / len * PUSH;
}

pub fn die(e: &mut Entity, world: &mut World, by: Option<&Attacker>) {
    // Whoever strikes with his own hand is lifted out of the world just now; `player::attack` credits him.
    if let Some(killer) = by.and_then(|a| world.player_or_departed_mut(a.id)) { super::player::credit_kill(killer, &e.kind); }
    // Shot by his own arrow, which Beta counts as a player killed.
    if let EntityKind::Player(p) = &mut e.kind { if by.is_some_and(|a| a.id == e.id) { p.stats.add(super::player::Stat::PlayerKills, 1); } }
    if !world.remote { e.behavior().drop_loot(e, world); }
    world.events.push(Event::EntityStatus { id: e.id, status: 3 });
}

pub fn drop_loot(e: &mut Entity, world: &mut World) {
    let id = e.behavior().loot(e);
    if id <= 0 { return; }
    for _ in 0..e.rand.next_i32_bound(3) { e.drop_item(world, id, 1, 0, 0.0); }
}

/// Fall damage: one per block beyond the first three.
pub fn land(e: &mut Entity, world: &mut World, distance: f32) {
    pass_fall(e, world, distance);
    let damage = (distance - 3.0).ceil() as i32;
    if damage <= 0 { return; }
    e.hurt(world, None, damage);
    let id = world.block_id(floor(e.x), floor(e.y - 0.20000000298023224 - e.y_offset as f64), floor(e.z));
    if id > 0 {
        let (name, volume, pitch) = step_sound(id);
        e.play_sound(world, name, volume * 0.5, pitch * 0.75);
    }
}

pub fn on_status(e: &mut Entity, world: &mut World, status: i8) {
    let b = e.behavior();
    let sound = match status {
        2 => {
            e.living.limb_speed = 1.5;
            e.hurt_resist = 20;
            flash(e);
            b.hurt_sound()
        }
        3 => b.death_sound(),
        _ => return,
    };
    let pitch = e.wobble();
    if let Some(name) = sound { e.play_sound(world, name, b.volume(), pitch); }
    if status == 2 {
        e.hurt(world, None, 0);
    } else {
        e.living.health = 0;
        b.die(e, world, None);
    }
}

/// Looking for liquid makes the chunks it looks at, one block further out than the rest.
pub fn has_room(e: &Entity, world: &mut World) -> bool {
    !is_occupied(world, &e.aabb) && obstacles(world, e, &e.aabb).is_empty() && !world.look(|w| any_liquid(w, &e.aabb))
}

/// Despawn when no player is near: at once beyond 128 blocks, now and then beyond 32.
pub fn check_despawn(e: &mut Entity, world: &mut World) {
    let Some(p) = closest_player(world, e.x, e.y, e.z, -1.0) else { return };
    if !e.behavior().despawns(e) { return; }
    let d = p.distance_sq(e.x, e.y, e.z);
    if d > 16384.0 { e.remove(world); }
    if e.living.idle_ticks > 600 && e.rand.next_i32_bound(800) == 0 {
        if d < 1024.0 { e.living.idle_ticks = 0; } else { e.remove(world); }
    }
}

/// Stand around: look at passing players, turn the head at times, tread water.
pub fn idle(e: &mut Entity, world: &mut World) {
    e.living.idle_ticks += 1;
    check_despawn(e, world);
    (e.living.strafe, e.living.forward) = (0.0, 0.0);
    if e.rand.next_f32() < 0.02 {
        match closest_player(world, e.x, e.y, e.z, 8.0) {
            Some(p) => {
                e.living.look_target = Some(p.id);
                e.living.look_ticks = 10 + e.rand.next_i32_bound(20);
            }
            None => e.living.turn = (e.rand.next_f32() - 0.5) * 20.0,
        }
    }
    if let Some(id) = e.living.look_target {
        let nod = e.behavior().nod_speed(e);
        face(e, world, id, 10.0, nod);
        let ticks = e.living.look_ticks;
        e.living.look_ticks -= 1;
        let lost = world.entity_or_departed(id).is_none_or(|t| t.dead || t.distance_sq(e.x, e.y, e.z) > 64.0);
        if ticks <= 0 || lost { e.living.look_target = None; }
    } else {
        if e.rand.next_f32() < 0.05 { e.living.turn = (e.rand.next_f32() - 0.5) * 20.0; }
        e.yaw += e.living.turn;
        e.pitch = 0.0;
    }
    if e.behavior().in_water(e, world) || e.in_lava(world) { e.living.jumping = e.rand.next_f32() < 0.8; }
}

/// Turn towards another entity, no faster than this many degrees.
pub fn face(e: &mut Entity, world: &World, other: i32, max_yaw: f32, max_pitch: f32) {
    let Some(o) = world.entity_or_departed(other) else { return };
    let (dx, dz) = (o.x - e.x, o.z - e.z);
    let eyes = e.y + e.eye_height() as f64;
    // Beta mixes up the sign for things that are not alive.
    let drop = if o.is_living() { eyes - (o.y + o.eye_height() as f64) } else { (o.aabb.min_y + o.aabb.max_y) / 2.0 - eyes };
    let flat = sqrt_d(dx * dx + dz * dz) as f64;
    let degrees = |a: f64| (a * 180.0 / PI as f64) as f32;
    let step = |from: f32, to: f32, max: f32| from + wrap_degrees(to - from).clamp(-max, max);
    e.pitch = -step(e.pitch, -degrees(atan2(drop, flat)), max_pitch);
    e.yaw = step(e.yaw, degrees(atan2(dz, dx)) - 90.0, max_yaw);
}

pub fn can_see(e: &Entity, world: &World, other: i32) -> bool {
    world.entity_or_departed(other).is_some_and(|o| clear_line(world, e.eyes(), o.eyes()))
}

/// Unit vector the entity looks along.
pub fn look(yaw: f32, pitch: f32) -> Vec3 {
    let (a, b) = (-yaw * 0.017453292 - PI, -pitch * 0.017453292);
    let level = -cos(b);
    Vec3::new((sin(a) * level) as f64, sin(b) as f64, (cos(a) * level) as f64)
}
