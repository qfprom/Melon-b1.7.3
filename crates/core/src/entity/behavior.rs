// SWARM-STUB: the trait belongs to agent 5 (player). Defaults are the rules every living entity shares.
//! What sets one kind of entity apart from the next. Each kind overrides only its differences.
use super::*;

pub trait Behavior: Sync {
    /// A whole game tick.
    fn tick(&self, e: &mut Entity, world: &mut World) { living::tick(e, world) }
    /// The part of the tick that decides, moves and pushes.
    fn update(&self, e: &mut Entity, world: &mut World) { living::update(e, world) }
    /// Decide what to do this tick.
    fn act(&self, e: &mut Entity, world: &mut World) { living::idle(e, world) }
    fn is_frozen(&self, e: &Entity) -> bool { e.living.health <= 0 }
    fn travel(&self, e: &mut Entity, world: &mut World) { living::walk(e, world) }
    fn in_water(&self, e: &Entity, _world: &World) -> bool { e.in_water }
    fn on_ladder(&self, e: &Entity, world: &World) -> bool { living::at_ladder(e, world) }
    fn breathes_water(&self) -> bool { false }
    fn makes_steps(&self) -> bool { true }
    fn land(&self, e: &mut Entity, world: &mut World, distance: f32) { living::land(e, world, distance) }

    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool { living::hurt(e, world, by, damage) }
    fn die(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>) { living::die(e, world, by) }
    /// Called instead of simply marking the entity dead.
    fn remove(&self, e: &mut Entity, _world: &mut World) { e.dead = true; }
    fn drop_loot(&self, e: &mut Entity, world: &mut World) {
        let id = self.loot(e);
        if id <= 0 { return; }
        for _ in 0..e.rand.next_i32_bound(3) { e.drop_item(world, id, 1, 0, 0.0); }
    }
    /// Item dropped zero to two times on death.
    fn loot(&self, _e: &Entity) -> i32 { 0 }

    fn idle_sound(&self, _e: &mut Entity) -> Option<&'static str> { None }
    fn hurt_sound(&self) -> Option<&'static str> { Some("random.hurt") }
    fn death_sound(&self) -> Option<&'static str> { Some("random.hurt") }
    fn volume(&self) -> f32 { 1.0 }
    fn talk_interval(&self) -> i32 { 80 }

    fn eye_height(&self, e: &Entity) -> f32 { e.height * 0.85 }
    fn seat_height(&self, e: &Entity) -> f64 { e.height as f64 * 0.75 }
    /// Fastest nod while watching something, in degrees per tick.
    fn nod_speed(&self, _e: &Entity) -> f32 { 40.0 }
    fn despawns(&self, _e: &Entity) -> bool { true }

    fn can_spawn(&self, e: &mut Entity, world: &mut World) -> bool { living::has_room(e, world) }
    fn pack_limit(&self) -> i32 { 4 }
    /// How much a walker likes to stand at a block.
    fn block_weight(&self, _world: &World, _x: i32, _y: i32, _z: i32) -> f32 { 0.0 }
    /// Creatures that stand still or circle do not walk towards their goal.
    fn holds_position(&self, _e: &Entity) -> bool { false }
    fn find_target(&self, _e: &mut Entity, _world: &World) -> Option<i32> { None }
    /// The target is in sight, `distance` away.
    fn attack(&self, _e: &mut Entity, _world: &mut World, _target: i32, _distance: f32) {}
    fn lost_sight(&self, _e: &mut Entity, _world: &mut World, _target: i32, _distance: f32) {}

    /// Right click by a player. True when it did something that uses up the click.
    fn interact(&self, _e: &mut Entity, _world: &mut World, _player: &mut Entity) -> bool { false }
    /// A player's body is next to this one.
    fn touched_by_player(&self, _e: &mut Entity, _world: &mut World, _player: &mut Entity) {}
    fn struck_by_lightning(&self, e: &mut Entity, world: &mut World) { base_lightning(e, world) }
}

pub fn base_lightning(e: &mut Entity, world: &mut World) {
    if !e.fire_immune { e.hurt(world, None, 5); }
    e.fire += 1;
    if e.fire == 0 { e.fire = 300; }
}

struct Inert;
impl Behavior for Inert { fn tick(&self, e: &mut Entity, world: &mut World) { e.base_tick(world) } }

struct Dropped;
impl Behavior for Dropped { fn tick(&self, e: &mut Entity, world: &mut World) { tick_item(e, world) } }

struct Player;
impl Behavior for Player {
    fn update(&self, e: &mut Entity, world: &mut World) { living::update_player(e, world) }
    fn act(&self, _e: &mut Entity, _world: &mut World) {}
    fn is_frozen(&self, e: &Entity) -> bool { e.living.health <= 0 || matches!(&e.kind, EntityKind::Player(p) if p.sleeping) }
    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, damage: i32) -> bool { living::hurt_player(e, world, by, damage) }
    fn eye_height(&self, _e: &Entity) -> f32 { 0.12 }
}

pub fn of(kind: &EntityKind) -> &'static dyn Behavior {
    match kind {
        EntityKind::Player(_) => &Player,
        EntityKind::Item(_) => &Dropped,
        k if k.is_mob() => mobs::behavior(k),
        _ => &Inert,
    }
}
