//! [`ItemWorld`] for the real [`World`].

use super::map::MapTerrain;
use super::usage::{ItemSpawn, ItemWorld, RayTarget};
use crate::block::info;
use crate::entity::{living, objects, player::swing_arm, unseeded, with_entity, Entity, EntityKind};
use crate::java_random::JavaRandom;
use crate::Vec3d;
use crate::stats::StatId;
use crate::tile_entity::TileEntity;
use crate::world::World;

/// The hands of the player with this entity ID. The player stays in the world meanwhile, so that no block can be
/// placed into him; his inventory is with the caller.
pub struct WorldHands<'a> {
    pub world: &'a mut World,
    pub player: i32,
}

impl WorldHands<'_> {
    fn user(&mut self) -> Option<&mut Entity> { self.world.entity_mut(self.player) }
}

impl ItemWorld for WorldHands<'_> {
    fn remote(&self) -> bool { self.world.remote }
    fn water_boils(&self) -> bool { self.world.rules().evaporates_water() }
    fn block(&self, x: i32, y: i32, z: i32) -> u8 { self.world.block_id(x, y, z) }
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 { self.world.block_meta(x, y, z) }
    fn solid_material(&self, id: u8) -> bool { solid_material(id) }
    fn normal_cube(&self, x: i32, y: i32, z: i32) -> bool { normal_cube(self.world.block_id(x, y, z)) }
    fn can_place_at(&self, id: u8, x: i32, y: i32, z: i32) -> bool { crate::block::can_place_at(self.world, x, y, z, id) }
    fn can_build(&self, id: u8, x: i32, y: i32, z: i32, side: u8) -> bool {
        crate::block::can_player_place(self.world, x, y, z, id, side, false)
    }
    fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.world.set_block_notify(x, y, z, id, meta) }
    fn set_block_id(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool { self.world.set_block_id_notify(x, y, z, id) }
    fn placed(&mut self, x: i32, y: i32, z: i32, id: u8, side: u8) {
        crate::block::on_placed_on_face(self.world, x, y, z, id, side);
        self.world.with_entity(self.player, |player, world| crate::block::on_placed_by(world, x, y, z, id, player));
    }
    fn pause_updates(&mut self, paused: bool) { self.world.editing_blocks = paused; }
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8) { self.world.notify_neighbors(x, y, z, id); }
    fn ray(&self, from: [f64; 3], to: [f64; 3], liquids: bool) -> Option<RayTarget> {
        let point = |p: [f64; 3]| Vec3d { x: p[0], y: p[1], z: p[2] };
        self.world.ray_trace(point(from), point(to), liquids, false).map(|h| RayTarget { x: h.x, y: h.y, z: h.z, side: h.face })
    }

    fn block_sound(&self, id: u8) -> (&'static str, f32, f32) { step_sound(id) }
    fn sound(&mut self, x: f64, y: f64, z: f64, name: &'static str, volume: f32, pitch: f32) {
        self.world.play_sound(x, y, z, name, volume, pitch);
    }
    fn aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) { self.world.play_aux(kind, x, y, z, data); }
    fn particle(&mut self, name: &'static str, x: f64, y: f64, z: f64) { self.world.spawn_particle(name, x, y, z, 0.0, 0.0, 0.0); }

    fn item_rand(&mut self) -> &mut JavaRandom { &mut self.world.item_rand }
    fn world_rand(&mut self) -> &mut JavaRandom { &mut self.world.rand }
    fn loose_random(&mut self) -> f64 { unseeded::math_random() }

    fn spawn(&mut self, what: ItemSpawn) {
        let Some(user) = self.world.entity(self.player) else { return };
        let thing = match what {
            ItemSpawn::Arrow => objects::shoot_arrow(user),
            ItemSpawn::Snowball => objects::shoot_snowball(user),
            ItemSpawn::Egg => objects::shoot_egg(user),
            ItemSpawn::FishHook => objects::cast_hook(user),
            ItemSpawn::Boat { x, y, z } => objects::boat(x, y, z),
            ItemSpawn::Minecart { x, y, z, kind } => objects::minecart(x, y, z, kind as i32),
        };
        let id = self.world.spawn_entity(thing);
        if what == ItemSpawn::FishHook { if let Some(user) = self.user() { user.player_mut().fishing_hook = Some(id); } }
    }
    fn hang_painting(&mut self, x: i32, y: i32, z: i32, direction: u8) -> bool {
        let Some(painting) = objects::hang_painting(self.world, x, y, z, direction as i32) else { return false };
        if !self.world.remote { self.world.spawn_entity(painting); }
        true
    }
    fn reel_in(&mut self) -> Option<i16> {
        let user = self.user()?.player_mut();
        let (hook, line) = (user.fishing_hook.take()?, std::mem::take(&mut user.line));
        // A hook that is gone, or was left in another dimension, still has to be wound in.
        let mine = |h: &Entity| matches!(&h.kind, EntityKind::FishingHook(f) if f.projectile.shooter == Some(self.player));
        let here = self.world.entity(hook).is_some_and(mine);
        let caught = if here { with_entity(self.world, hook, objects::reel_in)? } else {
            objects::wind_in(self.world, self.player, &line);
            line.yields
        };
        if caught.fish { self.add_stat(crate::stats::FISH_CAUGHT, 1); }
        Some(caught.wear as i16)
    }
    fn edit_sign(&mut self, x: i32, y: i32, z: i32) {
        if !matches!(self.world.tile_entities.get(&(x, y, z)), Some(TileEntity::Sign(_))) { return; }
        if let Some(user) = self.user() { user.player_mut().editing_sign = Some((x, y, z)); }
    }
    fn insert_record(&mut self, x: i32, y: i32, z: i32, item: i16) {
        crate::block::containers::insert_record(self.world, crate::BlockPos::new(x, y, z), item as i32);
    }
    fn grow_sapling(&mut self, x: i32, y: i32, z: i32) { crate::block::plants::grow_sapling(self.world, crate::BlockPos::new(x, y, z)); }
    fn ripen_crops(&mut self, x: i32, y: i32, z: i32) { crate::block::plants::ripen_wheat(self.world, crate::BlockPos::new(x, y, z)); }

    fn swing(&mut self) { if let Some(user) = self.user() { swing_arm(user); } }
    fn heal(&mut self, amount: i32) { if let Some(user) = self.user() { living::heal(user, amount); } }
    fn add_stat(&mut self, stat: StatId, amount: i32) { if let Some(user) = self.user() { user.player_mut().stats.count(stat, amount); } }
}

impl MapTerrain for World {
    fn dimension(&self) -> i32 { self.dimension }
    fn no_sky(&self) -> bool { !self.has_sky() }
    fn height(&self, x: i32, z: i32) -> i32 { World::height(self, x, z) }
    fn block(&self, x: i32, y: i32, z: i32) -> u8 {
        // Maps look one block above a column that fills the world, and Beta's index then lands on a bottom block.
        if y == 128 { self.block_id(x, 0, z | 1) } else { self.block_id(x, y, z) }
    }
    fn reach(&mut self, x: i32, z: i32) { World::reach(self, x, z); }
}

/// Blocks whose material stops movement.
pub fn solid_material(id: u8) -> bool { info(id).material.is_solid() }

/// Opaque full cubes.
pub fn normal_cube(id: u8) -> bool { info(id).solid_cube() }

/// Step sound of a block, with its volume and pitch.
pub fn step_sound(id: u8) -> (&'static str, f32, f32) {
    let sound = info(id).sound;
    (sound.step(), sound.volume(), sound.pitch())
}
