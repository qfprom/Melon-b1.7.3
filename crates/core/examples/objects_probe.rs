//! Our side of tools/test_objects_parity.py. Same commands and output as tools/oracle/src/ObjectsOracle.java.
use melon_core::entity::objects::{self, trig};
use melon_core::entity::{mobs, player, using, new_player, Attacker, unseeded, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::item::ItemStack;
use melon_core::math_helper;
use melon_core::java_random::JavaRandom;
use melon_core::tile_entity::TileEntity;
use melon_core::world::{Chunk, World};
use melon_core::Vec3d;
use std::io::{BufRead, Write};

fn d(v: f64) -> String { format!("\"{:x}\"", if v.is_nan() { 0x7ff8_0000_0000_0000 } else { v.to_bits() }) }
fn f(v: f32) -> String { format!("\"f{:x}\"", if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() }) }

struct Bench { name: String, world: World, refs: Vec<i32>, before: Vec<(Vec<u8>, Vec<u8>)>, out: String, list: bool, me: i32, turn: i64, origin: (i32, i32) }

impl Bench {
    fn index(&self, id: Option<i32>) -> i32 {
        id.and_then(|id| self.refs.iter().position(|r| *r == id)).map_or(-1, |i| i as i32)
    }

    fn kind(&self, e: &Entity) -> String {
        match &e.kind {
            EntityKind::Item(i) => format!("\"item\",{},{},{},{},{},{}", i.stack.id, i.stack.count, i.stack.damage, i.age, i.pickup_delay, i.health),
            EntityKind::Arrow(a) => format!("\"arrow\",{},{},{},{},{},{},{}", a.in_ground, a.ticks_in_ground, a.ticks_in_air, a.shake, a.tile.0, a.tile.1, a.tile.2),
            EntityKind::Snowball(t) => format!("\"snowball\",{}", t.ticks_in_air),
            EntityKind::Egg(t) => format!("\"egg\",{}", t.ticks_in_air),
            EntityKind::Fireball(b) => format!("\"fireball\",{},{},{},{}", d(b.accel_x), d(b.accel_y), d(b.accel_z), b.projectile.ticks_in_air),
            EntityKind::PrimedTnt(t) => format!("\"tnt\",{}", t.fuse),
            EntityKind::FallingSand(s) => format!("\"falling\",{},{}", s.block_id, s.fall_time),
            EntityKind::Boat(b) => format!("\"boat\",{},{},{}", b.damage, b.time_since_hit, b.rocking_direction),
            EntityKind::Minecart(c) => format!(
                "\"cart\",{},{},{},{},{},{},{}",
                c.cart_type, c.damage, c.time_since_hit, c.rocking_direction, c.fuel, d(c.push_x), d(c.push_z)
            ),
            EntityKind::Painting(p) => format!("\"painting\",\"{}\",{},{},{},{}", objects::ARTS[p.art].name, p.direction, p.x, p.y, p.z),
            EntityKind::FishingHook(h) => format!("\"hook\",{},{},{},{}", h.projectile.in_ground, h.projectile.ticks_in_air, h.ticks_catchable, self.index(h.hooked)),
            EntityKind::Player(_) => format!("\"player\",{}", e.living.health),
            k if k.is_mob() => format!("\"mob\",\"{}\",{}", k.save_name().unwrap(), e.living.health),
            k => format!("\"{k:?}\""),
        }
    }

    fn entity(&self, e: &Entity) -> String {
        format!(
            "[{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}]",
            self.kind(e), self.index(Some(e.id)), e.dead, d(e.x), d(e.y), d(e.z), d(e.motion_x), d(e.motion_y), d(e.motion_z),
            f(e.yaw), f(e.pitch), e.on_ground, e.collided_horizontally, e.fire, f(e.fall_distance), self.index(e.vehicle), self.index(e.rider)
        )
    }

    fn snapshot(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        (0..16).map(|i| {
            let c = self.world.get_chunk(self.origin.0 + i % 4 - 2, self.origin.1 + i / 4 - 2).unwrap();
            let meta = (0..32768).map(|j| c.data.get(j >> 11, j & 127, j >> 7 & 15)).collect();
            (c.blocks.to_vec(), meta)
        }).collect()
    }

