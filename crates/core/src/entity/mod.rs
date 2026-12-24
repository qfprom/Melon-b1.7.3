// SWARM-STUB: owned by agent 5 (player). Minimal shape from SWARM_CONTRACT.md so the world compiles.
// On merge, take agent 5's version of this file.
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::World;

/// Natural mob spawning. Owned by agent 6.
pub mod spawner {
    use crate::world::World;
    /// One round of spawning around all players.
    pub fn spawn_tick(_world: &mut World, _hostile: bool, _peaceful: bool) {}
    /// Everyone sleeps: may a monster appear beside a bed? True if one woke a player.
    pub fn disturb_sleepers(_world: &mut World) -> bool { false }
}

/// A lightning bolt hit entity `id`: fire, damage, pigs and creepers change.
pub fn struck_by_lightning(_world: &mut World, _id: i32) {}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum EntityKind {
    /// Stand-in left in `World::entities` while the real entity is being ticked.
    #[default]
    None,
    Player,
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: i32,
    pub x: f64, pub y: f64, pub z: f64,
    pub prev_x: f64, pub prev_y: f64, pub prev_z: f64,
    pub motion_x: f64, pub motion_y: f64, pub motion_z: f64,
    pub yaw: f32, pub pitch: f32,
    pub width: f32, pub height: f32, pub y_offset: f32,
    pub aabb: Aabb,
    pub ticks_existed: i32,
    pub rand: JavaRandom,
    pub dead: bool,
    pub rider: Option<i32>,
    pub vehicle: Option<i32>,
    pub kind: EntityKind,
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: 0, x: 0.0, y: 0.0, z: 0.0, prev_x: 0.0, prev_y: 0.0, prev_z: 0.0,
            motion_x: 0.0, motion_y: 0.0, motion_z: 0.0, yaw: 0.0, pitch: 0.0,
            width: 0.6, height: 1.8, y_offset: 0.0, aabb: Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            ticks_existed: 0, rand: JavaRandom::new(0), dead: false, rider: None, vehicle: None,
            kind: EntityKind::None,
        }
    }
}

impl Entity {
    pub fn is_player(&self) -> bool { matches!(self.kind, EntityKind::Player) }

    pub fn bounding_box(&self) -> Aabb { self.aabb }

    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        (self.x, self.y, self.z) = (x, y, z);
        let half = (self.width / 2.0) as f64;
        let bottom = y - self.y_offset as f64;
        self.aabb = Aabb::new(x - half, bottom, z - half, x + half, bottom + self.height as f64, z + half);
    }

    /// In a bed.
    pub fn is_sleeping(&self) -> bool { false }
    /// In a bed for long enough to skip the night.
    pub fn is_fully_asleep(&self) -> bool { false }
    /// Get out of bed because morning came.
    pub fn wake_up(&mut self, _world: &mut World) {}
    /// Blocks may not be placed inside this entity.
    pub fn blocks_building(&self) -> bool { self.is_player() }

    /// One game tick. Dispatches on `kind`.
    pub fn tick(&mut self, _world: &mut World) { self.ticks_existed += 1; }

    /// Tick while riding `self.vehicle`.
    pub fn tick_ridden(&mut self, world: &mut World) { self.tick(world); }
}
