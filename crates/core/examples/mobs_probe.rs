//! Rust side of the mob harness. Reads the script made by tools/mobs_cases.py on stdin and prints what the oracle
//! (tools/oracle/src/MobsOracle.java) prints for the same script. Compared by tools/test_mobs_parity.py.

use melon_core::entity::mobs::{new_by_name, saved, set_slime_size};
use melon_core::entity::pathfinding::{self, Path};
use melon_core::entity::spawner::{self, ambush_sleepers, spawn_tick, MobSpawner};
use melon_core::entity::{env, new_player, unseeded, with_entity, Attacker, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::game::{Nether, Overworld};
use melon_core::java_random::JavaRandom;
use melon_core::lighting::{block_emission, opacity};
use melon_core::math_helper;
use melon_core::nbt::{Compound, NbtTag};
use melon_core::save::EntityRecord;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::Arc;
use std::io::{BufRead, Write as _};

#[derive(Default)]
struct Probe {
    world: World,
    known: Vec<i32>,
    out: String,
    quiet: bool,
    ticks: i64,
    radius: i32,
}

fn main() {
    let mut p = Probe::default();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() || words[0].starts_with('#') { continue; }
        p.run(&words, line.trim());
        std::io::stdout().write_all(p.out.as_bytes()).unwrap();
        p.out.clear();
    }
}

// Java prints every NaN as the same bits.
fn hx(v: f64) -> String { format!("{:x}", if v.is_nan() { 0x7ff8 << 48 } else { v.to_bits() }) }
fn hf(v: f32) -> String { format!("{:x}", if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() }) }
fn rng(r: &JavaRandom) -> String { format!("{:x}", r.seed_state()) }
fn int(s: &str) -> i32 { s.parse().unwrap_or_else(|_| panic!("number: {s}")) }
fn num(s: &str) -> f64 { s.parse().unwrap_or_else(|_| panic!("number: {s}")) }