    fn report(&mut self, tick: i32) {
        let mut ents: Vec<String> = self.world.entities.iter().map(|e| self.entity(e)).collect();
        let zero = d(0.0);
        ents.extend(self.world.bolts.iter().map(|b| format!(
            "[\"bolt\",{},{},\"{}\",{},false,{},{},{},{zero},{zero},{zero},{},{},false,false,0,{},-1,-1]",
            b.visible, b.flashes, b.shape, self.index(Some(b.id)), d(b.x), d(b.y), d(b.z), f(0.0), f(0.0), f(0.0)
        )));
        let (mut sounds, mut particles, mut hash) = (Vec::new(), 0, 0i64);
        let mut text = String::new();
        let mut mix = |v: i64| {
            hash = (hash ^ v).wrapping_mul(1099511628211);
            hash ^= ((hash as u64) >> 29) as i64;
        };
        for event in self.world.drain_events() {
            match event {
                Event::Sound { name, x, y, z, volume, pitch } => {
                    sounds.push(format!("[\"{name}\",{},{},{},{},{}]", d(x), d(y), d(z), f(volume), f(pitch)));
                }
                Event::Particle { name, x, y, z, vx, vy, vz } => {
                    particles += 1;
                    if self.list { text += &format!(",[\"{name}\",{},{},{},{},{},{}]", d(x), d(y), d(z), d(vx), d(vy), d(vz)); }
                    for c in name.chars() { mix(c as i64); }
                    for v in [x, y, z, vx, vy, vz] { mix(if v.is_nan() { 0x7ff8_0000_0000_0000 } else { v.to_bits() as i64 }); }
                }
                Event::Aux { except, kind, x, y, z, data } => sounds.push(format!("[\"aux\",{},{kind},{x},{y},{z},{data}]", except.is_some())),
                Event::Record { name, x, y, z } => sounds.push(format!("[\"record\",\"{}\",{x},{y},{z}]", name.unwrap_or("null"))),
                Event::Chat { text } => sounds.push(format!("[\"chat\",\"{text}\"]")),
                Event::PickedUp { id, by, count, .. } if by == self.me => sounds.push(format!("[\"picked up\",{},{count}]", self.index(Some(id)))),
                _ => {}
            }
        }
        let me = self.player_state();
        let now = self.snapshot();
        let mut blocks = Vec::new();
        for (i, (new, old)) in now.iter().zip(&self.before).enumerate() {
            for j in 0..32768 {
                if new.0[j] == old.0[j] && new.1[j] == old.1[j] { continue; }
                let (x, z) = ((self.origin.0 + i as i32 % 4 - 2) * 16 + (j as i32 >> 11), (self.origin.1 + i as i32 / 4 - 2) * 16 + (j as i32 >> 7 & 15));
                blocks.push(format!("[{x},{},{z},{},{}]", j & 127, new.0[j], new.1[j]));
            }
        }
        self.before = now;
        self.out += &format!(
            "{{\"case\":\"{}\",\"tick\":{tick},\"ents\":[{}],\"sounds\":[{}],\"particles\":[{particles},\"{hash:x}\"{text}],\"blocks\":[{}],\"me\":{me}}}\n",
            self.name, ents.join(","), sounds.join(","), blocks.join(",")
        );
    }

    /// What only the player who uses things has. Twin of `state` in tools/oracle/src/UsingOracle.java.
    fn player_state(&mut self) -> String {
        let me = self.me;
        let w = &mut self.world;
        let mut stores: Vec<String> = Vec::new();
        for ((x, y, z), t) in w.tile_entities.iter() {
            if let Some(s) = t.storage() { stores.push(format!("\"{x} {y} {z}{}\"", contents((0..s.len()).map(|n| s.get(n))))); }
            if let TileEntity::Jukebox { record } = t { stores.push(format!("\"{x} {y} {z} record {record}\"")); }
        }
        for e in &w.entities {
            let EntityKind::Minecart(c) = &e.kind else { continue };
            if c.cart_type != objects::CHEST_CART { continue; }
            let n = self.refs.iter().position(|r| *r == e.id).map_or(-1, |i| i as i32);
            stores.push(format!("\"cart {n}{}\"", contents(c.cargo.iter().copied())));
        }
        stores.sort();
        let randoms = (w.rand.seed_state(), w.item_rand.seed_state());
        let Some(e) = w.entities.iter_mut().chain(&mut w.departed).find(|e| e.id == me) else { return "null".into() };
        let mut stats = std::collections::BTreeMap::new();
        for (id, n) in e.player_mut().stats.take() { *stats.entry(id).or_insert(0) += n; }
        let p = e.player();
        let show = |s: &Option<ItemStack>| s.as_ref().map_or("0".into(), |s| format!("\"{}x{}:{}\"", s.id, s.count, s.damage));
        let slots: Vec<String> = p.inventory.slots.iter().chain(&p.inventory.armor).map(show).collect();
        let screen = match (&p.window, p.editing_sign) {
            (Some(w), _) => format!("window {}", w.slots.slot_count()),
            (_, Some((x, y, z))) => format!("sign {x} {y} {z}"),
            _ => "none".into(),
        };
        let stats: Vec<String> = stats.iter().map(|(id, n)| format!("\"{id}\":{n}")).collect();
        format!(
            "{{\"slots\":[{}],\"cursor\":{},\"held\":{},\"swing\":[{},{}],\"screen\":\"{screen}\",\"stats\":{{{}}},\"stores\":[{}],\
             \"world_random\":\"{:x}\",\"item_random\":\"{:x}\",\"own_random\":\"{:x}\",\"health\":{}}}",
            slots.join(","), show(&p.inventory.held), p.inventory.selected, p.swinging, p.swing_ticks, stats.join(","), stores.join(", "),
            randoms.0, randoms.1, e.rand.seed_state(), e.living.health
        )
    }

