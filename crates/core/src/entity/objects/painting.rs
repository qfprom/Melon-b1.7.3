//! Paintings.

use super::new_entity;
use crate::entity::{floor, Entity, EntityKind, PaintingData};
use crate::physics::Aabb;
use crate::world::World;

const PAINTING_ITEM: i16 = 321;
/// Ticks between two looks at the wall.
const CHECK_EVERY: i32 = 101;

/// One picture: its name in saves and packets, size, and place in `art/kz.png` (all in pixels).
#[derive(Debug, PartialEq, Eq)]
pub struct Art { pub name: &'static str, pub width: i32, pub height: i32, pub u: i32, pub v: i32 }

const fn art(name: &'static str, width: i32, height: i32, u: i32, v: i32) -> Art { Art { name, width, height, u, v } }

/// All pictures. A new painting draws from the ones that fit, in this order.
pub static ARTS: [Art; 25] = [
    art("Kebab", 16, 16, 0, 0), art("Aztec", 16, 16, 16, 0), art("Alban", 16, 16, 32, 0), art("Aztec2", 16, 16, 48, 0),
    art("Bomb", 16, 16, 64, 0), art("Plant", 16, 16, 80, 0), art("Wasteland", 16, 16, 96, 0),
    art("Pool", 32, 16, 0, 32), art("Courbet", 32, 16, 32, 32), art("Sea", 32, 16, 64, 32), art("Sunset", 32, 16, 96, 32),
    art("Creebet", 32, 16, 128, 32), art("Wanderer", 16, 32, 0, 64), art("Graham", 16, 32, 16, 64),
    art("Match", 32, 32, 0, 128), art("Bust", 32, 32, 32, 128), art("Stage", 32, 32, 64, 128), art("Void", 32, 32, 96, 128),
    art("SkullAndRoses", 32, 32, 128, 128), art("Fighters", 64, 32, 0, 96), art("Pointer", 64, 64, 0, 192),
    art("Pigscene", 64, 64, 64, 192), art("BurningSkull", 64, 64, 128, 192), art("Skeleton", 64, 48, 192, 64),
    art("DonkeyKong", 64, 48, 192, 112),
];

/// Index into [`ARTS`] by name.
pub fn art_by_name(name: &str) -> Option<usize> { ARTS.iter().position(|a| a.name == name) }

/// A painting on the wall block (x,y,z) with a random picture out of those that fit there.
/// `direction` is the side it faces: 0 looks to -z, 1 to -x, 2 to +z, 3 to +x. `None` when nothing fits.
pub fn hang_painting(world: &World, x: i32, y: i32, z: i32, direction: i32) -> Option<Entity> {
    let mut e = painting_with(0, x, y, z, direction);
    let fitting: Vec<usize> = (0..ARTS.len()).filter(|&art| { set_art(&mut e, art); fits(&e, world) }).collect();
    if fitting.is_empty() { return None; }
    let pick = e.rand.next_i32_bound(fitting.len() as i32) as usize;
    set_art(&mut e, fitting[pick]);
    Some(e)
}

/// A painting with a known picture, as loaded from a save or a packet.
pub fn painting_with(art: usize, x: i32, y: i32, z: i32, direction: i32) -> Entity {
    let mut e = new_entity(EntityKind::Painting(PaintingData { art, direction, x, y, z, tick_counter: 0 }), 0.5, 0.5);
    set_art(&mut e, art);
    e
}

/// Hang picture number `art` and place the entity in the middle of it.
pub fn set_art(e: &mut Entity, art: usize) {
    let EntityKind::Painting(p) = &mut e.kind else { return };
    p.art = art;
    let art = &ARTS[art];
    let (direction, x, y, z) = (p.direction, p.x, p.y, p.z);
    e.yaw = (direction * 90) as f32;
    e.prev_yaw = e.yaw;
    let along_x = direction == 0 || direction == 2;
    // Sizes with an even number of blocks have their middle on a block edge.
    let shift = |size: i32| if size == 32 || size == 64 { 0.5f32 } else { 0.0 };
    let (side, out) = (shift(art.width), 0.5625f32);
    let (mut cx, cy, mut cz) = (x as f32 + 0.5, y as f32 + 0.5 + shift(art.height), z as f32 + 0.5);
    match direction {
        0 => { cz -= out; cx -= side; }
        1 => { cx -= out; cz += side; }
        2 => { cz += out; cx += side; }
        3 => { cx += out; cz -= side; }
        _ => {}
    }
    e.set_position(cx as f64, cy as f64, cz as f64);
    let half_w = art.width as f32 / 32.0;
    let half_h = art.height as f32 / 32.0;
    let thin = 0.5f32 / 32.0;
    let (rx, rz) = if along_x { (half_w, thin) } else { (thin, half_w) };
    // Slightly smaller than the picture, so that neighbours do not count as touching.
    let less = -0.00625f32;
    let lo = |c: f32, r: f32| (c - r - less) as f64;
    let hi = |c: f32, r: f32| (c + r + less) as f64;
    e.aabb = Aabb::new(lo(cx, rx), lo(cy, half_h), lo(cz, rz), hi(cx, rx), hi(cy, half_h), hi(cz, rz));
}

/// Is there free space in front of a solid wall for the whole picture, with no other painting in it?
pub fn fits(e: &Entity, world: &World) -> bool {
    let EntityKind::Painting(p) = &e.kind else { return false };
    let art = &ARTS[p.art];
    if !crate::entity::obstacles(world, e, &e.aabb).is_empty() { return false; }
    let half_w = (art.width as f32 / 32.0) as f64;
    let bottom = floor(e.y - (art.height as f32 / 32.0) as f64);
    for i in 0..art.width / 16 {
        for j in 0..art.height / 16 {
            let id = if p.direction == 0 || p.direction == 2 {
                world.block_id(floor(e.x - half_w) + i, bottom + j, p.z)
            } else {
                world.block_id(p.x, bottom + j, floor(e.z - half_w) + i)
            };
            if !crate::block::info(id).material.is_solid() { return false; }
        }
    }
    !world.entities_in_aabb(&e.aabb).into_iter()
        .any(|id| id != e.id && world.entity(id).is_some_and(|e| matches!(e.kind, EntityKind::Painting(_))))
}

pub(super) fn fall(e: &mut Entity, world: &mut World) {
    e.remove(world);
    let item = super::dropped_item(e.x, e.y, e.z, crate::item::ItemStack::new(PAINTING_ITEM, 1, 0));
    world.spawn_entity(item);
}

pub(super) fn attack(e: &mut Entity, world: &mut World) -> bool {
    if !e.dead && !world.remote {
        fall(e, world);
        e.velocity_changed = true;
    }
    true
}

pub(super) fn tick(e: &mut Entity, world: &mut World) {
    let EntityKind::Painting(p) = &mut e.kind else { return };
    p.tick_counter += 1;
    if p.tick_counter == CHECK_EVERY && !world.remote {
        p.tick_counter = 0;
        if !fits(e, world) { fall(e, world); }
    }
}
