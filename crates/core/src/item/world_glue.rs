//! [`ItemWorld`] and [`ContainerHost`] for the real [`World`]. What belongs to other parts of the game (entities,
//! screens, the player's health and statistics) comes out as [`ItemRequest`]s, in order.

use super::map::{MapStore, MapTerrain};
use super::usage::{ItemSpawn, ItemWorld, RayTarget};
use super::ItemStack;
use crate::block::info;
use crate::container::ContainerHost;
use crate::java_random::JavaRandom;
use crate::Vec3d;
use crate::stats::StatId;
use crate::tile_entity::TileEntity;
use crate::world::World;

/// Something the owner of the player has to carry out after an item was used or a slot was clicked.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemRequest {
    Spawn(ItemSpawn),
    /// Hang a random fitting painting; the item is already used up.
    Painting { x: i32, y: i32, z: i32, direction: u8 },
    ReelIn,
    EditSign { x: i32, y: i32, z: i32 },
    GrowSapling { x: i32, y: i32, z: i32 },
    Swing,
    Heal(i32),
    Stat(StatId, i32),
    /// Throw a stack out of the inventory.
    Drop(ItemStack),
}

/// A player's hands in a world.
pub struct WorldHands<'a> {
    pub world: &'a mut World,
    /// Entity ID of the player.
    pub player: i32,
    /// The `Random` all items share.
    pub rand: &'a mut JavaRandom,
    /// Wear the rod takes if the player's line is out.
    pub line_out: Option<i16>,
    /// The world's maps; one crafted here is centred on `position`, the player's x and z.
    pub maps: &'a mut MapStore,
    pub position: (f64, f64),
    pub requests: Vec<ItemRequest>,
}

impl ItemWorld for WorldHands<'_> {
    fn remote(&self) -> bool { self.world.remote }
    fn water_boils(&self) -> bool { false } // SWARM-STUB: agent 8 (dimensions)
    fn block(&self, x: i32, y: i32, z: i32) -> u8 { self.world.block_id(x, y, z) }
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 { self.world.block_meta(x, y, z) }
    fn solid_material(&self, id: u8) -> bool { solid_material(id) }
    fn normal_cube(&self, x: i32, y: i32, z: i32) -> bool { normal_cube(self.world.block_id(x, y, z)) }
    fn can_place_at(&self, id: u8, x: i32, y: i32, z: i32) -> bool { crate::block::can_place_at(self.world, x, y, z, id) }
    fn can_build(&self, id: u8, x: i32, y: i32, z: i32, side: u8) -> bool {
        crate::block::can_player_place(self.world, x, y, z, id, side, false)
    }
    fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool { self.world.set_block_notify(x, y, z, id, meta) }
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

    fn item_rand(&mut self) -> &mut JavaRandom { self.rand }
    fn world_rand(&mut self) -> &mut JavaRandom { &mut self.world.rand }
    fn loose_random(&mut self) -> f64 { self.rand.next_f64() }

    fn spawn(&mut self, what: ItemSpawn) { self.requests.push(ItemRequest::Spawn(what)); }
    fn hang_painting(&mut self, x: i32, y: i32, z: i32, direction: u8) -> bool {
        // SWARM-STUB: agent 7 decides whether a painting fits; until then a painting always counts as hung.
        self.requests.push(ItemRequest::Painting { x, y, z, direction });
        true
    }
    fn reel_in(&mut self) -> Option<i16> {
        let wear = self.line_out.take()?;
        self.requests.push(ItemRequest::ReelIn);
        Some(wear)
    }
    fn edit_sign(&mut self, x: i32, y: i32, z: i32) {
        if matches!(self.world.tile_entities.get(&(x, y, z)), Some(TileEntity::Sign(_))) { self.requests.push(ItemRequest::EditSign { x, y, z }); }
    }
    fn insert_record(&mut self, x: i32, y: i32, z: i32, item: i16) {
        crate::block::containers::insert_record(self.world, crate::BlockPos::new(x, y, z), item as i32);
    }
    fn grow_sapling(&mut self, x: i32, y: i32, z: i32) { crate::block::plants::grow_sapling(self.world, crate::BlockPos::new(x, y, z)); }
    fn ripen_crops(&mut self, x: i32, y: i32, z: i32) { self.world.set_meta_notify(x, y, z, 7); }

    fn swing(&mut self) { self.requests.push(ItemRequest::Swing); }
    fn heal(&mut self, amount: i32) { self.requests.push(ItemRequest::Heal(amount)); }
    fn add_stat(&mut self, stat: StatId, amount: i32) { self.requests.push(ItemRequest::Stat(stat, amount)); }
}

impl ContainerHost for WorldHands<'_> {
    fn drop_stack(&mut self, stack: ItemStack) { self.requests.push(ItemRequest::Drop(stack)); }
    fn add_stat(&mut self, stat: StatId, amount: i32) { self.requests.push(ItemRequest::Stat(stat, amount)); }
    fn new_map(&mut self) -> i16 { self.maps.craft(self.position.0, self.position.1, MapTerrain::dimension(self.world)) }
}

impl MapTerrain for World {
    fn dimension(&self) -> i32 { 0 } // SWARM-STUB: agent 8 (dimensions)
    fn no_sky(&self) -> bool { false } // SWARM-STUB: agent 8 (dimensions)
    fn height(&self, x: i32, z: i32) -> i32 { World::height(self, x, z) }
    fn block(&self, x: i32, y: i32, z: i32) -> u8 { self.block_id(x, y, z) }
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