    /// Unseeded randomness starts anew before each block set, click and tick of these scenes. See `turn` in UsingOracle.java.
    fn next_turn(&mut self) {
        unseeded::reset(self.turn);
        self.turn += 1;
    }

    /// Commands for that player.
    fn use_things(&mut self, p: &[&str]) {
        let int = |i: usize| p[i].parse::<i32>().unwrap();
        let me = self.me;
        if !self.world.entity(me).is_some_and(|e| e.is_alive()) { return; }
        self.next_turn();
        let w = &mut self.world;
        let Some(e) = w.entity_mut(me) else { return };
        let q = e.player_mut();
        let busy = q.window.is_some() || q.editing_sign.is_some();
        let stack = |id: usize, n: i32, damage: usize| Some(ItemStack::new(int(id) as i16, n as i8, int(damage) as i16));
        match p[0] {
            "give" => q.inventory.slots[int(1) as usize] = stack(2, int(3), 4),
            "wear" => q.inventory.armor[int(1) as usize] = stack(2, 1, 3),
            "select" => q.inventory.selected = int(1) as usize,
            "look" => (e.yaw, e.pitch) = (p[1].parse().unwrap(), p[2].parse().unwrap()),
            "click" if !busy => {
                let target = player::aim(w.entity(me).unwrap(), w, 1.0);
                if p[1] == "r" { return using::right_click(w, me, target); }
                w.with_entity(me, |e, w| player::left_click(e, w, &mut Default::default(), target));
            }
            "drop" if !busy => { w.with_entity(me, player::throw_held_item); }
            "slot" => if q.window.as_ref().is_some_and(|w| int(1) < w.slots.slot_count() as i32) {
                w.with_entity(me, |e, w| using::click_window(w, e, int(1), int(2) as u8, p[3] == "1"));
            },
            "close" if busy => {
                q.editing_sign = None;
                w.with_entity(me, |e, w| using::close_window(w, e));
            }
            "click" | "drop" | "close" => {}
            c => panic!("unknown command {c}"),
        }
    }

    fn add(&mut self, e: Entity) { let id = self.world.spawn_entity(e); self.refs.push(id); }

    fn make(&mut self, p: &[&str]) {
        let a: Vec<f64> = p[1..].iter().map(|v| v.parse().unwrap()).collect();
        let (x, y, z) = (a[0], a[1], a[2]);
        let extra = &a[9..];
        let mut e = match p[0] {
            "item" => objects::dropped_item(x, y, z, ItemStack::new(extra[0] as i16, extra[1] as i8, extra[2] as i16)),
            "arrow" => objects::arrow(x, y, z),
            "snowball" => objects::thrown_snowball(x, y, z),
            "egg" => objects::thrown_egg(x, y, z),
            "fireball" => objects::fireball(x, y, z, Vec3d::new(extra[0], extra[1], extra[2])),
            "tnt" => {
                let mut e = objects::primed_tnt(x, y, z);
                if let EntityKind::PrimedTnt(t) = &mut e.kind { t.fuse = extra[0] as i32; }
                e
            }
            "falling" => objects::falling_block(x, y, z, extra[0] as u8),
            "boat" => objects::boat(x, y, z),
            "cart" => {
                let mut e = objects::minecart(x, y, z, extra[0] as i32);
                if let EntityKind::Minecart(c) = &mut e.kind { (c.fuel, c.push_x, c.push_z) = (extra[1] as i32, extra[2], extra[3]); }
                e
            }
            kind @ ("player" | "me") => {
                let mut e = new_player("Tester");
                e.player_mut().local = kind == "me";
                e.set_position(x, y, z);
                (e.prev_x, e.prev_y, e.prev_z) = (x, y, z);
                e
            }
            k => {
                let mut e = mobs::new_by_name(k.trim_start_matches("mob:")).unwrap_or_else(|| panic!("unknown entity {k}"));
                e.set_position(x, y, z);
                e
            }
        };
        (e.motion_x, e.motion_y, e.motion_z) = (a[3], a[4], a[5]);
        (e.yaw, e.pitch) = (a[6] as f32, a[7] as f32);
        (e.prev_yaw, e.prev_pitch) = (e.yaw, e.pitch);
        e.rand = JavaRandom::new(a[8] as i64);
        self.add(e);
        if p[0] == "me" { self.me = *self.refs.last().unwrap(); }
    }

