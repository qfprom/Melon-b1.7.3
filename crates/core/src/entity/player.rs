//! The player: input, armour, hits given and taken, reach, digging, sleeping, dying and respawning.
//!
//! Beta has no hunger and no sprinting. Food heals at once ([`living::heal`]).
use super::*;
use crate::block;
use crate::dimension::travel::{portal_pitch, PortalTimer};
use crate::events::Event;
use crate::item::usage::{self, UseTarget};
use crate::item::Inventory;
use crate::math_helper::atan;
use crate::stats::{self, StatId};

/// Blocks can be used from this far away, entities from [`ENTITY_REACH`].
pub const BLOCK_REACH: f64 = 4.0;
pub const ENTITY_REACH: f64 = 3.0;
const PI: f32 = std::f32::consts::PI;
const BED: u8 = 26;
const FIRE: u8 = 51;
/// Step from the foot of a bed to its head, by the low two metadata bits.
const BED_DIRECTIONS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// Ticks in bed until the night is skipped.
pub const FULL_SLEEP: i32 = 100;

pub type BlockAt = (i32, i32, i32);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerData {
    pub name: String,
    pub inventory: Inventory,
    /// No longer one of the world's players: respawned in a new body, or went to another dimension. The old body
    /// may still lie in the world for a tick.
    pub gone: bool,
    /// This program's own player: moves by `controls`. Others are moved by the network.
    pub local: bool,
    /// Set for the player of a connection on a dedicated server.
    pub served: Option<Served>,
    pub controls: Controls,
    pub score: i32,
    /// 0 overworld, -1 Nether.
    pub dimension: i32,
    /// Fraction of a health point, in 25ths, that armour has not absorbed yet.
    pub armor_remainder: i32,

    pub sleeping: bool,
    /// Counts up in bed to 100, then on to 110 while the screen clears after waking.
    pub sleep_timer: i32,
    pub bed: Option<BlockAt>,
    /// Bed to respawn at.
    pub spawn: Option<BlockAt>,
    /// Shift of the lying body, for drawing.
    pub bed_shift: (f32, f32),

    pub swinging: bool,
    pub swing_ticks: i32,
    pub digging: Digging,
    /// Counts the clicks that make the hand sink and rise again. Drawing compares it with the value it saw last.
    pub hand_dips: u32,
    /// Damage that use has added to stacks in hand. It tells a tool that wore down from another one in its place.
    pub worn: i32,

    pub portal: PortalTimer,
    /// The portal journey is due. Whoever owns the worlds clears this and moves the player.
    pub wants_travel: bool,

    /// Strength of the walking bob.
    pub bob: f32, pub prev_bob: f32,
    /// Where the cape hangs, trailing behind.
    pub cape: [f64; 3], pub prev_cape: [f64; 3],
    /// The line that is out. It stays so when the hook vanished by itself, until the next click winds it in.
    pub fishing_hook: Option<i32>,
    /// What winding that line in would do, as of the hook's last tick.
    pub line: super::objects::Reeled,
    /// The window the player looks into.
    pub window: Option<using::Window>,
    /// The sign whose text the player types.
    pub editing_sign: Option<BlockAt>,
    /// Where the current minecart ride began.
    pub ride_start: Option<BlockAt>,
    /// Progress for the statistics screen since the last time it was taken.
    pub stats: Stats,
}

/// A player on a dedicated server. The client moves the body, so it ticks when a movement packet comes
/// ([`tick_served`]) and not with the world, and its position is at the feet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Served {
    /// Ticks without damage after entering the world.
    pub safe_ticks: i32,
    /// Whether other players can hurt this one.
    pub pvp: bool,
}

impl PlayerData {
    pub fn held(&self) -> Option<ItemStack> { self.inventory.selected_stack() }

    /// Apply an item rule to the stack in hand. What it counts goes to the statistics, and a stack it used up is gone.
    pub fn use_held<R>(&mut self, rule: impl FnOnce(&mut ItemStack, &mut dyn FnMut(StatId)) -> R) -> Option<R> {
        let mut held = self.held()?;
        let before = held;
        let result = rule(&mut held, &mut |stat| self.stats.count(stat, 1));
        self.inventory.set_selected(Some(held));
        self.note_wear(Some(before));
        Some(result)
    }

    /// Call after use changed the stack in hand, which was `before`.
    pub(super) fn note_wear(&mut self, before: Option<ItemStack>) {
        if let (Some(before), Some(now)) = (before, self.held()) {
            if before.id == now.id { self.worn += i32::from(now.damage) - i32::from(before.damage); }
        }
    }
}

/// Keys the local player holds down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Controls { pub forward: bool, pub back: bool, pub left: bool, pub right: bool, pub jump: bool, pub sneak: bool }

impl Controls {
    pub fn key(&mut self, key: crate::input::MoveKey) -> &mut bool {
        use crate::input::MoveKey::*;
        match key { Forward => &mut self.forward, Back => &mut self.back, Left => &mut self.left, Right => &mut self.right, Jump => &mut self.jump, Sneak => &mut self.sneak }
    }

    /// Wished movement as (left, forward).
    pub fn movement(&self) -> (f32, f32) {
        let axis = |plus: bool, minus: bool| {
            let v = plus as i32 as f32 - minus as i32 as f32;
            if self.sneak { (v as f64 * 0.3) as f32 } else { v }
        };
        (axis(self.left, self.right), axis(self.forward, self.back))
    }
}

