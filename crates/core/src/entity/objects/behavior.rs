//! How the objects differ from the rules every entity shares.
use super::*;
use crate::block::Screen;
use crate::entity::{pass_fall, using, wade, Attacker, Behavior};
use crate::physics::Aabb;

struct Object { steps: bool }

pub fn behavior(kind: &EntityKind) -> &'static dyn Behavior {
    // Beta switched step sounds off for everything that rolls, floats or falls, but forgot the fishing hook.
    if matches!(kind, EntityKind::FishingHook(_)) { &Object { steps: true } } else { &Object { steps: false } }
}

impl Behavior for Object {
    fn tick(&self, e: &mut Entity, world: &mut World) { super::tick(e, world) }
    /// Items feel water with their whole box, everything else only with the middle of it.
    fn touch_water(&self, e: &mut Entity, world: &mut World) -> bool {
        if !matches!(e.kind, EntityKind::Item(_)) { return e.base_touch_water(world); }
        let area = e.aabb;
        wade(world, &area, e)
    }
    /// A painting that something tries to move, such as a piston, falls off the wall instead.
    fn move_entity(&self, e: &mut Entity, world: &mut World, dx: f64, dy: f64, dz: f64) {
        if matches!(e.kind, EntityKind::Painting(_)) { shaken(e, world, dx, dy, dz) } else { e.base_move(world, dx, dy, dz) }
    }
    fn makes_steps(&self) -> bool { self.steps }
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

    /// The slightest push takes a picture off its wall. Beta drops another one if it happens again before the
    /// picture is gone.
    fn move_entity(&self, e: &mut Entity, world: &mut World, dx: f64, dy: f64, dz: f64) {
        if matches!(e.kind, EntityKind::Painting(_)) { shaken(e, world, dx, dy, dz) } else { e.base_move(world, dx, dy, dz) }
    }

    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
        attack(e, world, by, damage)
    }
    fn remove(&self, e: &mut Entity, world: &mut World) {
        on_death(e, world);
        e.dead = true;
    }

    fn interact(&self, e: &mut Entity, world: &mut World, player: &mut Entity) -> bool {
        let held = player.behavior().held_item(player).map(|s| s.id);
        let from = Vec3d::new(player.x, player.y, player.z);
        let EntityKind::Player(p) = &mut player.kind else { return false };
        match interact(e, world, player.id, from, held) {
            Interaction::Pass => return false,
            Interaction::Done => {}
            Interaction::Ride => if !world.remote { player.mount_held(world, e) },
            Interaction::OpenChest => if !world.remote { using::open_window(world, player, Screen::Cart(e.id)) },
            Interaction::UseCoal => {
                let left = p.inventory.selected_stack().map(|s| ItemStack { count: s.count.saturating_sub(1), ..s });
                p.inventory.set_selected(left.filter(|s| s.count > 0));
            }
        }
        true
    }
    fn touched_by_player(&self, e: &mut Entity, world: &mut World, player: &mut Entity) {
        let id = player.id;
        let EntityKind::Player(p) = &mut player.kind else { return };
        let picked = touched_by_player(e, world, id, &mut |stack| p.inventory.add_stack(stack));
        if let (1.., EntityKind::Item(i)) = (picked, &e.kind) { using::picked_up(player, i.stack.id); }
    }
}

/// Hurt entity `target` in the name of entity `by`, or of nobody. True when the hit counted.
pub(crate) fn strike(world: &mut World, target: i32, by: Option<i32>, damage: i32) -> bool {
    // Looked up while everybody is in place: people do get hit by their own arrows.
    let by = by.and_then(|id| world.entity_or_departed(id)).map(Attacker::of);
    world.with_entity(target, |e, world| e.hurt(world, by.as_ref(), damage)) == Some(true)
}

/// Is the box in water, counting how high each cell is filled?
pub(super) fn in_water_level(world: &World, b: &Aabb) -> bool {
    crate::entity::any_block(world, b, |id, meta, y| {
        let top = (y + 1) as f64 - if meta < 8 { meta as f64 / 8.0 } else { 0.0 };
        crate::entity::is_water(id) && top >= b.min_y
    })
}
