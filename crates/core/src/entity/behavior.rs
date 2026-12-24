//! What sets one kind of entity apart from the next.
//!
//! Every method has the rule shared by all entities, or by all living ones, as its default. A kind
//! overrides only its differences. To extend a rule instead of replacing it, call the matching
//! function in [`living`] or the `base_*` method of [`Entity`] from the override.
use super::*;

#[allow(unused_variables)]
pub trait Behavior: Sync {
    // --- ticking ---

    /// A whole game tick, when not riding.
    fn tick(&self, e: &mut Entity, world: &mut World) {
        if e.is_living() { living::tick(e, world) } else { self.base_tick(e, world) }
    }
    /// A whole game tick while riding `e.vehicle`.
    fn tick_ridden(&self, e: &mut Entity, world: &mut World) { e.base_tick_ridden(world) }
    /// The bookkeeping that comes first in a tick: water, fire, void and, for living entities, air and timers.
    fn base_tick(&self, e: &mut Entity, world: &mut World) {
        if e.is_living() { living::base_tick(e, world) } else { e.base_tick(world) }
    }
    /// The part of a living entity's tick that decides, moves and pushes.
    fn update(&self, e: &mut Entity, world: &mut World) { living::update(e, world) }
    /// Decide what to do this tick.
    fn act(&self, e: &mut Entity, world: &mut World) { living::idle(e, world) }
    /// Dead or asleep: does not act.
    fn is_frozen(&self, e: &Entity) -> bool { e.living.health <= 0 }

    // --- moving ---

    fn move_entity(&self, e: &mut Entity, world: &mut World, dx: f64, dy: f64, dz: f64) { e.base_move(world, dx, dy, dz) }
    /// Walk, swim or climb by the current wishes, and fall.
    fn travel(&self, e: &mut Entity, world: &mut World) { living::walk(e, world) }
    fn jump(&self, e: &mut Entity) { living::jump(e) }
    /// Look for water, let its current push, and tell whether there is any.
    fn touch_water(&self, e: &mut Entity, world: &mut World) -> bool { e.base_touch_water(world) }
    fn in_water(&self, e: &Entity, world: &World) -> bool { e.in_water }
    fn on_ladder(&self, e: &Entity, world: &World) -> bool { living::at_ladder(e, world) }
    fn breathes_water(&self) -> bool { false }
    /// Makes step sounds and tramples blocks.
    fn makes_steps(&self) -> bool { true }
    fn is_sneaking(&self, e: &Entity) -> bool { e.flag(FLAG_SNEAKING) }
    /// Hit the ground after falling `distance` blocks.
    fn land(&self, e: &mut Entity, world: &mut World, distance: f32) {
        if e.is_living() { living::land(e, world, distance) } else { pass_fall(e, world, distance) }
    }
    fn in_portal(&self, e: &mut Entity) {}

    // --- body ---

    fn eye_height(&self, e: &Entity) -> f32 { if e.is_living() { e.height * 0.85 } else { 0.0 } }
    /// Height of a rider's seat above `e.y`.
    fn seat_height(&self, e: &Entity) -> f64 { e.height as f64 * 0.75 }
    /// How far above the seat this entity sits when it rides.
    fn riding_height(&self, e: &Entity) -> f64 { e.y_offset as f64 }
    /// Put `rider` on the seat.
    fn seat_rider(&self, e: &Entity, rider: &mut Entity) { e.base_seat_rider(rider) }
    /// Solid box that stops every other entity (boats).
    fn solid_box(&self, e: &Entity) -> Option<Aabb> { None }
    /// Box of `other` that stops this entity (boats and minecarts).
    fn blocked_by(&self, e: &Entity, other: &Entity) -> Option<Aabb> { None }
    /// Crosshair and projectiles can hit it.
    fn is_target(&self, e: &Entity) -> bool { e.is_living() && !e.dead }
    /// Margin added around the box when aiming.
    fn target_margin(&self, e: &Entity) -> f32 { 0.1 }
    fn is_pushable(&self, e: &Entity) -> bool { e.is_living() && !e.dead }
    /// `other` walked into this entity.
    fn push(&self, e: &mut Entity, world: &mut World, other: &mut Entity) { e.base_push(world, other) }
    fn add_velocity(&self, e: &mut Entity, x: f64, y: f64, z: f64) {
        e.motion_x += x;
        e.motion_y += y;
        e.motion_z += z;
    }
    fn is_inside_block(&self, e: &Entity, world: &World) -> bool { e.base_is_inside_block(world) }
    fn held_item(&self, e: &Entity) -> Option<ItemStack> { None }

