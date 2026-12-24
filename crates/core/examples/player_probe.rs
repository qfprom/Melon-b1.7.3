//! Rust side of tools/test_player_parity.py: reads the script of tools/player_cases.py on stdin, steps the
//! player and a plain living entity, and prints every field as raw bits. Twin of tools/oracle/src/PlayerOracle.java.
use melon_core::entity::player::*;
use melon_core::entity::{living, unseeded, with_entity, Attacker, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::item::ItemStack;
use melon_core::java_random::JavaRandom;
use melon_core::math_helper as math;
use melon_core::world::{Chunk, World};
use std::io::{BufRead, Write};

const RADIUS: i32 = 4;

struct Probe { world: World, gone: Vec<Entity>, known: Vec<i32>, out: String, quiet: bool }

fn main() {
    let mut p = Probe { world: World::new(), gone: vec![], known: vec![], out: String::new(), quiet: false };
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() { continue; }
        p.run(&words, &line);
        print!("{}", std::mem::take(&mut p.out));
    }
    std::io::stdout().flush().unwrap();
}

fn land() -> World {
    let mut w = World::new();
    for cx in -RADIUS..=RADIUS { for cz in -RADIUS..=RADIUS {
        let mut c = Chunk::new(cx, cz);
        for x in 0..16 { for z in 0..16 { for y in 0..60 { c.set_block_id(x, y, z, 1).unwrap(); } } }
        c.recalc_heightmap().unwrap();
        w.put_chunk(c);
    } }
    w
}

fn f(s: &str) -> f32 { d(s) as f32 }
fn d(s: &str) -> f64 { s.parse().unwrap() }
fn i(s: &str) -> i32 { s.parse().unwrap() }

macro_rules! put { ($s:expr, $($a:tt)*) => { $s.push_str(&format!($($a)*)) } }
fn doubles(s: &mut String, v: &[f64]) { for x in v { put!(s, " {:x}", x.to_bits()); } }
fn floats(s: &mut String, v: &[f32]) { for x in v { put!(s, " {:x}", x.to_bits()); } }
fn bits(s: &mut String, v: &[bool]) { s.push(' '); for &b in v { s.push(if b { '1' } else { '0' }); } }
fn cell(p: Option<BlockAt>) -> String { p.map_or("-".into(), |(x, y, z)| format!("{x},{y},{z}")) }

impl Probe {
    fn index(&self, id: Option<i32>) -> i32 { id.and_then(|id| self.known.iter().position(|&k| k == id)).map_or(-1, |n| n as i32) }
    fn with<R>(&mut self, n: usize, g: impl FnOnce(&mut Entity, &mut World) -> R) -> R {
        // The script may still touch an entity that has left the world.
        if let Some(e) = self.gone.iter_mut().find(|e| e.id == self.known[n]) { return g(e, &mut self.world); }
        with_entity(&mut self.world, self.known[n], g).expect("entity is taken")
    }
    /// The player is always the first entity of a case.
    fn me<R>(&mut self, g: impl FnOnce(&mut Entity, &mut World) -> R) -> R { self.with(0, g) }
    fn add(&mut self, mut e: Entity, at: &[&str]) {
        e.place(d(at[0]), d(at[1]), d(at[2]), f(at[3]), 0.0);
        let id = self.world.spawn_entity(e);
        self.known.push(id);
    }