impl Probe {
    fn run(&mut self, p: &[&str], line: &str) {
        if self.absent(p) { return writeln!(self.out, "absent").unwrap(); }
        match p[0] {
            "case" => {
                writeln!(self.out, "{line}").unwrap();
                self.known.clear();
                (self.quiet, self.ticks) = (false, 0);
            }
            "world" => self.new_world(p),
            "fill" => {
                let v: Vec<i32> = p[1..].iter().map(|s| int(s)).collect();
                for x in v[0]..=v[3] { for y in v[1]..=v[4] { for z in v[2]..=v[5] { self.put(x, y, z, v[6] as u8, v[7] as u8); } } }
            }
            "go" => {
                // A second word: the program goes on from the world before, with what it remembers.
                if p.len() < 3 { spawner::reset_shared_state(); }
                self.light();
                self.world.refresh_sky_darkening();
                self.world.events.clear();
                let seed: i64 = p[1].parse().unwrap();
                unseeded::reset(seed);
                self.world.rand = JavaRandom::new(seed + 1);
            }
            "player" => {
                let mut e = new_player(p.get(4).unwrap_or(&"Player"));
                e.living.health = 1_000_000;
                e.place(num(p[1]), num(p[2]), num(p[3]), 0.0, 0.0);
                self.world.spawn_entity(e);
            }
            "mob" => {
                let mut e = new_by_name(p[1]).expect("mob");
                for kv in &p[6..] { option(&mut e, kv); }
                e.place(num(p[2]), num(p[3]), num(p[4]), num(p[5]) as f32, 0.0);
                self.world.spawn_entity(e);
            }
            "opt" => { let id = self.ent(p[1]); option(self.world.entity_mut(id).unwrap(), p[2]); }
            "tick" => for _ in 0..int(p[1]) { self.tick(); },
            "storm" => {
                let w = &mut self.world.weather;
                (w.rain_strength, w.prev_rain_strength, w.thunder_strength, w.prev_thunder_strength) = (1.0, 1.0, 1.0, 1.0);
            }
            "quiet" => self.quiet = p[1] == "1",
            "state" => self.dump(false),
            "hit" => {
                let by = (p[3] != "-1").then(|| self.ent(p[3])).map(|id| Attacker::of(self.world.entity(id).unwrap()));
                let id = self.ent(p[1]);
                let r = with_entity(&mut self.world, id, |e, w| e.hurt(w, by.as_ref(), int(p[2])));
                writeln!(self.out, "hit {}", r.map_or("gone".into(), |r| r.to_string())).unwrap();
                self.flush();
            }
            "use" => self.use_item(p),
            "ride" => {
                let (rider, on) = (self.ent(p[1]), (p[2] != "-1").then(|| self.ent(p[2])));
                with_entity(&mut self.world, rider, |e, w| e.mount(w, on));
            }
            "move" => {
                let id = self.ent(p[1]);
                let e = self.world.entity_mut(id).unwrap();
                e.place(num(p[2]), num(p[3]), num(p[4]), e.yaw, e.pitch);
            }
            "remote" => {
                self.world.remote = true;
                for e in &mut self.world.entities { e.living.puppet = e.kind.is_mob(); }
            }
            "status" => {
                let id = self.ent(p[1]);
                with_entity(&mut self.world, id, |e, w| e.behavior().on_status(e, w, int(p[2]) as i8));
                self.dump(false);
                self.flush();
            }
            "bolt" => {
                unseeded::new_random(); // the bolt's own source
                let id = self.ent(p[1]);
                with_entity(&mut self.world, id, |e, w| e.behavior().struck_by_lightning(e, w));
                self.flush();
            }
            "path" => {
                let e = self.world.entity(self.ent_ref(p[1])).unwrap();
                let r = pathfinding::to_block(&self.world, e, int(p[2]), int(p[3]), int(p[4]), num(p[5]) as f32);
                self.path(r);
            }
            "pathto" => {
                let (a, b) = (self.world.entity(self.ent_ref(p[1])).unwrap(), self.world.entity(self.ent_ref(p[2])).unwrap());
                let r = pathfinding::to_entity(&self.world, a, b, num(p[3]) as f32);
                self.path(r);
            }
            "canspawn" => {
                // The mob stays in the world while it asks, so it can be in its own way.
                let id = self.ent(p[1]);
                let mut e = self.world.entity(id).unwrap().clone();
                let ok = e.behavior().can_spawn(&mut e, &mut self.world);
                let s = format!("canspawn {ok} {}", rng(&e.rand));
                *self.world.entity_mut(id).unwrap() = e;
                writeln!(self.out, "{s}").unwrap();
            }
            "math" => {
                let mut r = JavaRandom::new(p[1].parse().unwrap());
                let (mut angles, mut logs) = (0i64, 0i64);
                let fold = |sum: i64, v: f64| sum.wrapping_mul(31).wrapping_add(v.to_bits() as i64);
                for k in 0..int(p[2]) {
                    let y = (r.next_f64() - 0.5) * (1 << r.next_i32_bound(30)) as f64;
                    let x = (r.next_f64() - 0.5) * (1 << r.next_i32_bound(30)) as f64;
                    let u = 1.0 - r.next_f64();
                    angles = fold(angles, math_helper::atan2(y, x));
                    logs = fold(logs, math_helper::ln(if k % 3 == 0 { 1.0 - u * 1e-6 } else { u }));
                }
                writeln!(self.out, "math {angles:x} {logs:x}").unwrap();
            }
            "spawn" => for _ in 0..int(p[3]) {
                self.world.refresh_sky_darkening();
                let n = spawn_tick(&mut self.world, p[1] == "1", p[2] == "1");
                writeln!(self.out, "spawned {n} {}", rng(&self.world.rand)).unwrap();
                self.dump(true);
                self.world.events.clear();
            },
            "ambush" => {
                let r = !ambush_sleepers(&mut self.world).is_empty();
                writeln!(self.out, "ambush {r} {}", rng(&self.world.rand)).unwrap();
                self.dump(true);
                self.flush();
            }
            "visit" => {
                let mut empty = World::with_seed(0);
                for at in p[1..].chunks(2) {
                    let mut e = new_player("p");
                    e.place(num(at[0]), 64.0, num(at[1]), 0.0, 0.0);
                    empty.spawn_entity(e);
                }
                spawn_tick(&mut empty, true, true);
                self.run(&["order"], "order");
            }
            "order" => {
                let all: String = spawner::last_chunks().iter().map(|(x, z)| format!(" {x},{z}")).collect();
                writeln!(self.out, "order{all}").unwrap();
            }
            "clear" => self.world.entities.retain(|e| e.is_player()),
            "spawner" => {
                let block = MobSpawner { mob: p[4].into(), delay: int(p[5]), ..Default::default() };
                self.world.set_tile_entity(int(p[1]), int(p[2]), int(p[3]), TileEntity::MobSpawner(block));
            }
            "save" => {
                let record = saved::to_record(self.world.entity(self.ent_ref(p[1])).unwrap()).unwrap();
                writeln!(self.out, "save true {}", compound(&record.to_nbt())).unwrap();
            }
            "reload" => {
                let record = saved::to_record(self.world.entity(self.ent_ref(p[1])).unwrap()).unwrap();
                let read = EntityRecord::from_nbt(&record.to_nbt()).unwrap().unwrap();
                self.world.spawn_entity(saved::from_record(&read).unwrap());
            }
            other => panic!("unknown command {other}"),
        }
    }

