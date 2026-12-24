// SWARM-STUB: fits agent 7's objects to agent 5's entity base. Goes away when the objects call the base directly.
use super::*;
use crate::entity::{living, pass_fall, Attacker, Behavior};
use crate::physics::Aabb;

impl Entity {
    pub fn is_mob(&self) -> bool { self.kind.is_mob() }
    pub fn set_dead(&mut self, world: &mut World) { self.remove(world) }
    pub fn can_be_hit(&self) -> bool { self.behavior().is_target(self) }

    /// Hurt by the entity `by`, or by the world.
    pub fn attack(&mut self, world: &mut World, by: Option<i32>, damage: i32) -> bool {
        let by = by.and_then(|id| world.entity(id)).map(Attacker::of);
        self.hurt(world, by.as_ref(), damage)
    }

    pub fn holds_fishing_rod(&self) -> bool { self.behavior().held_item(self).is_some_and(|s| s.id == 346) }

    /// Unit vector of the view. Only living things have one.
    pub fn look_vector(&self) -> Option<Vec3d> { self.is_living().then(|| { let v = living::look(self.yaw, self.pitch); Vec3d::new(v.x, v.y, v.z) }) }

    pub fn push(&mut self, x: f64, y: f64, z: f64) { self.behavior().add_velocity(self, x, y, z) }
    pub fn collide_with(&mut self, world: &mut World, other: &mut Entity) { self.behavior().push(self, world, other) }
    pub fn colliders(&self, world: &World, area: &Aabb) -> Vec<Aabb> { crate::entity::obstacles(world, self, area) }
}

struct Object;
static OBJECT: Object = Object;
pub fn behavior(_: &EntityKind) -> &'static dyn Behavior { &OBJECT }

impl Behavior for Object {
    fn tick(&self, e: &mut Entity, world: &mut World) { super::tick(e, world) }
    fn touch_water(&self, e: &mut Entity, world: &mut World) -> bool {
        if matches!(e.kind, EntityKind::Item(_)) { let b = e.aabb; return crate::entity::wade(world, &b, e); }
        e.base_touch_water(world)
    }
    fn makes_steps(&self) -> bool { false }
    fn land(&self, e: &mut Entity, world: &mut World, distance: f32) { pass_fall(e, world, distance) }
    fn seat_height(&self, e: &Entity) -> f64 { if is_vehicle(e) { -0.3f32 as f64 } else { e.height as f64 * 0.75 } }
    fn seat_rider(&self, e: &Entity, rider: &mut Entity) { seat(e, rider) }
    fn solid_box(&self, e: &Entity) -> Option<Aabb> { matches!(e.kind, EntityKind::Boat(_)).then_some(e.aabb) }
    fn blocked_by(&self, e: &Entity, other: &Entity) -> Option<Aabb> { is_vehicle(e).then_some(other.aabb) }
    fn is_target(&self, e: &Entity) -> bool { can_be_hit(e) }
    fn target_margin(&self, e: &Entity) -> f32 { target_margin(e) }
    fn is_pushable(&self, e: &Entity) -> bool { is_vehicle(e) }
    fn push(&self, e: &mut Entity, world: &mut World, other: &mut Entity) {
        if matches!(e.kind, EntityKind::Minecart(_)) { minecart::collide(e, world, other) } else { e.base_push(world, other) }
    }
    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool { attack(e, world, by.map(|b| b.id), damage) }
    fn remove(&self, e: &mut Entity, world: &mut World) {
        on_death(e, world);
        e.dead = true;
    }
    fn touched_by_player(&self, e: &mut Entity, world: &mut World, player: &mut Entity) {
        let id = player.id;
        let EntityKind::Player(p) = &mut player.kind else { return };
        touched_by_player(e, world, id, &mut |stack| p.inventory.add_stack(stack));
    }
}

/// Is the box in water, counting how high each cell is filled?
pub fn in_water_level(world: &World, b: &Aabb) -> bool {
    crate::entity::any_block(world, b, |id, meta, y| {
        let top = (y + 1) as f64 - if meta < 8 { meta as f64 / 8.0 } else { 0.0 };
        crate::entity::is_water(id) && top >= b.min_y
    })
}
