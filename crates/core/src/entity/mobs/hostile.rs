//! Monsters that walk: zombie, skeleton, spider, creeper, giant and zombie pigman.

use super::super::{closest_player, grow, living, Attacker, Behavior, Entity, EntityKind, ProjectileData};
use super::{ai, data, peek};
use crate::math_helper::{cos, sin, sqrt};
use crate::world::World;

/// The rules every monster starts from.
macro_rules! monster {
    () => { monster!(update hurt attack find_target can_spawn block_weight); };
    ($($rule:ident)*) => {
        fn tick(&self, e: &mut Entity, world: &mut World) { ai::monster_tick(e, world) }
        fn act(&self, e: &mut Entity, world: &mut World) { ai::creature(e, world) }
        $(monster!(@$rule);)*
    };
    (@update) => { fn update(&self, e: &mut Entity, world: &mut World) { ai::monster_update(e, world) } };
    (@hurt) => { fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool { ai::monster_hurt(e, world, by, damage) } };
    (@attack) => { fn attack(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) { ai::melee(e, world, target, distance) } };
    (@find_target) => { fn find_target(&self, e: &mut Entity, world: &World) -> Option<i32> { ai::visible_player(e, world) } };
    (@can_spawn) => { fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { ai::monster_can_spawn(e, world) } };
    (@block_weight) => { fn block_weight(&self, world: &World, x: i32, y: i32, z: i32) -> f32 { ai::dark_weight(world, x, y, z) } };
}
macro_rules! voice {
    ($idle:expr, $hurt:literal, $death:literal) => {
        fn idle_sound(&self, _e: &mut Entity) -> Option<&'static str> { $idle }
        fn hurt_sound(&self) -> Option<&'static str> { Some($hurt) }
        fn death_sound(&self) -> Option<&'static str> { Some($death) }
    };
}
pub(super) use voice;

const ARROW: i32 = 262;
const COOKED_PORK: i32 = 320;
const GUNPOWDER: i32 = 289;
const FEATHER: i32 = 288;
const STRING: i32 = 287;
const BONE: i32 = 352;
const FIRST_RECORD: i32 = 2256;

pub struct Zombie;
impl Behavior for Zombie {
    monster!(hurt attack find_target can_spawn block_weight);
    voice!(Some("mob.zombie"), "mob.zombiehurt", "mob.zombiedeath");
    fn update(&self, e: &mut Entity, world: &mut World) {
        ai::catch_fire_in_daylight(e, world);
        ai::monster_update(e, world);
    }
    fn loot(&self, _e: &Entity) -> i32 { FEATHER }
}

pub struct Giant;
impl Behavior for Giant {
    monster!(update hurt attack find_target can_spawn);
    fn block_weight(&self, world: &World, x: i32, y: i32, z: i32) -> f32 { super::super::brightness_at(world, x, y, z) - 0.5 }
}

pub struct Skeleton;
impl Behavior for Skeleton {
    monster!(hurt find_target can_spawn block_weight);
    voice!(Some("mob.skeleton"), "mob.skeletonhurt", "mob.skeletonhurt");
    fn update(&self, e: &mut Entity, world: &mut World) {
        ai::catch_fire_in_daylight(e, world);
        ai::monster_update(e, world);
    }
    /// Shoot every 30 ticks and circle the target meanwhile.
    fn attack(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) {
        if distance >= 10.0 { return; }
        let Some(t) = world.entity(target) else { return };
        let (dx, dz, eyes) = (t.x - e.x, t.z - e.z, t.y + t.eye_height() as f64);
        if e.living.attack_time == 0 {
            let mut arrow = arrow_from(e);
            arrow.y += 1.4f32 as f64;
            let dy = eyes - 0.2f32 as f64 - arrow.y;
            let lift = sqrt(dx * dx + dz * dz) * 0.2;
            let pitch = 1.0 / (e.rand.next_f32() * 0.4 + 0.8);
            e.play_sound(world, "random.bow", 1.0, pitch);
            launch(&mut arrow, dx, dy + lift as f64, dz, 0.6, 12.0);
            world.spawn_entity(arrow);
            e.living.attack_time = 30;
        }
        e.yaw = (dz.atan2(dx) * 180.0 / std::f32::consts::PI as f64) as f32 - 90.0;
        e.living.circling = true;
    }
    fn drop_loot(&self, e: &mut Entity, world: &mut World) {
        for item in [ARROW, BONE] { for _ in 0..e.rand.next_i32_bound(3) { e.drop_item(world, item, 1, 0, 0.0); } }
    }
}