    // --- harm ---

    /// Take a hit. True when it counted.
    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool {
        if e.is_living() { return living::hurt(e, world, by, damage); }
        e.velocity_changed = true;
        false
    }
    /// Lose health. Players let armour take a share.
    fn lose_health(&self, e: &mut Entity, amount: i32) { e.living.health -= amount; }
    /// Touch fire or lava.
    fn burn(&self, e: &mut Entity, world: &mut World, damage: i32) { if !e.fire_immune { e.hurt(world, None, damage); } }
    /// Fall out of the bottom of the world.
    fn fall_into_void(&self, e: &mut Entity, world: &mut World) {
        if e.is_living() { e.hurt(world, None, 4); } else { e.remove(world) }
    }
    fn struck_by_lightning(&self, e: &mut Entity, world: &mut World) { base_lightning(e, world) }
    fn die(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>) { living::die(e, world, by) }
    /// Leave the world.
    fn remove(&self, e: &mut Entity, world: &mut World) { e.dead = true; }
    fn drop_loot(&self, e: &mut Entity, world: &mut World) { living::drop_loot(e, world) }
    /// Item dropped zero to two times on death.
    fn loot(&self, e: &Entity) -> i32 { 0 }
    /// Entity status byte from a server.
    fn on_status(&self, e: &mut Entity, world: &mut World, status: i8) { if e.is_living() { living::on_status(e, world, status) } }

    // --- sounds ---

    fn idle_sound(&self, e: &mut Entity) -> Option<&'static str> { None }
    fn hurt_sound(&self) -> Option<&'static str> { Some("random.hurt") }
    fn death_sound(&self) -> Option<&'static str> { Some("random.hurt") }
    fn volume(&self) -> f32 { 1.0 }
    fn talk_interval(&self) -> i32 { 80 }

    // --- mobs ---

    /// Fastest nod while watching something, in degrees per tick.
    fn nod_speed(&self, e: &Entity) -> f32 { 40.0 }
    fn despawns(&self, e: &Entity) -> bool { true }
    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { living::has_room(e, world) }
    fn pack_limit(&self) -> i32 { 4 }
    /// How much a walker likes to stand at a block.
    fn block_weight(&self, world: &World, x: i32, y: i32, z: i32) -> f32 { 0.0 }
    fn find_target(&self, e: &mut Entity, world: &World) -> Option<i32> { None }
    /// The target is in sight, `distance` away.
    fn attack(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) {}
    fn lost_sight(&self, e: &mut Entity, world: &mut World, target: i32, distance: f32) {}

    // --- players ---

    /// Right click by a player. True when it used up the click.
    fn interact(&self, e: &mut Entity, world: &mut World, player: &mut Entity) -> bool { false }
    /// A player's body is next to this one.
    fn touched_by_player(&self, e: &mut Entity, world: &mut World, player: &mut Entity) {}
}

pub fn base_lightning(e: &mut Entity, world: &mut World) {
    e.behavior().burn(e, world, 5);
    e.fire += 1;
    if e.fire == 0 { e.fire = 300; }
}

/// Nothing but the shared rules.
struct Plain;
impl Behavior for Plain {}

pub fn of(kind: &EntityKind) -> &'static dyn Behavior {
    match kind {
        EntityKind::Player(_) => &player::PlayerBehavior,
        EntityKind::Mob => &Plain,
        k if k.is_mob() => mobs::behavior(k),
        k => objects::behavior(k),
    }
}
