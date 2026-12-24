// SWARM-STUB: owned by agent 5 (player). Minimal shape from SWARM_CONTRACT.md so the world compiles.
// On merge, take agent 5's version of this file.
use crate::java_random::JavaRandom;
use crate::physics::Aabb;
use crate::world::World;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum EntityKind {
    /// Stand-in left in `World::entities` while the real entity is being ticked.
    #[default]
    None,
    Player,
    /// Lightning bolt with (ticks left visible, flashes left).
    Lightning,
    Item { id: i16, count: i8, damage: i16 },
    PrimedTnt { fuse: i32 },
    Minecart,
    /// Any animal or monster.
    Mob,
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

    pub fn is_living(&self) -> bool { matches!(self.kind, EntityKind::Player | EntityKind::Mob) }
    pub fn is_minecart(&self) -> bool { self.kind == EntityKind::Minecart }

    /// Move, stopping at blocks. The stub passes through everything.
    pub fn move_entity(&mut self, _world: &mut World, dx: f64, dy: f64, dz: f64) {
        self.set_position(self.x + dx, self.y + dy, self.z + dz);
    }

    pub fn bounding_box(&self) -> Aabb { self.aabb }

    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        (self.x, self.y, self.z) = (x, y, z);
        let half = (self.width / 2.0) as f64;
        let bottom = y - self.y_offset as f64;
        self.aabb = Aabb::new(x - half, bottom, z - half, x + half, bottom + self.height as f64, z + half);
    }

    /// One game tick. Dispatches on `kind`.
    pub fn tick(&mut self, _world: &mut World) { self.ticks_existed += 1; }

    /// Tick while riding `self.vehicle`.
    pub fn tick_ridden(&mut self, world: &mut World) { self.tick(world); }
}
