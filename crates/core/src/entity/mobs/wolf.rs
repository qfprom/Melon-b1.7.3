//! Wolves: wild ones hunt sheep and fight in packs, tame ones follow and defend their owner.

use super::super::{closest_player, is_normal_cube, living, pathfinding, Attacker, Behavior, Entity, EntityKind};
use super::animals::animal;
use super::{ai, data, hands, peek};
use crate::events::Event;
use crate::math_helper::{floor_d as floor, sin};
use crate::physics::Aabb;
use crate::world::World;

const BONE: i32 = 352;
const TAME_HEALTH: i32 = 20;

/// Food a wolf accepts.
fn is_meat(item: i32) -> bool { matches!(item, 319 | 320) }
/// Every meal heals as much as raw pork, whatever it was.
const MEAL: i32 = 3;

/// Where wolves notice what happens to one at this position.
fn earshot(x: f64, y: f64, z: f64) -> Aabb { Aabb::new(x - 16.0, y - 4.0, z - 16.0, x + 1.0 + 16.0, y + 1.0 + 4.0, z + 1.0 + 16.0) }

fn wolves_near(world: &World, x: f64, y: f64, z: f64) -> Vec<i32> {
    let mut ids = world.entities_in_aabb(&earshot(x, y, z));
    ids.retain(|id| world.entity(*id).is_some_and(|e| matches!(e.kind, EntityKind::Wolf(_))));
    ids
}

/// Set a player's idle wolves on `foe`. With `let_sit`, sitting wolves stay out of it.
pub fn rally(world: &mut World, player: &mut Entity, foe: &Attacker, let_sit: bool) {
    let EntityKind::Player(p) = &player.kind else { return };
    match &foe.kind {
        EntityKind::Creeper(_) | EntityKind::Ghast(_) | EntityKind::Player(_) => return,
        EntityKind::Wolf(w) if w.tamed && w.owner == p.name => return,
        _ => {}
    }
    for id in wolves_near(world, player.x, player.y, player.z) {
        let Some(e) = world.entity_mut(id).filter(|e| e.living.target.is_none()) else { continue };
        let w = data!(e, Wolf);
        if w.tamed && w.owner == p.name && !(let_sit && w.sitting) {
            w.sitting = false;
            e.living.target = Some(foe.id);
        }
    }
}

pub struct Wolf;
impl Behavior for Wolf {
    animal!(block_weight can_spawn talk_interval);
    fn hurt_sound(&self) -> Option<&'static str> { Some("mob.wolf.hurt") }
    fn death_sound(&self) -> Option<&'static str> { Some("mob.wolf.death") }
    fn volume(&self) -> f32 { 0.4 }
    fn makes_steps(&self) -> bool { false }
    fn eye_height(&self, e: &Entity) -> f32 { e.height * 0.8 }
    fn pack_limit(&self) -> i32 { 8 }
    fn loot(&self, _e: &Entity) -> i32 { -1 }
    fn despawns(&self, e: &Entity) -> bool { !peek!(e, Wolf).tamed }
    fn nod_speed(&self, e: &Entity) -> f32 { if peek!(e, Wolf).sitting { 20.0 } else { 40.0 } }