    fn put(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        let c = self.world.get_or_create_chunk(x >> 4, z >> 4);
        let i = ((x & 15) << 11 | (z & 15) << 7 | y) as usize;
        c.blocks[i] = id;
        c.data.set((x & 15) as usize, y as usize, (z & 15) as usize, meta);
    }

    /// The world is 16 by 16 chunks of air around this one.
    fn place_chunks(&mut self, middle: (i32, i32)) {
        self.origin = middle;
        self.world.chunks.drain().for_each(drop);
        for x in -8..8 { for z in -8..8 { self.world.put_chunk(Chunk::new(middle.0 + x, middle.1 + z)); } }
    }

    fn run(&mut self, p: &[&str]) {
        let int = |i: usize| p[i].parse::<f64>().unwrap() as i32;
        let num = |i: usize| p[i].parse::<f64>().unwrap();
        let touching = p[0] == "touch";
        // Commands about entities that have left the world do nothing.
        let gone = |i: usize| self.world.entity(self.refs[p[i].parse::<usize>().unwrap()]).is_none_or(|e| e.dead);
        if p[0] == "shoot" && gone(2) { self.refs.push(-1); return; }
        if p[0] == "strike" && (gone(1) || gone(3)) || matches!(p[0], "moveto" | "motion" | "reel") && gone(1) { return; }
        match p[0] {
            "case" => {
                let seed: i64 = p[2].parse().unwrap();
                self.name = p[1].into();
                self.world = World::with_seed(seed);
                self.place_chunks((0, 0));
                self.world.rand = JavaRandom::new(seed);
                self.world.item_rand = JavaRandom::new(seed);
                (self.refs, self.me, self.turn) = (vec![], -1, seed);
                self.list = false;
                unseeded::reset(seed);
            }
            "origin" => self.place_chunks((int(1), int(2))),
            "fill" => {
                for x in int(1)..=int(4) { for y in int(2)..=int(5) { for z in int(3)..=int(6) {
                    self.put(x, y, z, int(7) as u8, int(8) as u8);
                } } }
            }
            "b" => self.put(int(1), int(2), int(3), int(4) as u8, int(5) as u8),
            "set" => { self.next_turn(); self.world.set_block_notify(int(1), int(2), int(3), int(4) as u8, int(5) as u8); }
            "ready" => {
                for x in -2..2 { for z in -2..2 { self.world.get_or_create_chunk(self.origin.0 + x, self.origin.1 + z).init_sky_light(); } }
                self.world.drain_events();
                self.before = self.snapshot();
            }
            "e" => self.make(&p[1..]),
            "hold" => {
                let id = self.refs[int(1) as usize];
                let stack = ItemStack::new(int(2) as i16, 1, 0);
                if let EntityKind::Player(q) = &mut self.world.entity_mut(id).unwrap().kind { q.inventory.set_selected(Some(stack)); }
            }
            "shoot" => {
                let by = self.world.entity(self.refs[int(2) as usize]).unwrap().clone();
                self.add(match p[1] {
                    "arrow" => objects::shoot_arrow(&by),
                    "snowball" => objects::shoot_snowball(&by),
                    "egg" => objects::shoot_egg(&by),
                    "hook" => objects::cast_hook(&by),
                    _ => objects::shoot_fireball(&by, Vec3d::new(num(3), num(4), num(5))),
                });
            }
            "ride" => {
                let vehicle = self.refs[int(2) as usize];
                self.world.with_entity(self.refs[int(1) as usize], |r, w| r.mount(w, Some(vehicle)));
            }
            "hit" => { self.world.with_entity(self.refs[int(1) as usize], |e, w| e.hurt(w, None, int(2))); }
            "strike" => {
                let by = self.world.entity(self.refs[int(3) as usize]).map(Attacker::of);
                self.world.with_entity(self.refs[int(1) as usize], |e, w| e.hurt(w, by.as_ref(), int(2)));
            }
            "remote" => self.world.remote = true,
            "moveto" => {
                self.world.with_entity(self.refs[int(1) as usize], |e, w| {
                    objects::move_from_server(e, w, num(2), num(3), num(4), num(5) as f32, num(6) as f32, int(7))
                });
            }
            "motion" => objects::motion_from_server(self.world.entity_mut(self.refs[int(1) as usize]).unwrap(), num(2), num(3), num(4)),
            "health" => {
                let (id, w) = (self.refs[int(1) as usize], &mut self.world);
                w.entities.iter_mut().chain(&mut w.departed).filter(|e| e.id == id).for_each(|e| e.living.health = int(2));
            }
            "push" => { self.world.with_entity(self.refs[int(1) as usize], |e, _| e.behavior().add_velocity(e, num(2), num(3), num(4))); }
            "touch" | "use" => {
                let (id, player) = (self.refs[int(1) as usize], self.refs[int(2) as usize]);
                self.world.with_entity(id, |e, w| w.with_entity(player, |p, w| {
                    if e.kind == EntityKind::None || p.kind == EntityKind::None { return; }
                    if touching { e.behavior().touched_by_player(e, w, p); } else { e.behavior().interact(e, w, p); }
                }));
            }
            "reel" => {
                let id = self.refs[int(1) as usize];
                let r = self.world.with_entity(id, objects::reel_in).unwrap();
                self.out += &format!("{{\"case\":\"{}\",\"reel\":{}}}\n", self.name, r.wear);
            }
            "painting" => {
                let e = objects::hang_painting(&self.world, int(1), int(2), int(3), int(4));
                let id = e.map_or(-1, |e| self.world.spawn_entity(e));
                self.refs.push(id);
                let text = self.world.entity(id).map_or("null".into(), |e| self.entity(e));
                self.out += &format!("{{\"case\":\"{}\",\"painting\":{text},\"ok\":{}}}\n", self.name, id >= 0);
            }
            "bolt" => {
                self.world.strike_lightning(num(1), num(2), num(3));
                self.refs.push(self.world.bolts.last().unwrap().id);
            }
            "boom" => { melon_core::explosion::explode(&mut self.world, None, num(1), num(2), num(3), num(4) as f32, num(5) != 0.0); }
            "run" => for t in 0..int(1) { if self.me >= 0 { self.next_turn(); } self.world.update_entities(); self.report(t); },
            "report" => self.report(-1),
            "peek" => {
                let seed = unseeded::new_random().seed_state() ^ 0x5DEECE66D;
                self.out += &format!("{{\"case\":\"{}\",\"seed\":{seed}}}\n", self.name);
            }
            "particles" => self.list = true,
            _ => self.use_things(p),
        }
    }
}

fn contents(slots: impl Iterator<Item = Option<ItemStack>>) -> String {
    slots.enumerate().filter_map(|(n, s)| s.map(|s| format!(" {n}={}x{}", s.id, s.count))).collect()
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("trig") {
        // `count` lines: atan2, sin and cos of random numbers, as raw bits.
        let mut r = JavaRandom::new(1);
        let mut out = String::new();
        for _ in 0..200_000 {
            let (y, x) = ((r.next_f64() - 0.5) * 4.0, (r.next_f64() - 0.5) * 4.0);
            let (s, c) = trig::sin_cos(((r.next_f32() - 0.5) * 720.0) as f64 * std::f64::consts::PI / 180.0);
            out += &format!("{:x} {:x} {:x}\n", math_helper::atan2(y, x).to_bits(), s.to_bits(), c.to_bits());
        }
        print!("{out}");
        return;
    }
    let mut bench = Bench { name: String::new(), world: World::new(), refs: vec![], before: vec![], out: String::new(), list: false, me: -1, turn: 0, origin: (0, 0) };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let p: Vec<&str> = line.split_whitespace().collect();
        if !p.is_empty() { bench.run(&p); }
    }
    std::io::stdout().write_all(bench.out.as_bytes()).unwrap();
}