/// Things counted for the statistics screen. Distances are in centimetres, damage in half hearts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    TicksPlayed, Walked, Swum, Fallen, Climbed, Flown, Dived, ByMinecart, ByBoat, ByPig, Jumps, ItemsDropped,
    DamageDealt, DamageTaken, Deaths, MobKills, PlayerKills,
    /// Achievements: a minecart ride of 1 km, a monster killed, a deep fall on a pig.
    LongRide, MonsterKill, FlyPig,
}
const STAT_COUNT: usize = Stat::FlyPig as usize + 1;
/// Numbers of the same in the save format.
const STAT_IDS: [StatId; STAT_COUNT] = [
    stats::PLAY_ONE_MINUTE, stats::WALK_ONE_CM, stats::SWIM_ONE_CM, stats::FALL_ONE_CM, stats::CLIMB_ONE_CM, stats::FLY_ONE_CM,
    stats::DIVE_ONE_CM, stats::MINECART_ONE_CM, stats::BOAT_ONE_CM, stats::PIG_ONE_CM, stats::JUMP, stats::DROP,
    stats::DAMAGE_DEALT, stats::DAMAGE_TAKEN, stats::DEATHS, stats::MOB_KILLS, stats::PLAYER_KILLS,
    stats::ON_A_RAIL, stats::KILL_ENEMY, stats::FLY_PIG,
];

/// Pending statistics. Mined blocks are kept as (block ID, amount).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    counts: [i32; STAT_COUNT],
    pub blocks_mined: Vec<(u8, i32)>,
    /// Everything else, items used and broken among it, by its number in the save format.
    others: Vec<(StatId, i32)>,
}

impl Stats {
    pub fn add(&mut self, stat: Stat, n: i32) { self.counts[stat as usize] += n; }
    pub fn get(&self, stat: Stat) -> i32 { self.counts[stat as usize] }
    pub fn is_empty(&self) -> bool { *self == Self::default() }
    pub fn count(&mut self, id: StatId, n: i32) { self.others.push((id, n)); }

    /// Take everything counted since the last time, by its number in the save format.
    pub fn take(&mut self) -> Vec<(StatId, i32)> {
        let all = std::mem::take(self);
        STAT_IDS.into_iter().zip(all.counts).filter(|&(_, n)| n != 0)
            .chain(all.blocks_mined.into_iter().filter_map(|(b, n)| Some((stats::mined(b)?, n))))
            .chain(all.others).collect()
    }
}

/// A new player at the origin. The caller places it, usually with [`respawn`] or from a save.
pub fn new_player(name: &str) -> Entity {
    let data = PlayerData { name: name.into(), ..Default::default() };
    let mut e = Entity::new(EntityKind::Player(Box::new(data)));
    (e.yaw, e.pitch) = (0.0, 0.0);
    e.fire_resistance = 20;
    e
}

impl Entity {
    /// Player state. Panics for anything else.
    pub fn player(&self) -> &PlayerData { if let EntityKind::Player(p) = &self.kind { p } else { panic!("not a player") } }
    pub fn player_mut(&mut self) -> &mut PlayerData { if let EntityKind::Player(p) = &mut self.kind { p } else { panic!("not a player") } }
}

pub struct PlayerBehavior;

impl Behavior for PlayerBehavior {
    fn tick(&self, e: &mut Entity, world: &mut World) {
        if let Some(served) = &mut e.player_mut().served {
            served.safe_ticks -= 1;
            return;
        }
        lie_in_bed(e, world);
        self.base_tick(e, world);
        if e.player().local { meet_portal(e, world); }
        // A journey starts here. The player does the rest of his tick where he arrives.
        if !e.player().wants_travel { finish_tick(e, world); }
    }

    fn tick_ridden(&self, e: &mut Entity, world: &mut World) {
        let from = e.pos();
        e.base_tick_ridden(world);
        let p = e.player_mut();
        p.prev_bob = std::mem::take(&mut p.bob);
        count_ride(e, world, from);
    }

    fn update(&self, e: &mut Entity, world: &mut World) {
        if e.living.puppet {
            // Another player on a server: no physics, just the way there.
            self.act(e, world);
            living::glide(e);
            return bob(e);
        }
        if e.player().local { steer(e, world); }
        if world.difficulty == 0 && e.living.health < 20 && e.ticks_existed % 20 * 12 == 0 { living::heal(e, 1); }
        e.player_mut().inventory.tick();
        using::update_maps(e, world);
        living::update(e, world);
        bob(e);
        if e.living.health <= 0 { return; }
        for id in world.entities_in_aabb(&e.aabb.expand(1.0, 0.0, 1.0)) {
            if id == e.id { continue; }
            with_entity(world, id, |o, w| if !o.dead { o.behavior().touched_by_player(o, w, e) });
        }
    }

    fn act(&self, e: &mut Entity, _world: &mut World) {
        let p = e.player_mut();
        if p.swinging {
            p.swing_ticks += 1;
            if p.swing_ticks >= 8 { (p.swing_ticks, p.swinging) = (0, false); }
        } else {
            p.swing_ticks = 0;
        }
        let swing = p.swing_ticks as f32 / 8.0;
        let wish = p.local.then(|| (p.controls.movement(), p.controls.jump));
        e.living.swing = swing;
        if let Some(((strafe, forward), jump)) = wish {
            (e.living.strafe, e.living.forward, e.living.jumping) = (strafe, forward, jump);
        }
    }

    fn is_frozen(&self, e: &Entity) -> bool { e.living.health <= 0 || e.player().sleeping }

    fn travel(&self, e: &mut Entity, world: &mut World) {
        let from = e.pos();
        living::walk(e, world);
        count_travel(e, world, from);
    }

    fn jump(&self, e: &mut Entity) {
        living::jump(e);
        e.player_mut().stats.add(Stat::Jumps, 1);
    }

