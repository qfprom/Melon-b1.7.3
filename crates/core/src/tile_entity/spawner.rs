use crate::entity::Entity;
use crate::physics::Aabb;
use crate::world::World;

const PLAYER_RANGE: f64 = 16.0;
const TRIES: u32 = 4;
const MAX_NEARBY: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct MobSpawner {
    /// Save name of the mob, such as "Pig".
    pub mob: String,
    pub delay: i32,
    /// Angle of the mob turning in the cage, in degrees, now and one tick ago.
    pub yaw: f64,
    pub prev_yaw: f64,
}

impl Default for MobSpawner {
    fn default() -> Self { Self { mob: "Pig".into(), delay: 20, yaw: 0.0, prev_yaw: 0.0 } }
}

// SWARM-STUB: agent 6 (mobs). Hooks the spawner needs.
/// A new mob by save name, not yet in the world.
fn create_mob(_world: &World, _name: &str) -> Option<Entity> { None }
/// Mobs of the same kind inside `area`.
fn count_like(world: &World, mob: &Entity, area: &Aabb) -> usize {
    let same = |id: &i32| world.entity(*id).is_some_and(|e| std::mem::discriminant(&e.kind) == std::mem::discriminant(&mob.kind));
    world.entities_in_aabb(area).iter().filter(|id| same(id)).count()
}
/// Does the mob accept the light, ground and space where it stands? Draws from `world.rand`.
fn can_spawn_here(_world: &mut World, _mob: &Entity) -> bool { false }
/// The puff of smoke around a new mob, drawn from the mob's own `Random`.
fn spawn_puff(_world: &mut World, _mob: &mut Entity) {}

impl MobSpawner {
    fn player_near(world: &World, x: i32, y: i32, z: i32) -> bool {
        let (cx, cy, cz) = (x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
        world.entities.iter().filter(|e| e.is_player()).any(|e| {
            let (dx, dy, dz) = (e.x - cx, e.y - cy, e.z - cz);
            dx * dx + dy * dy + dz * dz < PLAYER_RANGE * PLAYER_RANGE
        })
    }

    fn restart(&mut self, world: &mut World) { self.delay = 200 + world.rand.next_i32_bound(600); }

    pub fn tick(&mut self, world: &mut World, x: i32, y: i32, z: i32) {
        self.prev_yaw = self.yaw;
        if !Self::player_near(world, x, y, z) { return; }
        let px = (x as f32 + world.rand.next_f32()) as f64;
        let py = (y as f32 + world.rand.next_f32()) as f64;
        let pz = (z as f32 + world.rand.next_f32()) as f64;
        world.spawn_particle("smoke", px, py, pz, 0.0, 0.0, 0.0);
        world.spawn_particle("flame", px, py, pz, 0.0, 0.0, 0.0);
        self.yaw += (1000.0f32 / (self.delay as f32 + 200.0)) as f64;
        while self.yaw > 360.0 {
            self.yaw -= 360.0;
            self.prev_yaw -= 360.0;
        }
        if world.remote { return; }
        if self.delay == -1 { self.restart(world); }
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        for _ in 0..TRIES {
            let Some(mut mob) = create_mob(world, &self.mob) else { return };
            let (bx, by, bz) = (x as f64, y as f64, z as f64);
            let around = Aabb::new(bx - 8.0, by - 4.0, bz - 8.0, bx + 9.0, by + 5.0, bz + 9.0);
            if count_like(world, &mob, &around) >= MAX_NEARBY {
                self.restart(world);
                return;
            }
            let mx = bx + (world.rand.next_f64() - world.rand.next_f64()) * 4.0;
            let my = (y + world.rand.next_i32_bound(3) - 1) as f64;
            let mz = bz + (world.rand.next_f64() - world.rand.next_f64()) * 4.0;
            mob.set_position(mx, my, mz);
            mob.yaw = world.rand.next_f32() * 360.0;
            if !can_spawn_here(world, &mob) { continue; }
            let id = world.spawn_entity(mob.clone());
            for _ in 0..20 {
                // The cloud fills a 2-block box around the cage.
                let mut spread = |base: i32| base as f64 + 0.5 + (world.rand.next_f32() as f64 - 0.5) * 2.0;
                let (sx, sy, sz) = (spread(x), spread(y), spread(z));
                world.spawn_particle("smoke", sx, sy, sz, 0.0, 0.0, 0.0);
                world.spawn_particle("flame", sx, sy, sz, 0.0, 0.0, 0.0);
            }
            spawn_puff(world, &mut mob);
            if let Some(e) = world.entity_mut(id) { e.rand = mob.rand; }
            self.restart(world);
        }
    }
}
