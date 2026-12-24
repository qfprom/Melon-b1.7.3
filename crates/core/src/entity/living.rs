// SWARM-STUB: owned by agent 5 (player). See the note in entity/mod.rs. Differences between kinds go through `Behavior`.
use super::*;
use crate::events::Event;
use crate::math_helper::wrap_degrees;

/// State shared by players and mobs.
#[derive(Debug, Clone)]
pub struct Living {
    pub health: i32,
    pub prev_health: i32,
    /// Strength of the hit the current resistance window started with.
    pub last_damage: i32,
    pub hurt_time: i32,
    pub death_time: i32,
    pub attack_time: i32,
    pub attacked_yaw: f32,
    /// Ticks since something last kept this creature from despawning.
    pub idle_ticks: i32,
    pub strafe: f32, pub forward: f32, pub turn: f32,
    pub jumping: bool,
    pub speed: f32,
    pub body_yaw: f32, pub prev_body_yaw: f32,
    pub limb_swing: f32, pub limb_speed: f32, pub prev_limb_speed: f32,
    pub stride: f32,
    pub look_target: Option<i32>,
    pub look_ticks: i32,
    pub talk_timer: i32,
    pub swing: f32,
    /// Walkers: who to chase, along which path, and whether to circle instead of closing in.
    pub target: Option<i32>,
    pub path: Option<super::pathfinding::Path>,
    pub circling: bool,
}

impl Default for Living {
    fn default() -> Self {
        Self {
            health: 10, prev_health: 0, last_damage: 0, hurt_time: 0, death_time: 0, attack_time: 0, attacked_yaw: 0.0,
            idle_ticks: 0, strafe: 0.0, forward: 0.0, turn: 0.0, jumping: false, speed: 0.7, body_yaw: 0.0, prev_body_yaw: 0.0,
            limb_swing: 0.0, limb_speed: 0.0, prev_limb_speed: 0.0, stride: 0.0, look_target: None, look_ticks: 0, talk_timer: 0, swing: 0.0,
            target: None, path: None, circling: false,
        }
    }
}

/// Who dealt a blow. The attacker itself may be out of the world at the time, being ticked.
#[derive(Debug, Clone)]
pub struct Attacker {
    pub id: i32,
    pub x: f64, pub z: f64,
    pub kind: EntityKind,
    /// Whoever fired the projectile.
    pub owner: Option<Box<Attacker>>,
}

impl Attacker {
    pub fn of(e: &Entity) -> Self { Self { id: e.id, x: e.x, z: e.z, kind: e.kind.clone(), owner: None } }
    pub fn player_name(&self) -> Option<&str> { if let EntityKind::Player(p) = &self.kind { Some(&p.name) } else { None } }
}

/// What every living entity starts with: a random heading and a step height.
pub fn new_living(kind: EntityKind) -> Entity {
    let mut e = Entity::new(kind);
    for _ in 0..3 { unseeded::math_random(); } // three render-only variations
    e.yaw = (unseeded::math_random() * 3.1415927410125732 * 2.0) as f32;
    e.step_height = 0.5;
    e
}

pub fn new_player(name: &str) -> Entity {
    let mut e = new_living(EntityKind::Player(Box::new(player::PlayerData { name: name.into(), ..Default::default() })));
    e.y_offset = 1.62;
    e.living.health = 20;
    e.fire_resistance = 20;
    e
}