    fn is_sneaking(&self, e: &Entity) -> bool {
        let p = e.player();
        if p.local { p.controls.sneak && !p.sleeping } else { e.flag(FLAG_SNEAKING) }
    }

    fn land(&self, e: &mut Entity, world: &mut World, distance: f32) {
        if distance >= 2.0 { e.player_mut().stats.add(Stat::Fallen, round(distance as f64 * 100.0)); }
        living::land(e, world, distance);
    }

    fn in_portal(&self, e: &mut Entity) { e.player_mut().portal.touch(); }

    fn eye_height(&self, e: &Entity) -> f32 { if e.living.puppet { 0.0 } else if e.is_served() { 1.62 } else { 0.12 } }
    fn riding_height(&self, e: &Entity) -> f64 { (e.y_offset - 0.5) as f64 }
    fn is_inside_block(&self, e: &Entity, world: &World) -> bool { !e.player().sleeping && e.base_is_inside_block(world) }
    fn held_item(&self, e: &Entity) -> Option<ItemStack> { e.player().held() }
    fn despawns(&self, _e: &Entity) -> bool { false }

    fn hurt(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>, mut damage: i32) -> bool {
        if e.player().served.as_ref().is_some_and(|s| s.safe_ticks > 0 || !s.pvp && by.is_some_and(|a| {
            a.kind.is_player() || matches!(a.kind, EntityKind::Arrow(_)) && a.owner.as_ref().is_some_and(|o| o.kind.is_player())
        })) { return false; }
        e.living.idle_ticks = 0;
        if e.living.health <= 0 { return false; }
        if e.player().sleeping && !world.remote { wake_up(e, world, true, false); }
        if by.is_some_and(|a| a.kind.is_monster() || matches!(a.kind, EntityKind::Arrow(_))) {
            damage = match world.difficulty { 0 => 0, 1 => damage / 3 + 1, 3 => damage * 3 / 2, _ => damage };
        }
        if damage == 0 { return false; }
        if let Some(a) = by {
            let foe = match &a.kind { EntityKind::Arrow(_) => a.owner.as_deref().unwrap_or(a), _ => a };
            if foe.kind.is_living() { mobs::rally_wolves(world, e, foe, false); }
        }
        e.player_mut().stats.add(Stat::DamageTaken, damage);
        living::hurt(e, world, by, damage)
    }

    /// Each armour point takes 1/25 off. The fraction left over counts towards the next hit.
    fn lose_health(&self, e: &mut Entity, amount: i32) {
        let p = e.player_mut();
        let total = amount * (25 - p.inventory.armor_value()) + p.armor_remainder;
        for stat in p.inventory.damage_armor(amount.min(i16::MAX as i32) as i16).into_iter().filter_map(stats::broken) { p.stats.count(stat, 1); }
        p.armor_remainder = total % 25;
        e.living.health -= total / 25;
    }

    fn die(&self, e: &mut Entity, world: &mut World, by: Option<&Attacker>) {
        if e.is_served() {
            // A server only empties the pockets. It does not even tell the others about the death.
            for s in e.player_mut().inventory.take_all() { throw_item(e, world, s, true); }
            return;
        }
        living::die(e, world, by);
        e.set_size(0.2, 0.2);
        e.set_position(e.x, e.y, e.z);
        e.motion_y = 0.10000000149011612;
        if e.player().name == "Notch" { throw_item(e, world, stack(260, 1, 0), true); }
        for s in e.player_mut().inventory.take_all() { throw_item(e, world, s, true); }
        (e.motion_x, e.motion_z) = (0.0, 0.0);
        if by.is_some() {
            let angle = (e.living.attacked_yaw + e.yaw) * PI / 180.0;
            e.motion_x = (-cos(angle) * 0.1) as f64;
            e.motion_z = (-sin(angle) * 0.1) as f64;
        }
        e.y_offset = 0.1;
        e.player_mut().stats.add(Stat::Deaths, 1);
    }
}

// --- ticking ---

fn tick_all(e: &mut Entity, world: &mut World) {
    lie_in_bed(e, world);
    e.behavior().base_tick(e, world);
    finish_tick(e, world);
}

/// Make this the player of a connection, standing where it stands now.
pub fn serve(e: &mut Entity, pvp: bool) {
    let feet = e.aabb.min_y;
    (e.y_offset, e.y_slide, e.step_height) = (0.0, 0.0, 0.0);
    e.player_mut().served = Some(Served { safe_ticks: 60, pvp });
    let (x, z, yaw, pitch) = (e.x, e.z, e.yaw, e.pitch);
    e.place_exactly(x, feet, z, yaw, pitch);
}

/// The whole tick of a connection's player, portals included. Sets `wants_travel` like the local player's.
pub fn tick_served(e: &mut Entity, world: &mut World, portals: bool) {
    tick_all(e, world);
    if !portals { return; }
    let step = e.player_mut().portal.tick();
    if step.interrupts {
        using::close_window(world, e);
        if e.vehicle.is_some() { e.mount(world, None); }
    }
    e.player_mut().wants_travel |= step.travel;
}

/// The view sways with the steps and tilts in the air.
fn bob(e: &mut Entity) {
    let alive = e.living.health > 0;
    let bob = if e.on_ground && alive { sqrt_d(e.motion_x * e.motion_x + e.motion_z * e.motion_z).min(0.1) } else { 0.0 };
    let tilt = if e.on_ground || !alive { 0.0 } else { atan(-e.motion_y * 0.20000000298023224) as f32 * 15.0 };
    let p = e.player_mut();
    p.prev_bob = p.bob;
    p.bob += (bob - p.bob) * 0.4;
    e.living.camera_pitch += (tilt - e.living.camera_pitch) * 0.8;
}