    fn new_world(&mut self, p: &[&str]) {
        self.known.clear();
        self.radius = int(p[4]);
        self.world = World::with_seed(p[1].parse().unwrap());
        self.world.time = p[2].parse().unwrap();
        self.world.difficulty = int(p[3]) as u8;
        self.world.spawn = (0, 64, 0);
        self.world.generator = Some(Arc::new(Overworld::new(self.world.seed))); // only for its biomes
        if p[6] == "1" {
            self.world.set_dimension(-1);
            self.world.generator = Some(Arc::new(Nether::new(self.world.seed)));
        }
        let height = int(p[5]);
        let r = self.radius;
        for cx in -r..=r { for cz in -r..=r { self.world.get_or_create_chunk(cx, cz); } }
        for x in -r * 16..(r + 1) * 16 { for z in -r * 16..(r + 1) * 16 { for y in 0..height {
            let id = if y == 0 { 7 } else if y < height - 4 { 1 } else if y < height - 1 { 3 } else { 2 };
            self.put(x, y, z, id, 0);
        }}}
    }

    /// Set a block while the world is being built, without any rule reacting to it.
    fn put(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        let c = self.world.get_or_create_chunk(x >> 4, z >> 4);
        let (x, y, z) = ((x & 15) as usize, y as usize, (z & 15) as usize);
        c.set_block_id(x, y, z, id).unwrap();
        c.set_block_meta(x, y, z, meta).unwrap();
    }