/// SWARM-STUB: agent 7 owns arrows. An arrow leaving the hands of `shooter`, already aimed along its view.
fn arrow_from(shooter: &Entity) -> Entity {
    let mut a = Entity::new(EntityKind::Arrow(ProjectileData { shooter: Some(shooter.id), ..Default::default() }));
    a.set_size(0.5, 0.5);
    let turn = shooter.yaw / 180.0 * std::f32::consts::PI;
    let nod = shooter.pitch / 180.0 * std::f32::consts::PI;
    (a.yaw, a.pitch) = (shooter.yaw, shooter.pitch);
    a.set_position(
        shooter.x - (cos(turn) * 0.16) as f64,
        shooter.y + shooter.eye_height() as f64 - 0.1f32 as f64,
        shooter.z - (sin(turn) * 0.16) as f64,
    );
    launch(&mut a, (-sin(turn) * cos(nod)) as f64, -sin(nod) as f64, (cos(turn) * cos(nod)) as f64, 1.5, 1.0);
    a
}

/// SWARM-STUB: agent 7 owns arrows. Set off in a direction, with some scatter.
fn launch(a: &mut Entity, dx: f64, dy: f64, dz: f64, speed: f32, scatter: f32) {
    let len = sqrt(dx * dx + dy * dy + dz * dz) as f64;
    let mut along = |d: f64| (d / len + a.rand.next_gaussian() * 0.0075f32 as f64 * scatter as f64) * speed as f64;
    let (x, y, z) = (along(dx), along(dy), along(dz));
    (a.motion_x, a.motion_y, a.motion_z) = (x, y, z);
    let degrees = |v: f64| (v * 180.0 / std::f32::consts::PI as f64) as f32;
    a.yaw = degrees(x.atan2(z));
    a.pitch = degrees(y.atan2(sqrt(x * x + z * z) as f64));
    (a.prev_yaw, a.prev_pitch) = (a.yaw, a.pitch);
}

pub struct Spider;
impl Behavior for Spider {
    monster!(update hurt can_spawn block_weight);
    voice!(Some("mob.spider"), "mob.spider", "mob.spiderdeath");
    fn makes_steps(&self) -> bool { false }
    fn on_ladder(&self, e: &Entity, _world: &World) -> bool { e.collided_horizontally }
    fn seat_height(&self, e: &Entity) -> f64 { e.height as f64 * 0.75 - 0.5 }
    /// Harmless in the light until provoked.
    fn find_target(&self, e: &mut Entity, world: &World) -> Option<i32> {
        if e.brightness(world) >= 0.5 { return None; }
        closest_player(world, e.x, e.y, e.z, 16.0).map(|p| p.id)
    }
    fn attack(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) {
        if e.brightness(world) > 0.5 && e.rand.next_i32_bound(100) == 0 {
            e.living.target = None;
        } else if distance > 2.0 && distance < 6.0 && e.rand.next_i32_bound(10) == 0 {
            ai::pounce(e, world, target);
        } else {
            ai::melee(e, world, target, distance);
        }
    }
    fn loot(&self, _e: &Entity) -> i32 { STRING }
}

const FUSE: i32 = 30;