/// The part of a player's tick that comes after a journey, if there is one.
pub fn finish_tick(e: &mut Entity, world: &mut World) {
    e.behavior().update(e, world);
    living::turn_body(e);
    if e.living.puppet { living::swing_limbs(e); }
    using::check_window(e, world);
    trail_cape(e);
    let riding = e.vehicle.is_some();
    let p = e.player_mut();
    p.stats.add(Stat::TicksPlayed, 1);
    if !riding { p.ride_start = None; }
}

/// Stand in a portal, or recover from it.
fn meet_portal(e: &mut Entity, world: &mut World) {
    let mut step = e.player_mut().portal.tick();
    if world.remote && step.travel {
        // The server decides about the journey, so the fade just stays full.
        e.player_mut().portal.cooldown = 0;
        step.travel = false;
    }
    if step.interrupts {
        if !world.remote && e.vehicle.is_some() { e.mount(world, None); }
        using::close_window(world, e);
    }
    if step.trigger_sound { portal_sound(e, world, "portal.trigger"); }
    if step.travel {
        portal_sound(e, world, "portal.travel");
        e.player_mut().wants_travel = true;
    }
}

/// What the local player's keys and surroundings do before the common living update.
fn steer(e: &mut Entity, world: &mut World) {
    let p = e.player_mut();
    if p.controls.sneak && e.y_slide < 0.2 { e.y_slide = 0.2; }
    let side = e.width as f64 * 0.35;
    for (dx, dz) in [(-side, side), (-side, -side), (side, -side), (side, side)] { squeeze_out(e, world, e.x + dx, e.aabb.min_y + 0.5, e.z + dz); }
}

/// These two play right at the ear in Beta. The position lets the sound code do that.
fn portal_sound(e: &mut Entity, world: &mut World, name: &'static str) {
    let pitch = portal_pitch(&mut e.rand);
    e.play_sound(world, name, 1.0, pitch);
}

/// Slide the player out of a wall that a point of the body is in.
fn squeeze_out(e: &mut Entity, world: &World, x: f64, y: f64, z: f64) {
    let (bx, by, bz) = (floor(x), floor(y), floor(z));
    let is_shut = |dx: i32, dz: i32| (0..2).any(|up| is_normal_cube(world, bx + dx, by + up, bz + dz));
    if !is_shut(0, 0) { return; }
    let (fx, fz) = (x - bx as f64, z - bz as f64);
    let mut best = ((0, 0), 9999.0);
    for (way, far) in [((-1, 0), fx), ((1, 0), 1.0 - fx), ((0, -1), fz), ((0, 1), 1.0 - fz)] {
        if far < best.1 && !is_shut(way.0, way.1) { best = (way, far); }
    }
    const SPEED: f64 = 0.10000000149011612;
    match best.0 {
        (0, 0) => {}
        (way, 0) => e.motion_x = way as f64 * SPEED,
        (_, way) => e.motion_z = way as f64 * SPEED,
    }
}

fn trail_cape(e: &mut Entity) {
    let at = [e.x, e.y, e.z];
    let p = e.player_mut();
    p.prev_cape = p.cape;
    for ((cape, prev), at) in p.cape.iter_mut().zip(&mut p.prev_cape).zip(at) {
        let gap = at - *cape;
        if gap.abs() > 10.0 { (*cape, *prev) = (at, at); }
        *cape += gap * 0.25;
    }
}

/// Java's `Math.round`.
fn round(v: f64) -> i32 {
    // Adding a half first would round the number just below a half up.
    let whole = v.floor();
    whole as i32 + (v - whole >= 0.5) as i32
}
fn round_cm(square: f64) -> i32 { round((sqrt_d(square) * 100.0) as f64) }

fn count_travel(e: &mut Entity, world: &World, from: Vec3) {
    if e.vehicle.is_some() { return; }
    let (dx, dy, dz) = (e.x - from.x, e.y - from.y, e.z - from.z);
    let flat = round_cm(dx * dx + dz * dz);
    let (stat, cm) = if e.eyes_in_water(world) { (Stat::Dived, round_cm(dx * dx + dy * dy + dz * dz)) }
        else if e.in_water { (Stat::Swum, flat) }
        else if living::at_ladder(e, world) { (Stat::Climbed, if dy > 0.0 { round(dy * 100.0) } else { 0 }) }
        else if e.on_ground { (Stat::Walked, flat) }
        else { (Stat::Flown, if flat > 25 { flat } else { 0 }) };
    if cm > 0 { e.player_mut().stats.add(stat, cm); }
}

fn count_ride(e: &mut Entity, world: &World, from: Vec3) {
    let Some(vehicle) = e.vehicle.and_then(|v| world.entity(v)) else { return };
    let (dx, dy, dz) = (e.x - from.x, e.y - from.y, e.z - from.z);
    let cm = round_cm(dx * dx + dy * dy + dz * dz);
    if cm <= 0 { return; }
    let here = (floor(e.x), floor(e.y), floor(e.z));
    match vehicle.kind {
        EntityKind::Boat(_) => e.player_mut().stats.add(Stat::ByBoat, cm),
        EntityKind::Pig(_) => e.player_mut().stats.add(Stat::ByPig, cm),
        EntityKind::Minecart(_) => {
            let p = e.player_mut();
            p.stats.add(Stat::ByMinecart, cm);
            let start = *p.ride_start.get_or_insert(here);
            let d = [start.0 - here.0, start.1 - here.1, start.2 - here.2].map(|d| (d as f64) * d as f64);
            if (d[0] + d[1] + d[2]).sqrt() >= 1000.0 { p.stats.add(Stat::LongRide, 1); }
        }
        _ => {}
    }
}