    /// Settle all light by flooding. The harness only needs the end state, not how the game gets there.
    fn light(&mut self) {
        for c in self.world.chunks.values_mut() { c.rebuild_heights(); }
        let lo = -self.radius * 16;
        let side = (self.radius * 2 + 1) * 16;
        let at = |x: i32, y: i32, z: i32| ((x * side + z) * 128 + y) as usize;
        let mut ids = vec![0u8; (side * side * 128) as usize];
        for x in 0..side { for z in 0..side { for y in 0..128 { ids[at(x, y, z)] = self.world.block_id(x + lo, y, z + lo); } } }
        for sky in if self.world.has_sky() { &[true, false][..] } else { &[false] }.iter().copied() {
            let mut level = vec![0u8; ids.len()];
            let mut queue = VecDeque::new();
            for x in 0..side { for z in 0..side {
                let mut open = sky;
                for y in (0..128).rev() {
                    let id = ids[at(x, y, z)];
                    open &= opacity(id) == 0;
                    let v = if open { 15 } else if sky { 0 } else { block_emission(id) };
                    if v > 0 { level[at(x, y, z)] = v; queue.push_back((x, y, z)); }
                }
            }}
            while let Some((x, y, z)) = queue.pop_front() {
                let v = level[at(x, y, z)];
                for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                    let (a, b, c) = (x + dx, y + dy, z + dz);
                    if !(0..side).contains(&a) || !(0..128).contains(&b) || !(0..side).contains(&c) { continue; }
                    let n = v.saturating_sub(opacity(ids[at(a, b, c)]).max(1));
                    if n > level[at(a, b, c)] { level[at(a, b, c)] = n; queue.push_back((a, b, c)); }
                }
            }
            for x in 0..side { for z in 0..side { for y in 0..128 {
                let v = level[at(x, y, z)];
                let (wx, wz) = (x + lo, z + lo);
                let c = self.world.get_or_create_chunk(wx >> 4, wz >> 4);
                let (lx, ly, lz) = ((wx & 15) as usize, y as usize, (wz & 15) as usize);
                if sky { c.set_sky_light(lx, ly, lz, v).unwrap() } else { c.set_block_light(lx, ly, lz, v).unwrap() }
            }}}
        }
    }

    /// Does a command name an entity that has left the world? The game never acts on one.
    fn absent(&mut self, p: &[&str]) -> bool {
        let names: &[usize] = match p[0] { "hit" => &[1, 3], "ride" => &[1, 2], "use" | "move" | "bolt" => &[1], _ => &[] };
        names.iter().any(|&k| p[k] != "-1" && { let id = self.ent(p[k]); self.world.entities.iter().all(|e| e.id != id) })
    }

    fn use_item(&mut self, p: &[&str]) {
        let (player, mob) = (self.world.entities.iter().rfind(|e| e.is_player()).unwrap().id, self.ent(p[1]));
        let (item, count, damage) = (int(p[2]), int(p[3]), int(p[4]));
        let s = with_entity(&mut self.world, player, |pl, w| {
            let EntityKind::Player(d) = &mut pl.kind else { unreachable!() };
            d.inventory.set_selected((item != 0).then(|| env::stack(item, count, damage)));
            let r = with_entity(w, mob, |m, w| m.behavior().interact(m, w, pl)).unwrap();
            let EntityKind::Player(d) = &pl.kind else { unreachable!() };
            let left = d.held().map_or("none".into(), |s| format!("{} {} {}", s.id, s.count, s.damage));
            format!("use {r} {left}")
        }).unwrap();
        writeln!(self.out, "{s}").unwrap();
        self.flush();
    }

    fn tick(&mut self) {
        self.world.refresh_sky_darkening();
        self.world.update_entities();
        self.world.time += 1;
        self.ticks += 1;
        self.dump(false);
        self.flush();
    }

    fn index(&mut self) { for e in &self.world.entities { if !self.known.contains(&e.id) { self.known.push(e.id); } } }
    fn ent(&mut self, s: &str) -> i32 { self.index(); self.known[int(s) as usize] }
    fn ent_ref(&self, s: &str) -> i32 {
        let mut all = self.known.clone();
        for e in &self.world.entities { if !all.contains(&e.id) { all.push(e.id); } }
        all[int(s) as usize]
    }
    fn idx(&self, id: Option<i32>) -> i32 { id.and_then(|id| self.known.iter().position(|k| *k == id)).map_or(-1, |i| i as i32) }

    fn flush(&mut self) {
        for ev in std::mem::take(&mut self.world.events) {
            if self.quiet { continue; }
            match ev {
                Event::Sound { name, x, y, z, volume, pitch } => writeln!(self.out, "S {name} {} {} {} {} {}", hx(x), hx(y), hx(z), hf(volume), hf(pitch)).unwrap(),
                Event::Particle { name, x, y, z, vx, vy, vz } => writeln!(self.out, "P {name} {} {} {} {} {} {}", hx(x), hx(y), hx(z), hx(vx), hx(vy), hx(vz)).unwrap(),
                _ => {}
            }
        }
    }

    fn path(&mut self, p: Option<Path>) {
        let Some(p) = p else { self.out += "path none\n"; return };
        self.out += "path";
        for (x, y, z) in p.points { write!(self.out, " {x},{y},{z}").unwrap(); }
        self.out.push('\n');
    }

    fn dump(&mut self, only_new: bool) {
        let before = self.known.len();
        self.index();
        writeln!(self.out, "t {} {} {}", self.ticks, rng(&self.world.rand), self.world.entities.len()).unwrap();
        for k in 0..self.known.len() {
            let Some(e) = self.world.entity(self.known[k]) else { continue };
            if (only_new || !e.is_living()) && k < before { continue; }
            let line = self.describe(k, e);
            writeln!(self.out, "{line}").unwrap();
        }
    }

    fn describe(&self, k: usize, e: &Entity) -> String {
        let l = &e.living;
        let bit = |b: bool| b as i32;
        let name = match &e.kind { EntityKind::Player(_) => "Player", EntityKind::Fireball(_) => "Fireball", k => k.save_name().unwrap_or("?") };
        let mut s = format!("e {k} {name}");
        for v in [e.x, e.y, e.z, e.motion_x, e.motion_y, e.motion_z] { write!(s, " {}", hx(v)).unwrap(); }
        write!(s, " {} {} hp={} fire={} air={} fall={} gnd={} wet={} ride={}", hf(e.yaw), hf(e.pitch), if e.is_living() { l.health } else { 0 },
            e.fire, e.air, hf(e.fall_distance), bit(e.on_ground), bit(e.in_water), self.idx(e.vehicle)).unwrap();
        if e.kind.is_mob() {
            write!(s, " hurt={}/{} die={} atk={} age={} body={} in={},{},{} jump={} look={} w={},{}", e.hurt_resist, l.hurt_time, l.death_time, l.attack_time,
                l.idle_ticks, hf(l.body_yaw), hf(l.strafe), hf(l.forward), hf(l.turn), bit(l.jumping), self.idx(l.look_target), hf(e.width), hf(e.height)).unwrap();
            write!(s, " hand={}", e.behavior().held_item(e).map_or("-".into(), |i| format!("{},{},{}", i.id, i.count, i.damage))).unwrap();
            if !matches!(e.kind, EntityKind::Slime(_) | EntityKind::Ghast(_)) {
                write!(s, " tgt={} path=", self.idx(l.target)).unwrap();
                match &l.path { None => s.push('-'), Some(p) => write!(s, "{}/{}", p.next, p.points.len()).unwrap() }
            }
        }
        match &e.kind {
            EntityKind::Creeper(c) => write!(s, " fuse={} swell={} pow={}", c.fuse, c.state, bit(c.powered)),
            EntityKind::Slime(c) => write!(s, " size={} squish={} wait={}", c.size, hf(c.squish), c.jump_delay),
            EntityKind::PigZombie(c) => write!(s, " anger={} snd={}", c.anger, c.sound_delay),
            EntityKind::Pig(c) => write!(s, " saddle={}", bit(c.saddled)),
            EntityKind::Sheep(c) => write!(s, " color={} shorn={}", c.color, bit(c.sheared)),
            EntityKind::Chicken(c) => write!(s, " egg={} wing={},{},{}", c.egg_timer, hf(c.wing), hf(c.wing_target), hf(c.wing_speed)),
            EntityKind::Ghast(c) => write!(s, " way={},{},{} charge={} cd={}", hx(c.way_x), hx(c.way_y), hx(c.way_z), c.attack_counter, c.course_cooldown),
            EntityKind::Squid(c) => write!(s, " swim={},{},{},{}", hf(c.phase), hf(c.tentacle), hf(c.pitch), hf(c.roll)),
            EntityKind::Wolf(c) => write!(s, " tame={} sit={} angry={} owner={} shake={} beg={}", bit(c.tamed), bit(c.sitting), bit(c.angry),
                if c.owner.is_empty() { "-" } else { &c.owner }, hf(c.shake), hf(c.beg)),
            EntityKind::Item(i) => write!(s, " item={},{},{} delay={}", i.stack.id, i.stack.count, i.stack.damage, i.pickup_delay),
            _ => Ok(()),
        }.unwrap();
        write!(s, " rng={}", rng(&e.rand)).unwrap();
        s
    }
}