pub struct Creeper;
impl Creeper {
    fn calm_down(e: &mut Entity) {
        let c = data!(e, Creeper);
        c.state = -1;
        c.fuse = (c.fuse - 1).max(0);
    }
}
impl Behavior for Creeper {
    monster!(@update);
    monster!(@hurt);
    monster!(@find_target);
    monster!(@can_spawn);
    monster!(@block_weight);
    voice!(None, "mob.creeper", "mob.creeperdeath");
    fn act(&self, e: &mut Entity, world: &mut World) { ai::creature(e, world) }
    fn tick(&self, e: &mut Entity, world: &mut World) {
        let c = data!(e, Creeper);
        c.prev_fuse = c.fuse;
        if world.remote {
            let (state, fuse) = (c.state, c.fuse);
            c.fuse = (fuse + state).clamp(0, FUSE);
            if state > 0 && fuse == 0 { e.play_sound(world, "random.fuse", 1.0, 0.5); }
        }
        ai::monster_tick(e, world);
        if e.living.target.is_none() && peek!(e, Creeper).fuse > 0 { Self::calm_down(e); }
    }
    /// Swell when close, and keep swelling while the target stays within seven blocks.
    fn attack(&self, e: &mut Entity, world: &mut World, _target: i32, distance: f32) {
        if world.remote { return; }
        let (state, fuse, powered) = { let c = peek!(e, Creeper); (c.state, c.fuse, c.powered) };
        if distance >= if state > 0 { 7.0 } else { 3.0 } { return Self::calm_down(e); }
        if fuse == 0 { e.play_sound(world, "random.fuse", 1.0, 0.5); }
        let c = data!(e, Creeper);
        c.state = 1;
        c.fuse += 1;
        if c.fuse >= FUSE {
            super::super::explode(world, e, if powered { 6.0 } else { 3.0 });
            e.remove(world);
        }
        e.living.circling = true;
    }
    fn lost_sight(&self, e: &mut Entity, world: &mut World, _target: i32, _distance: f32) {
        if !world.remote && peek!(e, Creeper).fuse > 0 { Self::calm_down(e); }
    }
    /// A creeper shot by a skeleton leaves a record.
    fn die(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>) {
        living::die(e, world, by);
        let killer = by.map(|a| a.owner.as_deref().unwrap_or(a));
        if killer.is_some_and(|k| matches!(k.kind, EntityKind::Skeleton)) {
            let record = FIRST_RECORD + e.rand.next_i32_bound(2);
            e.drop_item(world, record, 1, 0, 0.0);
        }
    }
    fn loot(&self, _e: &Entity) -> i32 { GUNPOWDER }
    fn struck_by_lightning(&self, e: &mut Entity, world: &mut World) {
        super::super::behavior::base_lightning(e, world);
        data!(e, Creeper).powered = true;
    }
}

pub struct PigZombie;
impl PigZombie {
    fn enrage(e: &mut Entity, target: i32) {
        e.living.target = Some(target);
        let p = match &mut e.kind { EntityKind::PigZombie(p) => p, _ => return };
        p.anger = 400 + e.rand.next_i32_bound(400);
        p.sound_delay = e.rand.next_i32_bound(40);
    }
}
impl Behavior for PigZombie {
    monster!(@attack);
    monster!(@block_weight);
    voice!(Some("mob.zombiepig.zpig"), "mob.zombiepig.zpighurt", "mob.zombiepig.zpigdeath");
    fn act(&self, e: &mut Entity, world: &mut World) { ai::creature(e, world) }
    fn update(&self, e: &mut Entity, world: &mut World) { Zombie.update(e, world) }
    fn tick(&self, e: &mut Entity, world: &mut World) {
        e.living.speed = if e.living.target.is_some() { 0.95 } else { 0.5 };
        let p = data!(e, PigZombie);
        if p.sound_delay > 0 {
            p.sound_delay -= 1;
            if p.sound_delay == 0 { living::say(e, world, "mob.zombiepig.zpigangry", 2.0, 1.8); }
        }
        ai::monster_tick(e, world);
    }
    fn find_target(&self, e: &mut Entity, world: &World) -> Option<i32> {
        if peek!(e, PigZombie).anger == 0 { None } else { ai::visible_player(e, world) }
    }
    /// A player who hits one has them all to deal with.
    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
        if let Some(a) = by.filter(|a| matches!(a.kind, EntityKind::Player(_))) {
            for id in world.entities_in_aabb(&grow(&e.aabb, 32.0, 32.0, 32.0)) {
                let Some(o) = world.entity_mut(id).filter(|o| matches!(o.kind, EntityKind::PigZombie(_))) else { continue };
                Self::enrage(o, a.id);
            }
            Self::enrage(e, a.id);
        }
        ai::monster_hurt(e, world, by, damage)
    }
    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { world.difficulty > 0 && living::has_room(e, world) }
    fn loot(&self, _e: &Entity) -> i32 { COOKED_PORK }
}