// --- items ---

/// Drop a stack in front of the player, or scatter it around as on death. Returns the item's ID.
pub fn throw_item(e: &mut Entity, world: &mut World, stack: ItemStack, scatter: bool) -> i32 {
    let y = e.y - 0.30000001192092896 + e.eye_height() as f64;
    let mut item = Entity::new_item(e.x, y, e.z, stack);
    if let EntityKind::Item(data) = &mut item.kind { data.pickup_delay = 40; }
    if scatter {
        let speed = e.rand.next_f32() * 0.5;
        let angle = e.rand.next_f32() * PI * 2.0;
        item.motion_x = (-sin(angle) * speed) as f64;
        item.motion_y = 0.20000000298023224;
        item.motion_z = (cos(angle) * speed) as f64;
    } else {
        let (yaw, pitch) = (e.yaw / 180.0 * PI, e.pitch / 180.0 * PI);
        item.motion_x = (-sin(yaw) * cos(pitch) * 0.3) as f64;
        item.motion_y = (-sin(pitch) * 0.3 + 0.1) as f64;
        item.motion_z = (cos(yaw) * cos(pitch) * 0.3) as f64;
        let angle = (e.rand.next_f32() * PI * 2.0) as f64;
        let speed = (0.02 * e.rand.next_f32()) as f64;
        let (sine, cosine) = objects::trig::sin_cos(angle);
        item.motion_x += cosine * speed;
        item.motion_y += (e.spread() * 0.1) as f64;
        item.motion_z += sine * speed;
    }
    e.player_mut().stats.add(Stat::ItemsDropped, 1);
    // The server drops what its player throws.
    if world.remote && e.player().local { return 0; }
    world.spawn_entity(item)
}

/// The drop key: throw one item of the stack in hand.
pub fn throw_held_item(e: &mut Entity, world: &mut World) {
    let p = e.player_mut();
    let Some(mut held) = p.held() else { return };
    let one = held.split(1);
    p.inventory.set_selected(Some(held));
    throw_item(e, world, one, false);
}

/// Start the arm swing.
pub fn swing_arm(e: &mut Entity) {
    let p = e.player_mut();
    (p.swing_ticks, p.swinging) = (-1, true);
}

// --- other entities ---

/// Count a kill, by hand or by something the player shot.
pub(super) fn credit_kill(p: &mut PlayerData, victim: &EntityKind) {
    p.stats.add(if matches!(victim, EntityKind::Player(_)) { Stat::PlayerKills } else { Stat::MobKills }, 1);
    if victim.is_monster() { p.stats.add(Stat::MonsterKill, 1); }
}

/// Left click on an entity: hit it with the item in hand.
pub fn attack(e: &mut Entity, world: &mut World, target: i32) {
    let mut damage = e.player().inventory.attack_damage();
    if damage <= 0 { return; }
    if e.motion_y < 0.0 { damage += 1; }
    let attacker = Attacker::of(e);
    let Some(victim) = with_entity(world, target, |t, w| {
        let was_alive = t.is_alive();
        t.hurt(w, Some(&attacker), damage);
        t.is_living().then(|| (Attacker::of(t), was_alive, t.is_alive()))
    }).flatten() else { return };
    let (victim, was_alive, is_alive) = victim;
    let p = e.player_mut();
    if was_alive && !is_alive { credit_kill(p, &victim.kind); }
    with_entity(world, target, |t, _| apply_held(t, e, |stack, count, t| usage::hit_entity(count, stack, t)));
    if is_alive { mobs::rally_wolves(world, e, &victim, true); }
    e.player_mut().stats.add(Stat::DamageDealt, damage);
}

/// Right click on an entity: ride, milk, open, tame. Otherwise use the item in hand on it.
pub fn interact(e: &mut Entity, world: &mut World, target: i32) {
    with_entity(world, target, |t, w| if !t.behavior().interact(t, w, e) { apply_held(t, e, |stack, _, t| usage::use_on_entity(stack, t)) });
}

/// Let the item in hand work on an entity, by a rule of [`usage`]. Only saddles and dyes change the entity itself.
fn apply_held(target: &mut Entity, e: &mut Entity, rule: impl FnOnce(&mut ItemStack, &mut dyn FnMut(StatId), UseTarget) -> Option<UseTarget>) {
    if !target.is_living() { return; }
    let before = match &target.kind {
        EntityKind::Pig(pig) => UseTarget::Pig { saddled: pig.saddled },
        EntityKind::Sheep(sheep) => UseTarget::Sheep { sheared: sheep.sheared, color: sheep.color },
        _ => UseTarget::Other,
    };
    let after = e.player_mut().use_held(|stack, count| rule(stack, count, before)).flatten();
    match (after, &mut target.kind) {
        (Some(UseTarget::Pig { saddled }), EntityKind::Pig(pig)) => pig.saddled = saddled,
        (Some(UseTarget::Sheep { color, .. }), EntityKind::Sheep(sheep)) => sheep.color = color,
        _ => {}
    }
}

// --- aiming ---

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target { Block(BlockHit), Entity(i32) }