    fn idle_sound(&self, e: &mut Entity) -> Option<&'static str> {
        let w = peek!(e, Wolf);
        Some(if w.angry {
            "mob.wolf.growl"
        } else if e.rand.next_i32_bound(3) != 0 {
            "mob.wolf.bark"
        } else if w.tamed && w.shown_health < 10 {
            "mob.wolf.whine"
        } else {
            "mob.wolf.panting"
        })
    }

    fn act(&self, e: &mut Entity, world: &mut World) {
        ai::creature(e, world);
        let tamed = peek!(e, Wolf).tamed;
        if !e.living.circling && e.living.path.is_none() && tamed && e.vehicle.is_none() {
            match owner(e, world) {
                Some(o) => {
                    let (id, distance) = (o.id, o.distance_to(e));
                    if distance > 5.0 { follow(e, world, id, distance); }
                }
                None => if !e.in_water { data!(e, Wolf).sitting = true; }
            }
        } else if e.living.target.is_none() && e.living.path.is_none() && !tamed && world.rand.next_i32_bound(100) == 0 {
            let mut sheep = world.entities_in_aabb(&earshot(e.x, e.y, e.z));
            sheep.retain(|id| world.entity(*id).is_some_and(|e| matches!(e.kind, EntityKind::Sheep(_))));
            if !sheep.is_empty() { e.living.target = Some(sheep[world.rand.next_i32_bound(sheep.len() as i32) as usize]); }
        }
        if e.in_water { data!(e, Wolf).sitting = false; }
        if !world.remote { data!(e, Wolf).shown_health = e.living.health; }
    }

    fn update(&self, e: &mut Entity, world: &mut World) {
        living::update(e, world);
        let treat = |p: &Entity, tamed: bool| hands::held(p).is_some_and(|s| if tamed { is_meat(s.id as i32) } else { s.id as i32 == BONE });
        let w = peek!(e, Wolf);
        let watching = e.living.look_target.filter(|_| e.living.path.is_none() && !w.angry).and_then(|p| world.entity_or_departed(p));
        let begging = watching.is_some_and(|p| treat(p, w.tamed));
        let dry_off = !world.remote && w.wet && !w.shaking && e.living.path.is_none() && e.on_ground;
        let w = data!(e, Wolf);
        w.begging = begging;
        if dry_off {
            (w.shaking, w.shake, w.prev_shake) = (true, 0.0, 0.0);
            world.events.push(Event::EntityStatus { id: e.id, status: 8 });
        }
    }

    fn tick(&self, e: &mut Entity, world: &mut World) {
        living::tick(e, world);
        let soaked = e.is_wet(world);
        let w = data!(e, Wolf);
        w.prev_beg = w.beg;
        w.beg += (if w.begging { 1.0 } else { 0.0 } - w.beg) * 0.4;
        if w.begging { e.living.look_ticks = 10; }
        if soaked {
            (w.wet, w.shaking, w.shake, w.prev_shake) = (true, false, 0.0, 0.0);
        } else if w.shaking {
            shake(e, world);
        }
    }

    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, mut damage: i32) -> bool {
        data!(e, Wolf).sitting = false;
        if by.is_some_and(|a| !matches!(a.kind, EntityKind::Player(_) | EntityKind::Arrow(_))) { damage = (damage + 1) / 2; }
        if !living::hurt(e, world, by, damage) { return false; }
        let Some(a) = by else { return true };
        let w = data!(e, Wolf);
        if w.tamed || w.angry {
            let from_owner = w.tamed && a.player_name().is_some_and(|n| n.eq_ignore_ascii_case(&w.owner));
            if a.id != e.id && !from_owner { e.living.target = Some(a.id); }
            return true;
        }
        if a.player_name().is_some() {
            w.angry = true;
            e.living.target = Some(a.id);
        }
        let foe = match (&a.kind, &a.owner) { (EntityKind::Arrow(_), Some(o)) => o, _ => a };
        if !foe.kind.is_living() { return true; }
        let by_player = foe.player_name().is_some();
        let join = |o: &mut Entity| {
            if o.living.target.is_some() || peek!(o, Wolf).tamed { return; }
            o.living.target = Some(foe.id);
            if by_player { data!(o, Wolf).angry = true; }
        };
        for id in wolves_near(world, e.x, e.y, e.z) { if let Some(o) = world.entity_mut(id) { join(o); } }
        join(e);
        true
    }

    fn find_target(&self, e: &mut Entity, world: &World) -> Option<i32> {
        if !peek!(e, Wolf).angry { return None; }
        closest_player(world, e.x, e.y, e.z, 16.0).map(|p| p.id)
    }

    fn attack(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) {
        if distance > 2.0 && distance < 6.0 && e.rand.next_i32_bound(10) == 0 { return ai::pounce(e, world, target); }
        if distance >= 1.5 || !world.entity(target).is_some_and(|t| ai::overlaps_vertically(e, t)) { return; }
        e.living.attack_time = 20;
        let damage = if peek!(e, Wolf).tamed { 4 } else { 2 };
        ai::strike(e, world, target, damage);
    }

    /// Taming that failed or worked, and shaking dry, are decided by the server and only shown here.
    fn on_status(&self, e: &mut Entity, world: &mut World, status: i8) {
        match status {
            6 | 7 => show_mood(e, world, status == 7),
            8 => {
                let w = data!(e, Wolf);
                (w.shaking, w.shake, w.prev_shake) = (true, 0.0, 0.0);
            }
            _ => living::on_status(e, world, status),
        }
    }

    fn interact(&self, e: &mut Entity, world: &mut World, player: &mut Entity) -> bool {
        let EntityKind::Player(p) = &player.kind else { return false };
        let name = p.name.clone();
        let item = hands::held(player).map(|s| s.id as i32);
        let w = data!(e, Wolf);
        if !w.tamed {
            if item != Some(BONE) || w.angry { return false; }
            hands::use_up_one(player);
            if !world.remote { try_to_tame(e, world, &name); }
            return true;
        }
        if item.is_some_and(is_meat) && w.shown_health < TAME_HEALTH {
            hands::use_up_one(player);
            living::heal(e, MEAL);
            return true;
        }
        if !name.eq_ignore_ascii_case(&w.owner) { return false; }
        if !world.remote {
            w.sitting = !w.sitting;
            e.living.jumping = false;
            e.living.path = None;
        }
        true
    }
}

