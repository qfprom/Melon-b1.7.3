//! Slimes hop about, hurt on touch and split when killed.

use super::super::{clear_line, closest_player, living, Attacker, Behavior, Entity, EntityKind};
use super::hostile::voice;
use super::{data, new_mob, peek};
use crate::java_random::JavaRandom;
use crate::math_helper::{cos, floor_d as floor, sin};
use crate::world::World;

const SLIMEBALL: i32 = 341;
const PI: f32 = std::f32::consts::PI;

/// Salt that sets the one chunk in ten where slimes appear.
const SLIME_CHUNKS: i64 = 987234911;

pub fn set_size(e: &mut Entity, size: i32) {
    data!(e, Slime).size = size;
    e.set_size(0.6 * size as f32, 0.6 * size as f32);
    e.living.health = size * size;
    e.set_position(e.x, e.y, e.z);
}

pub(super) fn roll(e: &mut Entity) {
    let size = 1 << e.rand.next_i32_bound(3);
    data!(e, Slime).jump_delay = e.rand.next_i32_bound(20) + 10;
    set_size(e, size);
}

/// Random source tied to a chunk of this world.
fn chunk_random(seed: i64, cx: i32, cz: i32, salt: i64) -> JavaRandom {
    let mixed = seed
        .wrapping_add(cx.wrapping_mul(cx).wrapping_mul(4987142) as i64)
        .wrapping_add(cx.wrapping_mul(5947611) as i64)
        .wrapping_add((cz.wrapping_mul(cz) as i64).wrapping_mul(4392871))
        .wrapping_add(cz.wrapping_mul(389711) as i64);
    JavaRandom::new(mixed ^ salt)
}

pub struct Slime;
impl Behavior for Slime {
    voice!(None, "mob.slime", "mob.slime");
    fn volume(&self) -> f32 { 0.6 }
    fn loot(&self, e: &Entity) -> i32 { if peek!(e, Slime).size == 1 { SLIMEBALL } else { 0 } }

    fn tick(&self, e: &mut Entity, world: &mut World) {
        let s = data!(e, Slime);
        s.prev_squish = s.squish;
        let was_on_ground = e.on_ground;
        living::tick(e, world);
        if e.on_ground && !was_on_ground {
            let size = peek!(e, Slime).size;
            for _ in 0..size * 8 {
                let around = e.rand.next_f32() * PI * 2.0;
                let out = e.rand.next_f32() * 0.5 + 0.5;
                let dx = sin(around) * size as f32 * 0.5 * out;
                let dz = cos(around) * size as f32 * 0.5 * out;
                world.spawn_particle("slime", e.x + dx as f64, e.aabb.min_y, e.z + dz as f64, 0.0, 0.0, 0.0);
            }
            if size > 2 {
                let pitch = e.wobble() / 0.8;
                e.play_sound(world, "mob.slime", 0.6, pitch);
            }
            data!(e, Slime).squish = -0.5;
        }
        data!(e, Slime).squish *= 0.6;
    }

    fn act(&self, e: &mut Entity, world: &mut World) {
        living::check_despawn(e, world);
        let player = closest_player(world, e.x, e.y, e.z, 16.0).map(|p| p.id);
        if let Some(p) = player { living::face(e, world, p, 10.0, 20.0); }
        let size = peek!(e, Slime).size;
        let mut hop = false;
        if e.on_ground {
            let s = data!(e, Slime);
            hop = s.jump_delay <= 0;
            s.jump_delay -= 1;
        }
        e.living.jumping = hop;
        if hop {
            let wait = e.rand.next_i32_bound(20) + 10;
            data!(e, Slime).jump_delay = if player.is_some() { wait / 3 } else { wait };
            if size > 1 { living::say(e, world, "mob.slime", 0.6, 0.8); }
            data!(e, Slime).squish = 1.0;
            e.living.strafe = 1.0 - e.rand.next_f32() * 2.0;
            e.living.forward = size as f32;
        } else if e.on_ground {
            (e.living.strafe, e.living.forward) = (0.0, 0.0);
        }
    }

    /// A slime killed exactly leaves four of half the size.
    fn remove(&self, e: &mut Entity, world: &mut World) {
        let size = peek!(e, Slime).size;
        if !world.remote && size > 1 && e.living.health == 0 {
            for i in 0..4 {
                let dx = ((i % 2) as f32 - 0.5) * size as f32 / 4.0;
                let dz = ((i / 2) as f32 - 0.5) * size as f32 / 4.0;
                let mut half = new_mob(EntityKind::Slime(Default::default()));
                set_size(&mut half, size / 2);
                half.place(e.x + dx as f64, e.y + 0.5, e.z + dz as f64, e.rand.next_f32() * 360.0, 0.0);
                world.spawn_entity(half);
            }
        }
        e.dead = true;
    }

    fn touched_by_player(&self, e: &mut Entity, world: &mut World, player: &mut Entity) {
        let size = peek!(e, Slime).size;
        if size > 1 && clear_line(world, e.eyes(), player.eyes()) && (e.distance_to(player) as f64) < 0.6 * size as f64
            && player.hurt(world, Some(&Attacker::of(e)), size) {
            living::say(e, world, "mob.slimeattack", 1.0, 1.0);
        }
    }

    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool {
        (peek!(e, Slime).size == 1 || world.difficulty > 0)
            && e.rand.next_i32_bound(10) == 0
            && chunk_random(world.seed, floor(e.x) >> 4, floor(e.z) >> 4, SLIME_CHUNKS).next_i32_bound(10) == 0
            && e.y < 16.0
    }
}