pub fn tick(e: &mut Entity, world: &mut World) {
    living_base_tick(e, world);
    e.behavior().update(e, world);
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

fn living_base_tick(e: &mut Entity, world: &mut World) {
    e.base_tick(world);
    let timer = e.living.talk_timer;
    e.living.talk_timer += 1;
    if e.rand.next_i32_bound(1000) < timer {
        e.living.talk_timer = -e.behavior().talk_interval();
        talk(e, world);
    }
    if e.is_alive() && e.is_inside_block(world) { e.hurt(world, None, 1); }
    if e.fire_immune || world.remote { e.fire = 0; }
    if e.is_alive() && e.eyes_in_water(world) && !e.behavior().breathes_water() {
        e.air -= 1;
        if e.air == -20 {
            e.air = 0;
            for _ in 0..8 {
                let mut wobble = || (e.rand.next_f32() - e.rand.next_f32()) as f64;
                let (dx, dy, dz) = (wobble(), wobble(), wobble());
                world.spawn_particle("bubble", e.x + dx, e.y + dy, e.z + dz, e.motion_x, e.motion_y, e.motion_z);
            }
            e.hurt(world, None, 2);
        }
        e.fire = 0;
    } else {
        e.air = 300;
    }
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

pub fn update_player(e: &mut Entity, world: &mut World) {
    if world.difficulty == 0 && e.living.health < 20 && e.ticks_existed % 20 * 12 == 0 { heal(e, 1); }
    update(e, world);
    if e.living.health <= 0 { return; }
    for id in world.entities_in_aabb(&grow(&e.aabb, 1.0, 0.0, 1.0)) {
        if id != e.id { with_entity(world, id, |o, w| if !o.dead && o.is_living() { o.behavior().touched_by_player(o, w, e) }); }
    }
}

pub fn update(e: &mut Entity, world: &mut World) {
    let b = e.behavior();
    if b.is_frozen(e) {
        e.living.jumping = false;
        (e.living.strafe, e.living.forward, e.living.turn) = (0.0, 0.0, 0.0);
    } else if !world.remote {
        b.act(e, world);
    }
    let (in_water, in_lava) = (b.in_water(e, world), e.in_lava(world));
    if e.living.jumping {
        if in_water || in_lava { e.motion_y += 0.03999999910593033; } else if e.on_ground { e.motion_y = 0.41999998688697815; }
    }
    e.living.strafe *= 0.98;
    e.living.forward *= 0.98;
    e.living.turn *= 0.9;
    b.travel(e, world);
    for id in world.entities_in_aabb(&grow(&e.aabb, 0.20000000298023224, 0.0, 0.20000000298023224)) {
        push_apart(world, id, e);
    }
}

/// `other` shoves `e` and itself apart.
fn push_apart(world: &mut World, other: i32, e: &mut Entity) {
    let Some(o) = world.entity_mut(other).filter(|o| o.id != e.id && o.is_living() && !o.dead) else { return };
    if e.rider == Some(o.id) || e.vehicle == Some(o.id) { return; }
    let (dx, dz) = (e.x - o.x, e.z - o.z);
    let far = dx.abs().max(dz.abs());
    if far < 0.009999999776482582 { return; }
    let far = sqrt(far) as f64;
    let k = (1.0 / far).min(1.0);
    let (dx, dz) = (dx / far * k * 0.05000000074505806, dz / far * k * 0.05000000074505806);
    o.motion_x -= dx;
    o.motion_z -= dz;
    e.motion_x += dx;
    e.motion_z += dz;
}

pub fn ground_drag(e: &Entity, world: &World) -> f32 {
    if !e.on_ground { return 0.91; }
    let id = world.block_id(floor(e.x), floor(e.aabb.min_y) - 1, floor(e.z));
    if id > 0 { slipperiness(id) * 0.91 } else { 0.54600006 }
}

pub fn at_ladder(e: &Entity, world: &World) -> bool { world.block_id(floor(e.x), floor(e.aabb.min_y), floor(e.z)) == 65 }

/// Swim, climb or walk by the current wishes, and fall.
pub fn walk(e: &mut Entity, world: &mut World) {
    let (b, strafe, forward) = (e.behavior(), e.living.strafe, e.living.forward);
    let liquid = if b.in_water(e, world) { Some(0.800000011920929) } else if e.in_lava(world) { Some(0.5) } else { None };
    if let Some(drag) = liquid {
        let y = e.y;
        e.accelerate(strafe, forward, 0.02);
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
        e.motion_x *= drag;
        e.motion_y *= drag;
        e.motion_z *= drag;
        e.motion_y -= 0.02;
        if e.collided_horizontally && e.fits_after(world, e.motion_x, e.motion_y + 0.6000000238418579 - e.y + y, e.motion_z) {
            e.motion_y = 0.30000001192092896;
        }
    } else {
        let drag = ground_drag(e, world);
        let grip = 0.16277136 / (drag * drag * drag);
        e.accelerate(strafe, forward, if e.on_ground { 0.1 * grip } else { 0.02 });
        let drag = ground_drag(e, world);
        if b.on_ladder(e, world) {
            e.motion_x = e.motion_x.clamp(-0.15000000596046448, 0.15000000596046448);
            e.motion_z = e.motion_z.clamp(-0.15000000596046448, 0.15000000596046448);
            e.fall_distance = 0.0;
            e.motion_y = e.motion_y.max(-0.15);
        }
        e.move_entity(world, e.motion_x, e.motion_y, e.motion_z);
        if e.collided_horizontally && b.on_ladder(e, world) { e.motion_y = 0.2; }
        e.motion_y -= 0.08;
        e.motion_y *= 0.9800000190734863;
        e.motion_x *= drag as f64;
        e.motion_z *= drag as f64;
    }
    swing_limbs(e);
}

pub fn swing_limbs(e: &mut Entity) {
    e.living.prev_limb_speed = e.living.limb_speed;
    let (dx, dz) = (e.x - e.prev_x, e.z - e.prev_z);
    let s = (sqrt(dx * dx + dz * dz) * 4.0).min(1.0);
    e.living.limb_speed += (s - e.living.limb_speed) * 0.4;
    e.living.limb_swing += e.living.limb_speed;
}

/// The body follows the direction of travel and never strays far from the head.
fn turn_body(e: &mut Entity) {
    let (dx, dz) = (e.x - e.prev_x, e.z - e.prev_z);
    let moved = sqrt(dx * dx + dz * dz);
    let mut want = e.living.body_yaw;
    let mut stride = 0.0;
    if moved > 0.05 {
        stride = 1.0;
        want = dz.atan2(dx) as f32 * 180.0 / 3.1415927 - 90.0;
    }
    if e.living.swing > 0.0 { want = e.yaw; }
    if !e.on_ground { stride = 0.0; }
    e.living.stride += (stride - e.living.stride) * 0.3;
    e.living.body_yaw += wrap_degrees(want - e.living.body_yaw) * 0.3;
    let lag = wrap_degrees(e.yaw - e.living.body_yaw).clamp(-75.0, 75.0);
    e.living.body_yaw = e.yaw - lag;
    if lag * lag > 2500.0 { e.living.body_yaw += lag * 0.2; }
    let near = |a: f32, prev: &mut f32| {
        while a - *prev < -180.0 { *prev -= 360.0; }
        while a - *prev >= 180.0 { *prev += 360.0; }
    };
    near(e.yaw, &mut e.prev_yaw);
    near(e.living.body_yaw, &mut e.living.prev_body_yaw);
    near(e.pitch, &mut e.prev_pitch);
}

pub fn heal(e: &mut Entity, by: i32) {
    if e.living.health <= 0 { return; }
    e.living.health = (e.living.health + by).min(20);
    e.hurt_resist = 10;
}

/// Damage rules shared by all living entities.
pub fn hurt(e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
    if world.remote { return false; }
    e.living.idle_ticks = 0;
    if e.living.health <= 0 { return false; }
    e.living.limb_speed = 1.5;
    let fresh = e.hurt_resist as f32 <= 10.0;
    if fresh {
        e.living.last_damage = damage;
        e.living.prev_health = e.living.health;
        e.hurt_resist = 20;
        e.living.health -= damage;
        e.living.hurt_time = 10;
    } else {
        if damage <= e.living.last_damage { return false; }
        e.living.health -= damage - e.living.last_damage;
        e.living.last_damage = damage;
    }
    e.living.attacked_yaw = 0.0;
    if fresh {
        world.events.push(Event::EntityStatus { id: e.id, status: 2 });
        e.velocity_changed = true;
        if let Some(a) = by {
            let (mut dx, mut dz) = (a.x - e.x, a.z - e.z);
            while dx * dx + dz * dz < 1.0e-4 {
                dx = (unseeded::math_random() - unseeded::math_random()) * 0.01;
                dz = (unseeded::math_random() - unseeded::math_random()) * 0.01;
            }
            e.living.attacked_yaw = (dz.atan2(dx) * 180.0 / 3.1415927410125732) as f32 - e.yaw;
            knock_back(e, dx, dz);
        } else {
            e.living.attacked_yaw = ((unseeded::math_random() * 2.0) as i32 * 180) as f32;
        }
    }
    let dead = e.living.health <= 0;
    let b = e.behavior();
    if fresh {
        match if dead { b.death_sound() } else { b.hurt_sound() } {
            Some(name) => say(e, world, name, b.volume(), 1.0),
            None => { e.wobble(); }
        }
    }
    if dead { b.die(e, world, by); }
    true
}

fn knock_back(e: &mut Entity, dx: f64, dz: f64) {
    let len = sqrt(dx * dx + dz * dz) as f64;
    let push = 0.4f32 as f64;
    e.motion_x = e.motion_x / 2.0 - dx / len * push;
    e.motion_y = (e.motion_y / 2.0 + 0.4000000059604645).min(0.4000000059604645);
    e.motion_z = e.motion_z / 2.0 - dz / len * push;
}

pub fn die(e: &mut Entity, world: &mut World, _by: Option<&Attacker>) {
    if !world.remote { e.behavior().drop_loot(e, world); }
    world.events.push(Event::EntityStatus { id: e.id, status: 3 });
}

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

pub fn has_room(e: &Entity, world: &World) -> bool {
    !is_occupied(world, &e.aabb) && world.collision_boxes(&e.aabb).is_empty() && !any_liquid(world, &e.aabb)
}

/// Despawn when no player is near. Creatures that despawn vanish at once beyond 128 blocks.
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
        if ticks <= 0 || world.entity(id).is_none_or(|t| t.dead || t.distance_sq(e.x, e.y, e.z) > 64.0) { e.living.look_target = None; }
    } else {
        if e.rand.next_f32() < 0.05 { e.living.turn = (e.rand.next_f32() - 0.5) * 20.0; }
        e.yaw += e.living.turn;
        e.pitch = 0.0;
    }
    if e.behavior().in_water(e, world) || e.in_lava(world) { e.living.jumping = e.rand.next_f32() < 0.8; }
}