/// What the crosshair is on. `partial` is the fraction of the current tick that has passed.
pub fn aim(e: &Entity, world: &World, partial: f32) -> Option<Target> {
    let k = partial as f64;
    let (eye, yaw, pitch) = if partial == 1.0 { (e.pos(), e.yaw, e.pitch) } else {
        let between = |a: f64, b: f64| a + (b - a) * k;
        (Vec3::new(between(e.prev_x, e.x), between(e.prev_y, e.y), between(e.prev_z, e.z)),
            e.prev_yaw + (e.yaw - e.prev_yaw) * partial, e.prev_pitch + (e.pitch - e.prev_pitch) * partial)
    };
    let look = living::look(yaw, pitch);
    let along = |far: f64| eye.add(look.x * far, look.y * far, look.z * far);
    let hit = trace_blocks(world, eye, along(BLOCK_REACH), false);
    let far = hit.map_or(BLOCK_REACH, |h| h.pos.distance(eye)).min(ENTITY_REACH);
    let end = along(far);

    let mut nearest: Option<(i32, f64)> = None;
    let area = e.aabb.stretch(look.x * far, look.y * far, look.z * far).expand(1.0, 1.0, 1.0);
    for id in world.entities_in_aabb(&area) {
        let Some(o) = world.entity(id).filter(|o| o.id != e.id && o.behavior().is_target(o)) else { continue };
        let margin = o.behavior().target_margin(o) as f64;
        let body = o.aabb.expand(margin, margin, margin);
        // A distance of 0 counts as "nothing found yet", as in Beta: a later entity can replace one we are inside of.
        let closer = |d: f64| nearest.is_none_or(|(_, best)| d < best || best == 0.0);
        if body.contains(eye) {
            nearest = Some((id, 0.0));
        } else if let Some((_, pos)) = body.ray_hit(eye, end) {
            let d = eye.distance(pos);
            if closer(d) { nearest = Some((id, d)); }
        }
    }
    nearest.map(|(id, _)| Target::Entity(id)).or(hit.map(Target::Block))
}

// --- clicking and digging ---

/// Paces the mouse buttons of the local player.
///
/// Per tick: [`Clicks::press`] or [`Clicks::release_miss`] as events arrive, then [`Clicks::tick`], then
/// [`Clicks::repeats`] for each held button, then [`dig`] or [`stop_digging`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clicks {
    now: i32,
    last: i32,
    /// Ticks left during which left clicks do nothing, after hitting thin air.
    miss: i32,
}

impl Clicks {
    /// As a game starts: the loading screen had the mouse until now.
    pub fn after_screen() -> Self { let mut clicks = Self::default(); clicks.pause(); clicks }
    pub fn next_tick(&mut self) { self.now += 1; }
    /// A screen took the mouse. Clicks count again after the button was up, and held buttons repeat only after a new press.
    pub fn pause(&mut self) { (self.miss, self.last) = (10_000, self.now + 10_000); }
    pub fn tick(&mut self) { if self.miss > 0 { self.miss -= 1; } }
    /// A button went down.
    pub fn press(&mut self) { self.last = self.now; }
    /// Does a held button click again? Every 5 ticks.
    pub fn repeats(&mut self) -> bool {
        let again = self.now - self.last >= 5;
        if again { self.last = self.now; }
        again
    }
    pub fn can_hit(&self) -> bool { self.miss <= 0 }
    /// The left button is up.
    pub fn release(&mut self) { self.miss = 0; }
}

/// One left click at whatever is under the crosshair.
pub fn left_click(e: &mut Entity, world: &mut World, clicks: &mut Clicks, target: Option<Target>) {
    if !clicks.can_hit() { return; }
    swing_arm(e);
    match target {
        None => clicks.miss = 10,
        Some(Target::Entity(id)) => attack(e, world, id),
        Some(Target::Block(hit)) => start_digging(e, world, (hit.x, hit.y, hit.z), hit.face),
    }
}

/// Progress on the block being broken.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Digging {
    pub at: Option<BlockAt>,
    /// The block breaks at 1.
    pub progress: f32, pub prev_progress: f32,
    ticks: i32,
    /// Ticks to wait after breaking a block.
    rest: i32,
}

impl Digging {
    /// A new tick begins.
    pub fn settle(&mut self) { self.prev_progress = self.progress; }
}

/// Share of a block's health one tick of digging takes off.
pub fn dig_strength(e: &Entity, world: &World, id: u8) -> f32 {
    let speed = crate::tools::effective_speed(&e.player().inventory, id, e.eyes_in_water(world), e.on_ground);
    crate::tools::dig_strength(&e.player().inventory, id, speed)
}

/// Digging starts: put out a fire on the clicked face, ring note blocks, and break what breaks at once.
pub fn start_digging(e: &mut Entity, world: &mut World, (x, y, z): BlockAt, face: u8) {
    let (dx, dy, dz) = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)][face as usize % 6];
    if world.block_id(x + dx, y + dy, z + dz) == FIRE {
        world.play_aux_except(e.id, crate::world::effects::FIRE_OUT, x + dx, y + dy, z + dz, 0);
        world.set_block_id_notify(x + dx, y + dy, z + dz, 0);
    }
    let id = world.block_id(x, y, z);
    if id == 0 { return; }
    if e.player().digging.progress == 0.0 { block::on_clicked(world, x, y, z, id, e); }
    if dig_strength(e, world, id) >= 1.0 { break_block(e, world, (x, y, z)); }
}

/// One tick of holding the button on a block.
pub fn dig(e: &mut Entity, world: &mut World, at: BlockAt) {
    let d = &mut e.player_mut().digging;
    d.prev_progress = d.progress;
    if d.rest > 0 { d.rest -= 1; return; }
    if d.at != Some(at) {
        *d = Digging { at: Some(at), ..Digging::default() };
        return;
    }
    let (x, y, z) = at;
    let id = world.block_id(x, y, z);
    if id == 0 { return; }
    let strength = dig_strength(e, world, id);
    let d = &mut e.player_mut().digging;
    d.progress += strength;
    if d.ticks % 4 == 0 {
        let (name, volume, pitch) = step_sound(id);
        world.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, name, (volume + 1.0) / 8.0, pitch * 0.5);
    }
    d.ticks += 1;
    if d.progress >= 1.0 {
        *d = Digging { at: Some(at), rest: 5, ..Digging::default() };
        break_block(e, world, at);
    }
}