fn tag(t: &NbtTag) -> String {
    match t {
        NbtTag::Byte(v) => format!("{v}b"),
        NbtTag::Short(v) => format!("{v}s"),
        NbtTag::Int(v) => format!("{v}i"),
        NbtTag::String(v) => format!("\"{v}\""),
        NbtTag::Float(v) => hf(*v) + "f",
        NbtTag::Double(v) => hx(*v) + "d",
        NbtTag::List { items, .. } => format!("[{}]", items.iter().map(tag).collect::<Vec<_>>().join(",")),
        other => format!("{other:?}"),
    }
}

fn compound(c: &Compound) -> String {
    let mut fields: Vec<String> = c.iter().map(|(k, v)| format!("{k}:{}", tag(v))).collect();
    fields.sort();
    format!("{{{}}}", fields.join(","))
}

fn option(e: &mut Entity, kv: &str) {
    let (key, v) = kv.split_once('=').unwrap();
    let on = v == "1";
    match (key, &mut e.kind) {
        ("size", _) => set_slime_size(e, int(v)),
        ("saddle", EntityKind::Pig(p)) => p.saddled = on,
        ("powered", EntityKind::Creeper(c)) => c.powered = on,
        ("color", EntityKind::Sheep(s)) => s.color = int(v) as u8,
        ("tame", EntityKind::Wolf(w)) => (w.tamed, w.owner) = (true, v.into()),
        ("sit", EntityKind::Wolf(w)) => w.sitting = on,
        ("angry", EntityKind::Wolf(w)) => w.angry = on,
        ("egg", EntityKind::Chicken(c)) => c.egg_timer = int(v),
        ("health", _) => e.living.health = int(v),
        ("fire", _) => e.fire = int(v),
        ("age", _) => e.living.idle_ticks = int(v),
        ("seed", _) => e.rand = JavaRandom::new(v.parse().unwrap()),
        ("ground", _) => e.on_ground = on,
        _ => panic!("option {kv}"),
    }
}