/// Turn towards another entity, no faster than this many degrees.
pub fn face(e: &mut Entity, world: &World, other: i32, max_yaw: f32, max_pitch: f32) {
    let Some(o) = world.entity(other) else { return };
    let (dx, dz) = (o.x - e.x, o.z - e.z);
    let eyes = e.y + e.eye_height() as f64;
    let drop = if o.is_living() { eyes - (o.y + o.eye_height() as f64) } else { (o.aabb.min_y + o.aabb.max_y) / 2.0 - eyes };
    let flat = sqrt(dx * dx + dz * dz) as f64;
    let degrees = |a: f64| (a * 180.0 / std::f32::consts::PI as f64) as f32;
    let step = |from: f32, to: f32, max: f32| from + wrap_degrees(to - from).clamp(-max, max);
    e.pitch = -step(e.pitch, -degrees(drop.atan2(flat)), max_pitch);
    e.yaw = step(e.yaw, degrees(dz.atan2(dx)) - 90.0, max_yaw);
}

pub fn can_see(e: &Entity, world: &World, o: &Entity) -> bool {
    clear_line(world, (e.x, e.y + e.eye_height() as f64, e.z), (o.x, o.y + o.eye_height() as f64, o.z))
}

pub fn hurt_player(e: &mut Entity, world: &mut World, by: Option<&Attacker>, mut damage: i32) -> bool {
    e.living.idle_ticks = 0;
    if e.living.health <= 0 { return false; }
    if by.is_some_and(|a| a.kind.is_monster() || matches!(a.kind, EntityKind::Arrow(_))) {
        match world.difficulty {
            0 => damage = 0,
            1 => damage = damage / 3 + 1,
            3 => damage = damage * 3 / 2,
            _ => {}
        }
    }
    if damage == 0 { return false; }
    if let Some(a) = by {
        let foe = a.owner.as_deref().unwrap_or(a);
        if foe.kind.is_living() { mobs::rally_wolves(world, e, foe, false); }
    }
    hurt(e, world, by, damage)
}