pub fn stop_digging(e: &mut Entity) {
    let d = &mut e.player_mut().digging;
    (d.progress, d.rest) = (0.0, 0);
}

/// Break a block: remove it, wear the tool and drop what the tool can harvest.
pub fn break_block(e: &mut Entity, world: &mut World, (x, y, z): BlockAt) -> bool {
    let (id, meta) = (world.block_id(x, y, z), world.block_meta(x, y, z));
    world.play_aux(2001, x, y, z, id as i32 + meta as i32 * 256);
    let broken = world.set_block_id_notify(x, y, z, 0);
    if broken && id != 0 { block::on_broken(world, x, y, z, id, meta); }
    let p = e.player_mut();
    let harvests = crate::tools::can_harvest_block(&p.inventory, id);
    p.use_held(|stack, count| usage::hit_block(count, stack, id));
    if broken && harvests && !world.remote {
        e.player_mut().stats.blocks_mined.push((id, 1));
        block::harvest(world, x, y, z, id, meta, e);
    }
    broken
}

// --- sleeping ---

/// Answer to lying down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepResult { Ok, NotPossibleHere, NotPossibleNow, TooFarAway, OtherProblem }

/// Right click on a bed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BedUse {
    /// The click is used up; nothing else to do.
    Done,
    /// The bed is gone and blows up here with power 5 and fire (any world without a day).
    Explodes(Vec3),
}