    fn run(&mut self, w: &[&str], line: &str) {
        match w[0] {
            "case" => {
                put!(self.out, "{line}\n");
                self.world = land();
                let seed: i64 = w[2].parse().unwrap();
                unseeded::reset(seed);
                self.world.rand = JavaRandom::new(seed + 1);
                self.world.difficulty = i(w[3]) as _;
                self.world.sky_darkening = 0;
                (self.known, self.gone, self.quiet) = (vec![], vec![], false);
            }
            "fill" => {
                let v: Vec<i32> = w[1..].iter().map(|s| i(s)).collect();
                for x in v[0]..=v[3] { for y in v[1]..=v[4] { for z in v[2]..=v[5] { self.put(x, y, z, v[6], v[7]); } } }
            }
            "blocks" => for b in &w[1..] { let v: Vec<i32> = b.split(',').map(i).collect(); self.put(v[0], v[1], v[2], v[3], v[4]); },
            "dark" => self.world.sky_darkening = i(w[1]) as _,
            "player" => { let mut e = new_player(w.get(5).unwrap_or(&"Tester")); e.player_mut().local = true; self.add(e, &w[1..5]); }
            "mob" => self.add(Entity::new(EntityKind::Mob), &w[1..5]),
            "set" => for o in &w[2..] { let (k, v) = o.split_once('=').unwrap(); self.with(i(w[1]) as usize, |e, _| option(e, k, v)); },
            "slot" => {
                let stack = (i(w[2]) != 0).then(|| ItemStack::new(i(w[2]) as i16, i(w[3]) as i8, i(w[4]) as i16));
                let slot = i(w[1]) as usize;
                self.me(|e, _| { let inv = &mut e.player_mut().inventory; if slot >= 100 { inv.armor[slot - 100] = stack } else { inv.slots[slot] = stack } });
            }
            "select" => self.me(|e, _| e.player_mut().inventory.selected = i(w[1]) as usize),
            "keys" => {
                let on = |c| w.get(1).is_some_and(|k| k.contains(c));
                let keys = Controls { forward: on('f'), back: on('b'), left: on('l'), right: on('r'), jump: on('j'), sneak: on('s') };
                self.me(|e, _| e.player_mut().controls = keys);
            }
            "turn" => self.me(|e, _| e.turn(f(w[1]), f(w[2]))),
            "tick" => for _ in 0..i(w[1]) { self.tick(); },
            "quiet" => self.quiet = w[1] == "1",
            "hit" => {
                let by = attacker(w[2], d(w[3]), d(w[4]));
                let r = self.with(i(w[1]) as usize, |e, world| e.hurt(world, by.as_ref(), i(w[5])));
                put!(self.out, "hit {r}\n");
                self.dump();
            }
            "attack" => { let id = self.known[i(w[1]) as usize]; self.me(|e, world| attack(e, world, id)); put!(self.out, "attack\n"); self.dump(); }
            "mount" => { let id = (w[1] != "-1").then(|| self.known[i(w[1]) as usize]); self.me(|e, world| e.mount(world, id)); self.dump(); }
            "strength" => {
                let mut s = String::from("strength");
                self.me(|e, world| for id in 1..=96u8 {
                    floats(&mut s, &[dig_strength(e, world, id)]);
                    s.push(if melon_core::tools::can_harvest_block(&e.player().inventory, id) { '+' } else { '-' });
                });
                put!(self.out, "{s}\n");
            }
            "dig" => {
                let at = (i(w[1]), i(w[2]), i(w[3]));
                self.me(|e, world| start_digging(e, world, at, i(w[4]) as u8));
                let mut n = 0;
                while n < i(w[5]) && self.world.block_id(at.0, at.1, at.2) != 0 {
                    self.me(|e, world| dig(e, world, at));
                    n += 1;
                    if !self.quiet { let p = self.me(|e, _| e.player().digging.progress); put!(self.out, "dug {:x}\n", p.to_bits()); }
                }
                unseeded::reset(5);
                self.world.rand = JavaRandom::new(6);
                self.world.events.clear();
                put!(self.out, "broke {n} {}\n", self.world.block_id(at.0, at.1, at.2));
                self.dump();
            }
            "release" => self.me(|e, _| stop_digging(e)),
            "bed" => {
                let at = (i(w[1]), i(w[2]), i(w[3]));
                self.me(|e, world| use_bed(e, world, at));
                put!(self.out, "bed true\n");
                self.block(at);
                self.dump();
            }
            "block" => self.block((i(w[1]), i(w[2]), i(w[3]))),
            "slept" => { let r = everyone_slept(&self.world); put!(self.out, "slept {r}\n"); }
            "wakeall" => { wake_everyone(&mut self.world); self.dump(); }
            "beside" => {
                let r = beside_bed(&self.world, (i(w[1]), i(w[2]), i(w[3])), i(w[4]) as usize);
                put!(self.out, "beside {}\n", r.map_or("none".into(), |(x, y, z)| format!("{x} {y} {z}")));
            }
            "throw" => { self.me(throw_held_item); self.dump(); }
            "heal" => { self.with(i(w[1]) as usize, |e, _| living::heal(e, i(w[2]))); self.dump(); }
            "aim" => {
                // The player stays in the world: aiming only looks.
                let e = self.world.entity(self.known[0]).unwrap();
                match aim(e, &self.world, f(w[1])) {
                    None => put!(self.out, "aim none\n"),
                    Some(Target::Entity(id)) => put!(self.out, "aim entity {}\n", self.index(Some(id))),
                    Some(Target::Block(h)) => {
                        put!(self.out, "aim block {} {} {} {}", h.x, h.y, h.z, h.face);
                        doubles(&mut self.out, &[h.pos.x, h.pos.y, h.pos.z]);
                        self.out.push('\n');
                    }
                }
            }
            "inventory" => {
                let s = self.me(|e, _| {
                    let inv = &e.player().inventory;
                    inv.slots.iter().chain(&inv.armor).map(|s| s.as_ref().map_or(" -".into(), |s| format!(" {},{},{}", s.id, s.count, s.damage))).collect::<String>()
                });
                put!(self.out, "inventory{s}\n");
            }
            "stats" => {
                use Stat::*;
                let all = [TicksPlayed, Walked, Swum, Fallen, Climbed, Flown, Dived, ByMinecart, ByBoat, ByPig, Jumps, ItemsDropped, DamageDealt, DamageTaken, Deaths, MobKills, PlayerKills, LongRide, MonsterKill];
                let s: String = self.me(|e, _| all.iter().map(|&k| format!(" {}", e.player().stats.get(k))).collect());
                put!(self.out, "stats{s}\n");
            }
            "math" => self.math(i(w[1]), w[2].parse().unwrap()),
            other => panic!("unknown command {other}"),
        }
    }

