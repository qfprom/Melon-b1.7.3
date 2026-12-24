//! Farm animals: pig, sheep, cow and chicken.

use super::super::{living, using, with_entity, Behavior, Entity, EntityKind};
use super::hostile::voice;
use super::{data, hands, new_mob, peek};
use crate::java_random::JavaRandom;
use crate::world::World;

/// The rules every animal starts from.
macro_rules! animal {
    () => { super::animals::animal!(act block_weight can_spawn talk_interval); };
    ($($rule:ident)*) => { $(super::animals::animal!(@$rule);)* };
    (@act) => { fn act(&self, e: &mut Entity, world: &mut World) { super::ai::creature(e, world) } };
    (@block_weight) => { fn block_weight(&self, world: &World, x: i32, y: i32, z: i32) -> f32 { super::ai::grass_weight(world, x, y, z) } };
    (@can_spawn) => { fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { super::ai::animal_can_spawn(e, world) } };
    (@talk_interval) => { fn talk_interval(&self) -> i32 { 120 } };
}
pub(super) use animal;

const WOOL: i32 = 35;
const FEATHER: i32 = 288;
const RAW_PORK: i32 = 319;
const COOKED_PORK: i32 = 320;
const BUCKET: i32 = 325;
const LEATHER: i32 = 334;
const MILK_BUCKET: i32 = 335;
const EGG: i32 = 344;
const SHEARS: i32 = 359;

pub struct Pig;
impl Behavior for Pig {
    animal!();
    voice!(Some("mob.pig"), "mob.pig", "mob.pigdeath");
    fn interact(&self, e: &mut Entity, world: &mut World, player: &mut Entity) -> bool {
        if !peek!(e, Pig).saddled || world.remote || e.rider.is_some_and(|r| r != player.id) { return false; }
        player.mount_held(world, e);
        true
    }
    fn land(&self, e: &mut Entity, world: &mut World, distance: f32) {
        living::land(e, world, distance);
        using::pig_fell(e, world, distance);
    }
    fn loot(&self, e: &Entity) -> i32 { if e.fire > 0 { COOKED_PORK } else { RAW_PORK } }
    fn struck_by_lightning(&self, e: &mut Entity, world: &mut World) {
        if world.remote { return; }
        let mut z = new_mob(EntityKind::PigZombie(Default::default()));
        z.place(e.x, e.y, e.z, e.yaw, e.pitch);
        world.spawn_entity(z);
        e.remove(world);
    }
}

pub struct Sheep;
impl Behavior for Sheep {
    animal!();
    voice!(Some("mob.sheep"), "mob.sheep", "mob.sheep");
    fn drop_loot(&self, e: &mut Entity, world: &mut World) {
        let (color, sheared) = { let s = peek!(e, Sheep); (s.color, s.sheared) };
        if !sheared { e.drop_item(world, WOOL, 1, color as i32, 0.0); }
    }
    fn interact(&self, e: &mut Entity, world: &mut World, player: &mut Entity) -> bool {
        if !hands::holds(player, SHEARS) || peek!(e, Sheep).sheared { return false; }
        if !world.remote {
            data!(e, Sheep).sheared = true;
            let color = peek!(e, Sheep).color as i32;
            for _ in 0..2 + e.rand.next_i32_bound(3) {
                let wool = e.drop_item(world, WOOL, 1, color, 1.0);
                let up = e.rand.next_f32() * 0.05;
                let x = (e.rand.next_f32() - e.rand.next_f32()) * 0.1;
                let z = (e.rand.next_f32() - e.rand.next_f32()) * 0.1;
                with_entity(world, wool, |w, _| {
                    w.motion_y += up as f64;
                    w.motion_x += x as f64;
                    w.motion_z += z as f64;
                });
            }
        }
        hands::wear(player);
        false
    }
}

/// Fleece color of a sheep the world made up: mostly white, now and then dark, very rarely pink.
pub fn sheep_color(rand: &mut JavaRandom) -> u8 {
    match rand.next_i32_bound(100) {
        0..=4 => 15,
        5..=9 => 7,
        10..=14 => 8,
        15..=17 => 12,
        _ => if rand.next_i32_bound(500) == 0 { 6 } else { 0 },
    }
}

pub struct Cow;
impl Behavior for Cow {
    animal!();
    voice!(Some("mob.cow"), "mob.cowhurt", "mob.cowhurt");
    fn volume(&self) -> f32 { 0.4 }
    fn loot(&self, _e: &Entity) -> i32 { LEATHER }
    fn interact(&self, _e: &mut Entity, _world: &mut World, player: &mut Entity) -> bool {
        let milked = hands::holds(player, BUCKET);
        if milked { hands::replace(player, MILK_BUCKET); }
        milked
    }
}

pub struct Chicken;
impl Behavior for Chicken {
    animal!();
    voice!(Some("mob.chicken"), "mob.chickenhurt", "mob.chickenhurt");
    fn land(&self, _e: &mut Entity, _world: &mut World, _distance: f32) {}
    fn loot(&self, _e: &Entity) -> i32 { FEATHER }
    /// Flap on the way down and lay an egg every five to ten minutes.
    fn update(&self, e: &mut Entity, world: &mut World) {
        living::update(e, world);
        let airborne = !e.on_ground;
        let c = data!(e, Chicken);
        (c.prev_wing, c.prev_wing_target) = (c.wing, c.wing_target);
        c.wing_target = ((c.wing_target as f64 + (if airborne { 4.0 } else { -1.0 }) * 0.3) as f32).clamp(0.0, 1.0);
        if airborne && c.wing_speed < 1.0 { c.wing_speed = 1.0; }
        c.wing_speed = (c.wing_speed as f64 * 0.9) as f32;
        c.wing += c.wing_speed * 2.0;
        if airborne && e.motion_y < 0.0 { e.motion_y *= 0.6; }
        if world.remote { return; }
        let c = data!(e, Chicken);
        c.egg_timer -= 1;
        if c.egg_timer <= 0 {
            living::say(e, world, "mob.chickenplop", 1.0, 1.0);
            e.drop_item(world, EGG, 1, 0, 0.0);
            data!(e, Chicken).egg_timer = e.rand.next_i32_bound(6000) + 6000;
        }
    }
}