/// Sitting wolves and those shaking themselves dry do not go anywhere.
pub fn stays_put(e: &Entity) -> bool { matches!(&e.kind, EntityKind::Wolf(w) if w.sitting || w.shaking) }

fn owner<'a>(e: &Entity, world: &'a World) -> Option<&'a Entity> {
    let name = &peek!(e, Wolf).owner;
    world.players().find(|o| matches!(&o.kind, EntityKind::Player(p) if p.name == *name))
}

/// Walk to the owner. When there is no way and it is far, appear on the ring of blocks around them.
fn follow(e: &mut Entity, world: &World, owner: i32, distance: f32) {
    let Some(o) = world.entity_or_departed(owner) else { return };
    let path = pathfinding::to_entity(world, e, o, 16.0);
    if path.is_some() || distance <= 12.0 {
        e.living.path = path;
        return;
    }
    let (x0, y, z0) = (floor(o.x) - 2, floor(o.aabb.min_y), floor(o.z) - 2);
    for (dx, dz) in (0..=4).flat_map(|dx| (0..=4).map(move |dz| (dx, dz))) {
        let (x, z) = (x0 + dx, z0 + dz);
        let inner = (1..=3).contains(&dx) && (1..=3).contains(&dz);
        if inner || !is_normal_cube(world, x, y - 1, z) || is_normal_cube(world, x, y, z) || is_normal_cube(world, x, y + 1, z) { continue; }
        return e.place((x as f32 + 0.5) as f64, y as f64, (z as f32 + 0.5) as f64, e.yaw, e.pitch);
    }
}

fn try_to_tame(e: &mut Entity, world: &mut World, player: &str) {
    let won = e.rand.next_i32_bound(3) == 0;
    if won {
        let w = data!(e, Wolf);
        (w.tamed, w.sitting) = (true, true);
        w.owner = player.into();
        e.living.path = None;
        e.living.health = TAME_HEALTH;
    }
    show_mood(e, world, won);
    world.events.push(Event::EntityStatus { id: e.id, status: if won { 7 } else { 6 } });
}

/// Hearts for a wolf won over, smoke for one that is not.
pub fn show_mood(e: &mut Entity, world: &mut World, happy: bool) {
    for _ in 0..7 {
        let v = [0; 3].map(|_| e.rand.next_gaussian() * 0.02);
        let x = e.x + (e.rand.next_f32() * e.width * 2.0) as f64 - e.width as f64;
        let y = e.y + 0.5 + (e.rand.next_f32() * e.height) as f64;
        let z = e.z + (e.rand.next_f32() * e.width * 2.0) as f64 - e.width as f64;
        world.spawn_particle(if happy { "heart" } else { "smoke" }, x, y, z, v[0], v[1], v[2]);
    }
}

/// Fling the water out of the fur, spraying more as it goes on.
fn shake(e: &mut Entity, world: &mut World) {
    if peek!(e, Wolf).shake == 0.0 { living::say(e, world, "mob.wolf.shake", 0.4, 1.0); }
    let w = data!(e, Wolf);
    w.prev_shake = w.shake;
    w.shake += 0.05;
    if w.prev_shake >= 2.0 { (w.wet, w.shaking, w.shake, w.prev_shake) = (false, false, 0.0, 0.0); }
    let progress = w.shake;
    if progress <= 0.4 { return; }
    let y = e.aabb.min_y as f32 + 0.8;
    for _ in 0..(sin((progress - 0.4) * std::f32::consts::PI) * 7.0) as i32 {
        let dx = (e.rand.next_f32() * 2.0 - 1.0) * e.width * 0.5;
        let dz = (e.rand.next_f32() * 2.0 - 1.0) * e.width * 0.5;
        world.spawn_particle("splash", e.x + dx as f64, y as f64, e.z + dz as f64, e.motion_x, e.motion_y, e.motion_z);
    }
}