/// Right click on either half of a bed: the whole of the bed block's `on_activated`.
pub fn use_bed(e: &mut Entity, world: &mut World, (mut x, y, mut z): BlockAt) -> BedUse {
    if world.remote { return BedUse::Done; }
    let mut meta = world.block_meta(x, y, z);
    if meta & 8 == 0 {
        let (dx, dz) = BED_DIRECTIONS[meta as usize & 3];
        (x, z) = (x + dx, z + dz);
        if world.block_id(x, y, z) != BED { return BedUse::Done; }
        meta = world.block_meta(x, y, z);
    }
    if e.player().dimension == -1 {
        world.set_block_id_notify(x, y, z, 0);
        let (dx, dz) = BED_DIRECTIONS[meta as usize & 3];
        (x, z) = (x + dx, z + dz);
        if world.block_id(x, y, z) == BED { world.set_block_id_notify(x, y, z, 0); }
        return BedUse::Explodes(Vec3::new((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64));
    }
    if meta & 4 != 0 {
        let is_sleeper = |o: &Entity| matches!(&o.kind, EntityKind::Player(p) if p.sleeping && p.bed == Some((x, y, z)));
        if is_sleeper(e) || world.entities.iter().any(is_sleeper) {
            say_to_player(world, "tile.bed.occupied");
            return BedUse::Done;
        }
        set_occupied(world, (x, y, z), false);
    }
    match lie_down(e, world, (x, y, z)) {
        SleepResult::Ok => set_occupied(world, (x, y, z), true),
        SleepResult::NotPossibleNow => say_to_player(world, "tile.bed.noSleep"),
        _ => {}
    }
    BedUse::Done
}

fn say_to_player(world: &mut World, key: &str) { world.events.push(Event::Chat { text: key.into() }); }

fn set_occupied(world: &mut World, (x, y, z): BlockAt, occupied: bool) {
    let meta = world.block_meta(x, y, z);
    world.set_meta_notify(x, y, z, if occupied { meta | 4 } else { meta & !4 });
}

/// Try to sleep in the bed whose head is at `bed`.
pub fn lie_down(e: &mut Entity, world: &mut World, bed: BlockAt) -> SleepResult {
    let (x, y, z) = bed;
    if !world.remote {
        if e.player().sleeping || !e.is_alive() { return SleepResult::OtherProblem; }
        if e.player().dimension == -1 { return SleepResult::NotPossibleHere; }
        if is_day(world) { return SleepResult::NotPossibleNow; }
        if (e.x - x as f64).abs() > 3.0 || (e.y - y as f64).abs() > 2.0 || (e.z - z as f64).abs() > 3.0 { return SleepResult::TooFarAway; }
    }
    e.set_size(0.2, 0.2);
    e.y_offset = 0.2;
    let (mut px, mut pz) = (0.5, 0.5);
    if world.is_loaded(x, y, z) {
        let direction = world.block_meta(x, y, z) & 3;
        match direction { 0 => pz = 0.9, 1 => px = 0.1, 2 => pz = 0.1, _ => px = 0.9 }
        e.player_mut().bed_shift = [(0.0, -1.8), (1.8, 0.0), (0.0, 1.8), (-1.8, 0.0)][direction as usize];
    }
    e.set_position((x as f32 + px) as f64, (y as f32 + 0.9375) as f64, (z as f32 + pz) as f64);
    (e.motion_x, e.motion_y, e.motion_z) = (0.0, 0.0, 0.0);
    let p = e.player_mut();
    (p.sleeping, p.sleep_timer, p.bed) = (true, 0, Some(bed));
    SleepResult::Ok
}

/// Get out of bed. `at_once` skips the slow clearing of the screen; `set_spawn` makes this bed the spawn point.
pub fn wake_up(e: &mut Entity, world: &mut World, at_once: bool, set_spawn: bool) {
    e.set_size(0.6, 1.8);
    e.y_offset = if e.living.puppet || e.is_served() { 0.0 } else { 1.62 };
    let bed = e.player().bed;
    if let Some((x, y, z)) = bed.filter(|&(x, y, z)| world.block_id(x, y, z) == BED) {
        set_occupied(world, (x, y, z), false);
        let (x, y, z) = beside_bed(world, (x, y, z), 0).unwrap_or((x, y + 1, z));
        e.set_position((x as f32 + 0.5) as f64, (y as f32 + e.y_offset + 0.1) as f64, (z as f32 + 0.5) as f64);
    }
    let p = e.player_mut();
    p.sleeping = false;
    p.sleep_timer = if at_once { 0 } else { FULL_SLEEP };
    if set_spawn { p.spawn = bed; }
}

/// Count the time in bed. Get up when the bed is gone or the sun is up.
fn lie_in_bed(e: &mut Entity, world: &mut World) {
    let p = e.player_mut();
    if p.sleeping {
        p.sleep_timer = (p.sleep_timer + 1).min(FULL_SLEEP);
        if world.remote { return; }
        let has_bed = p.bed.is_some_and(|(x, y, z)| world.block_id(x, y, z) == BED);
        if !has_bed { wake_up(e, world, true, false); } else if is_day(world) { wake_up(e, world, false, true); }
    } else if p.sleep_timer > 0 {
        p.sleep_timer += 1;
        if p.sleep_timer >= 110 { p.sleep_timer = 0; }
    }
}

/// A free place to stand next to a bed, given any half of it. Passes over the first `skip` places.
pub fn beside_bed(world: &World, (x, y, z): BlockAt, skip: usize) -> Option<BlockAt> {
    let (dx, dz) = BED_DIRECTIONS[world.block_meta(x, y, z) as usize & 3];
    (0..2).flat_map(|half| {
        let (cx, cz) = (x - dx * half, z - dz * half);
        (cx - 1..=cx + 1).flat_map(move |x| (cz - 1..=cz + 1).map(move |z| (x, z)))
    }).filter(|&(x, z)| is_normal_cube(world, x, y - 1, z) && world.is_air(x, y, z) && world.is_air(x, y + 1, z))
        .nth(skip).map(|(x, z)| (x, y, z))
}

/// The mob that crept up on a sleeper wakes it.
pub fn wake_ambushed(e: &mut Entity, world: &mut World) { wake_up(e, world, true, false); }

// --- respawning ---

/// A fresh body for a player who died. The chunks around the world spawn and the bed must be loaded.
/// Keeps the name and dimension. Stands at the bed, or at the world spawn when there is none or it is blocked.
pub fn respawn(world: &mut World, old: &Entity) -> Entity {
    let was = old.player();
    let bed = was.spawn;
    let beside = bed.and_then(|b| (world.block_id(b.0, b.1, b.2) == BED).then(|| beside_bed(world, b, 0)).flatten());
    if bed.is_some() && beside.is_none() { say_to_player(world, "tile.bed.notValid"); }

    let mut e = new_player(&was.name);
    // A server knows the player by number. Elsewhere the world picks a new one.
    e.id = if world.remote { old.id } else { 0 };
    let p = e.player_mut();
    // Keys held down count again once they are pressed anew.
    (p.local, p.dimension) = (was.local, was.dimension);
    p.stats = was.stats.clone();
    // The hand on the mouse outlives the body, and so does its picture.
    (p.digging, p.hand_dips) = (was.digging, was.hand_dips);
    let (x, y, z) = world.spawn;
    e.place(x as f64 + 0.5, (y + 1) as f64, z as f64 + 0.5, 0.0, 0.0);
    e.rise_clear(world);
    if let Some((x, y, z)) = beside {
        e.player_mut().spawn = bed;
        e.place((x as f32 + 0.5) as f64, (y as f32 + 0.1) as f64, (z as f32 + 0.5) as f64, 0.0, 0.0);
    }
    e.yaw = -180.0;
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;

    #[test]
    fn rounds_like_java() {
        assert_eq!([0.49999999999999994, 0.49999997f32 as f64, 0.5, 1.5, 2.4999999, -0.5, -0.6, 7.0].map(round), [0, 0, 1, 2, 2, 0, -1, 7]);
    }

    fn stone_floor() -> World {
        let mut world = World::new();
        for (cx, cz) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] {
            let mut chunk = Chunk::new(cx, cz);
            for i in 0..256 { for y in 0..60 { chunk.set_block_id(i & 15, y, i >> 4, 1).unwrap(); } }
            world.put_chunk(chunk);
        }
        world.spawn = (-8, 60, -8);
        world
    }

    #[test]
    fn respawns_beside_the_bed_and_at_the_world_spawn_once_it_is_gone() {
        let mut world = stone_floor();
        world.set_block_raw(5, 60, 5, BED, 0);
        world.set_block_raw(5, 60, 6, BED, 8);
        let mut old = new_player("Tester");
        old.id = 7;
        old.player_mut().spawn = Some((5, 60, 6));
        old.living.health = 0;

        let e = respawn(&mut world, &old);
        assert_eq!((e.id, e.living.health, e.player().spawn), (0, 20, Some((5, 60, 6))));
        // Beta puts the feet a tenth of a block up, in the first free cell around the head.
        assert_eq!((e.x, e.aabb.min_y as f32, e.z), (4.5, 60.1, 5.5));
        assert!(world.drain_events().iter().all(|e| !matches!(e, Event::Chat { .. })));

        world.set_block_raw(5, 60, 6, 0, 0);
        let e = respawn(&mut world, &old);
        assert_eq!((e.x, e.aabb.min_y, e.z, e.player().spawn), (-7.5, 61.0, -7.5, None));
        assert!(world.drain_events().contains(&Event::Chat { text: "tile.bed.notValid".into() }));
    }
}