    fn put(&mut self, x: i32, y: i32, z: i32, id: i32, meta: i32) {
        let c = self.world.get_or_create_chunk(x >> 4, z >> 4);
        c.set_block_id((x & 15) as usize, y as usize, (z & 15) as usize, id as u8).unwrap();
        c.set_block_meta((x & 15) as usize, y as usize, (z & 15) as usize, meta as u8).unwrap();
    }
    fn block(&mut self, (x, y, z): BlockAt) { let l = format!("block {} {}\n", self.world.block_id(x, y, z), self.world.block_meta(x, y, z)); self.out += &l; }

    fn tick(&mut self) {
        for id in self.world.entities.iter().map(|e| e.id).collect::<Vec<_>>() {
            let Some(e) = self.world.entity(id) else { continue };
            if e.vehicle.and_then(|v| self.world.entity(v)).is_some_and(|v| !v.dead && v.rider == Some(id)) { continue; }
            if !e.dead { update(&mut self.world, id); }
            if self.world.entity(id).unwrap().dead {
                let k = self.world.entities.iter().position(|e| e.id == id).unwrap();
                self.gone.push(self.world.entities.remove(k));
                let n = self.index(Some(id));
                put!(self.out, "gone {n}\n");
            }
        }
        self.dump();
    }

    fn dump(&mut self) {
        let fresh: Vec<Entity> = self.world.entities.iter().filter(|e| !self.known.contains(&e.id)).cloned().collect();
        for e in fresh {
            self.known.push(e.id);
            let EntityKind::Item(t) = &e.kind else { continue };
            put!(self.out, "item {} {} {} {}", t.stack.id, t.stack.count, t.stack.damage, t.pickup_delay);
            doubles(&mut self.out, &[e.x, e.y, e.z, e.motion_x, e.motion_y, e.motion_z]);
            floats(&mut self.out, &[e.yaw, t.hover_start]);
            self.out.push('\n');
        }
        self.world.entities.retain(|e| !matches!(e.kind, EntityKind::Item(_)));
        self.events();
        if self.quiet { return; }
        for n in 0..self.known.len() {
            let Some(e) = self.world.entity(self.known[n]) else { continue };
            let l = self.describe(n, e);
            self.out += &l;
        }
    }

    fn events(&mut self) {
        let mut s = String::new();
        for e in self.world.drain_events() {
            match e {
                // Played by the client itself in Beta, not by the world.
                Event::Sound { name, .. } if name.starts_with("portal.") => continue,
                Event::Sound { name, x, y, z, volume, pitch } => { put!(s, "sound {name}"); doubles(&mut s, &[x, y, z]); floats(&mut s, &[volume, pitch]); }
                Event::Particle { name, x, y, z, vx, vy, vz } => { put!(s, "particle {name}"); doubles(&mut s, &[x, y, z, vx, vy, vz]); }
                Event::Aux { kind, x, y, z, data, .. } => put!(s, "aux {kind} {x} {y} {z} {data}"),
                Event::Chat { text } => put!(s, "chat {text}"),
                _ => continue,
            }
            s.push('\n');
        }
        for e in &mut self.world.entities {
            if let EntityKind::Player(p) = &mut e.kind { if std::mem::take(&mut p.wants_travel) { s.push_str("travel\n"); } }
        }
        if !self.quiet { self.out += &s; }
    }

    fn describe(&self, n: usize, e: &Entity) -> String {
        let (mut t, l) = (format!("e {n} at"), &e.living);
        let s = &mut t;
        doubles(s, &[e.x, e.y, e.z]); s.push_str(" motion"); doubles(s, &[e.motion_x, e.motion_y, e.motion_z]);
        s.push_str(" view"); floats(s, &[e.yaw, e.pitch, e.prev_yaw, e.prev_pitch]);
        let b = &e.aabb;
        s.push_str(" box"); doubles(s, &[b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z]);
        s.push_str(" size"); floats(s, &[e.width, e.height, e.y_offset, e.y_slide]);
        s.push_str(" touch"); bits(s, &[e.on_ground, e.collided_horizontally, e.collided_vertically, e.in_web, e.in_water]);
        s.push_str(" fall"); floats(s, &[e.fall_distance, e.walked]); put!(s, " {}", e.next_step);
        put!(s, " fire {} air {} resist {} flags {}", e.fire, e.air, e.hurt_resist, e.flags);
        put!(s, " health {} {} {} hurt {} {}", l.health, l.prev_health, l.last_damage, l.hurt_time, l.max_hurt_time); floats(s, &[l.attacked_yaw]);
        put!(s, " dying {} {} idle {} {}", l.death_time, l.attack_time, l.idle_ticks, l.talk_timer);
        s.push_str(" wish"); floats(s, &[l.strafe, l.forward, l.turn]); bits(s, &[l.jumping]);
        s.push_str(" limbs");
        floats(s, &[l.prev_limb_speed, l.limb_speed, l.limb_swing, l.body_yaw, l.prev_body_yaw, l.prev_stride, l.stride, l.prev_swing, l.swing, l.prev_camera_pitch, l.camera_pitch]);
        put!(s, " look {} {} ride {}", self.index(l.look_target), l.look_ticks, self.index(e.vehicle));
        if let EntityKind::Player(p) = &e.kind {
            s.push_str(" bob"); floats(s, &[p.prev_bob, p.bob]);
            put!(s, " swing {} sleep {} {}", p.swing_ticks, p.sleeping as u8, p.sleep_timer); floats(s, &[p.bed_shift.0, p.bed_shift.1]);
            put!(s, " bed {} spawn {} portal", cell(p.bed), cell(p.spawn)); floats(s, &[p.portal_time, p.prev_portal_time]);
            put!(s, " {} armour {} {} cape", p.portal_cooldown, p.armor_remainder, p.inventory.armor_value());
            doubles(s, &p.prev_cape); doubles(s, &p.cape);
        }
        put!(s, " rng {:x}\n", e.rand.seed_state());
        t
    }

    fn math(&mut self, n: i32, seed: i64) {
        let mut r = JavaRandom::new(seed);
        for _ in 0..n {
            let a = (r.next_f32() - 0.5) * 5000.0;
            let mut wide = || { let v = r.next_f64() - 0.5; v * 10f64.powi(r.next_i32_bound(8) - 3) };
            let (x, y) = (wide(), wide());
            let mut s = String::from("math");
            floats(&mut s, &[math::sin(a), math::cos(a), math::sqrt_d(x), math::sqrt_f(x.abs() as f32)]);
            doubles(&mut s, &[math::atan2(y, x), math::atan(x), math::abs_max(x, y)]);
            put!(s, " {} {}\n", math::floor_d(x), math::floor_f(x as f32));
            self.out += &s;
        }
    }
}

/// The world's tick of one entity and whoever rides it.
fn update(world: &mut World, id: i32) {
    let rider = with_entity(world, id, |e, w| {
        (e.prev_x, e.prev_y, e.prev_z, e.prev_yaw, e.prev_pitch) = (e.x, e.y, e.z, e.yaw, e.pitch);
        if e.vehicle.is_some() { e.tick_ridden(w) } else { e.tick(w) }
        e.rider
    }).flatten();
    let Some(rider) = rider else { return };
    if world.entity(rider).is_some_and(|r| !r.dead && r.vehicle == Some(id)) { return update(world, rider); }
    if let Some(r) = world.entity_mut(rider) { r.vehicle = None; }
    if let Some(e) = world.entity_mut(id) { e.rider = None; }
}

fn attacker(kind: &str, x: f64, z: f64) -> Option<Attacker> {
    let mut a = Attacker::of(&match kind {
        "none" => return None,
        "monster" => Entity::new(EntityKind::Zombie),
        "mob" => Entity::new(EntityKind::Mob),
        "arrow" | "arrowof" => Entity::new(EntityKind::Arrow(Default::default())),
        "player" => new_player("Other"),
        _ => panic!("{kind}"),
    });
    if kind == "arrowof" { a.owner = Some(Box::new(Attacker::of(&Entity::new(EntityKind::Mob)))); }
    (a.x, a.z) = (x, z);
    Some(a)
}

fn option(e: &mut Entity, k: &str, v: &str) {
    match k {
        "health" => e.living.health = i(v),
        "fire" => e.fire = i(v),
        "air" => e.air = i(v),
        "fall" => e.fall_distance = f(v),
        "ground" => e.on_ground = v == "1",
        "mx" => e.motion_x = d(v),
        "my" => e.motion_y = d(v),
        "mz" => e.motion_z = d(v),
        "yaw" => e.yaw = f(v),
        "pitch" => e.pitch = f(v),
        "resist" => e.hurt_resist = i(v),
        "immune" => e.fire_immune = v == "1",
        "slides" => e.slides = v == "1",
        "ticks" => e.ticks_existed = i(v),
        "dimension" => e.player_mut().dimension = i(v),
        "seed" => e.rand = JavaRandom::new(v.parse().unwrap()),
        _ => panic!("{k}"),
    }
}
