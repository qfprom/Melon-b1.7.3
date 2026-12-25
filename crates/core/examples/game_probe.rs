//! Rust side of tools/test_game_parity.py: plays the scripts of tools/game_cases.py in a real [`Game`] and prints
//! the state after every tick. Twin of tools/oracle/game/GameOracle.java. crates/client/examples/live_probe.rs uses
//! the same code to change and print a game that the client runs.
use melon_core::block::{set_fancy_leaves, glue::seed_block_rand, Screen};
use melon_core::dimension::Dimension;
use melon_core::entity::{mobs, unseeded, using, with_entity, Entity, EntityKind};
use melon_core::game::{unsaved_terrain, Game};
use melon_core::input::{Action, Button, MoveKey, WindowAction};
use melon_core::item::ItemStack;
use melon_core::java_random::JavaRandom;
use melon_core::stats::Stats;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::path::{Path, PathBuf};

pub struct Probe {
    pub game: Option<Game>, pub seed: i64, pub count: i64, from: i64, to: i64, snapshots: i32, stats: Stats, item_rand: JavaRandom,
    difficulty: Option<u8>, pub hands: bool,
    /// Dead since before the last tick, which is when the screen for respawning opens.
    death_screen: bool,
    /// Print how many mobs of each kind there are after every tick.
    kinds: bool,
    /// Do not print a new game before the client is in it.
    pub quiet: bool,
}

/// Where `saved` worlds go.
fn saves() -> PathBuf { std::env::var_os("MELON_SAVES").expect("MELON_SAVES").into() }

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let goal = to.join(path.file_name().unwrap());
        if path.is_dir() { copy(&path, &goal) } else { std::fs::copy(&path, goal).unwrap(); }
    }
}

fn main() {
    let mut p = Probe::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        if !words.is_empty() { p.run(&words, &line); }
    }
    std::io::stdout().flush().unwrap();
}

fn i(s: &str) -> i32 { s.parse().unwrap() }
fn d(s: &str) -> f64 { s.parse().unwrap() }
fn stack(s: Option<ItemStack>) -> String { s.map_or("-".into(), |s| format!("{},{},{}", s.id, s.count, s.damage)) }
fn item(p: &[&str]) -> Option<ItemStack> { Some(ItemStack::new(i(p[0]) as i16, i(p[1]) as i8, i(p[2]) as i16)) }

/// The client makes other unseeded things before the player, so his generator is set by hand on both sides.
pub fn seed_of_player(seed: i64) -> i64 { seed + 77 }

/// The player, also when he is dead and gone.
fn me(game: &mut Game) -> Option<&mut Entity> {
    let id = game.player_id;
    game.world.entities.iter_mut().chain(&mut game.world.departed).find(|e| e.id == id)
}

struct Hash(u64);
impl Hash {
    fn new() -> Self { Self(0xcbf29ce484222325) }
    fn i(&mut self, x: i32) { self.0 = (self.0 ^ x as u32 as u64).wrapping_mul(0x100000001b3); }
    fn text(&mut self, s: &str) { for c in s.bytes() { self.i(c as i32); } }
    /// The same as `text` with this number written out, but much quicker.
    fn number(&mut self, n: i64) {
        let (mut digits, mut at, mut left) = ([0; 20], 20, n.unsigned_abs());
        loop {
            at -= 1;
            digits[at] = b'0' + (left % 10) as u8;
            left /= 10;
            if left == 0 { break; }
        }
        if n < 0 { self.i(b'-' as i32); }
        for &c in &digits[at..] { self.i(c as i32); }
    }
}

/// Java's Arrays.hashCode, which takes bytes as signed. Sixteen bytes at a time, as whole worlds go through this.
fn array_hash(bytes: &[u8]) -> i32 {
    const POWERS: [i32; 17] = {
        let mut p = [1i32; 17];
        let mut n = 1;
        while n < 17 { p[n] = p[n - 1].wrapping_mul(31); n += 1; }
        p
    };
    let (parts, rest) = bytes.as_chunks::<16>();
    let v = parts.iter().fold(1i32, |v, part| {
        let sum = (0..16).fold(0i32, |sum, n| sum.wrapping_add((part[n] as i8 as i32).wrapping_mul(POWERS[15 - n])));
        v.wrapping_mul(POWERS[16]).wrapping_add(sum)
    });
    rest.iter().fold(v, |v, &b| v.wrapping_mul(31).wrapping_add(b as i8 as i32))
}

pub fn reset(world: &mut World, seed: i64, count: i64, hands: bool) {
    let s = seed.wrapping_mul(31).wrapping_add(count);
    if hands { (world.rand, world.tick_seed) = (JavaRandom::new(s), s as i32); }
    unseeded::reset(s);
    seed_block_rand(s);
    let dispensers: Vec<_> = world.tile_entities.iter().filter(|(_, t)| matches!(t, TileEntity::Dispenser(_))).map(|(at, _)| at).collect();
    for at in dispensers { if let Some(TileEntity::Dispenser(d)) = world.tile_entities.get_mut(&at) { d.rand = JavaRandom::new(s); } }
}

/// A thing that is no mob, by its save name, as it is before it gets a place.
fn object(name: &str) -> Option<Entity> {
    let kind = EntityKind::from_save_name(name)?;
    use melon_core::entity::objects;
    Some(match kind {
        EntityKind::Minecart(_) => objects::minecart(0.0, 0.0, 0.0, 0),
        EntityKind::Boat(_) => objects::boat(0.0, 0.0, 0.0),
        _ => return None,
    })
}

impl Probe {
    pub fn new() -> Self {
        let detail = std::env::var("MELON_DETAIL").unwrap_or("0-0".into());
        let (from, to) = detail.split_once('-').expect("MELON_DETAIL=from-to");
        Self {
            game: None, seed: 0, count: 0, from: from.parse().unwrap(), to: to.parse().unwrap(), snapshots: 0, stats: Stats::new(),
            item_rand: JavaRandom::new(0), difficulty: None, hands: false, death_screen: false, kinds: false, quiet: false,
        }
    }

    /// One line of a script.
    pub fn run(&mut self, p: &[&str], line: &str) {
        if p[0] == "case" {
            println!("{line}");
            (self.seed, self.count, self.hands) = (p[2].parse().unwrap(), 0, p.contains(&"hands"));
            self.kinds = p.contains(&"kinds");
            unseeded::reset(self.seed);
            seed_block_rand(self.seed);
            let source = unsaved_terrain();
            let dimension = if p.contains(&"sky") { Dimension::Sky } else { Dimension::Overworld };
            let mut world = World::with_generator(self.seed, source(self.seed, dimension).0);
            world.dimension = dimension.id();
            // Beta makes these from two generators seeded by the clock, in this order.
            world.tick_seed = unseeded::new_random().next_i32();
            world.rand = unseeded::new_random();
            world.cave_sound_wait = world.rand.next_i32_bound(12_000);
            set_fancy_leaves(false);
            let mut game = Game::start(world, source);
            set_fancy_leaves(true);
            game.load_radius = 0;
            if let Some(name) = p.iter().find_map(|w| w.strip_prefix("name=")) { game.name_player(name); }
            if let Some(e) = game.player_mut() { e.rand = JavaRandom::new(seed_of_player(self.seed)); }
            println!("spawn {} {} {}", game.world.spawn.0, game.world.spawn.1, game.world.spawn.2);
            self.game = Some(game);
            if !self.quiet { self.dump(true); }
            return;
        }
        if matches!(p[0], "saved" | "home") {
            println!("{line}");
            (self.seed, self.count, self.snapshots, self.stats) = (p[2].parse().unwrap(), 0, 0, Stats::new());
            (self.item_rand, self.difficulty) = (JavaRandom::new(self.seed ^ 0x17E3), None);
            unseeded::reset(self.seed);
            seed_block_rand(self.seed);
            set_fancy_leaves(false);
            return self.enter();
        }
        if p[0] == "spoil" { return std::fs::write(saves().join("w").join(p[1]), "damaged").unwrap(); }
        if p[0] == "open" {
            unseeded::reset(self.seed.wrapping_mul(31).wrapping_add(self.count));
            return self.enter();
        }
        let (seed, count, hands) = (self.seed, self.count, self.hands);
        let game = self.game.as_mut().expect("case comes first");
        // Things a random script tries: they happen only when they can. A tick begins between death and its screen.
        if let Some(what) = p[0].strip_prefix("try-") {
            let can = game.world.entity_or_departed(game.player_id).is_some_and(|e| if what == "click" { e.player().window.as_ref().is_some_and(|w| i(p[1]) < w.slots.slot_count() as i32) } else { self.death_screen && e.living.health <= 0 });
            if can { self.run(&[&[what], &p[1..]].concat(), line); }
            return;
        }
        // All unseeded randomness starts anew before each change, as before each tick.
        if matches!(p[0], "click" | "close" | "block" | "fill" | "summon" | "nether" | "bolt" | "dog" | "hurt" | "respawn") { reset(&mut game.world, seed, count, hands); }
        let (x, y, z) = game.world.entity_or_departed(game.player_id).map_or((0, 0, 0), |e| (e.x.floor() as i32, e.aabb.min_y.floor() as i32, e.z.floor() as i32));
        let id = game.player_id;
        match p[0] {
            "quit" => {
                reset(&mut game.world, seed, count, hands);
                assert!(game.save(), "not saved");
                // Beta has one of each for as long as the program runs.
                (self.stats, self.item_rand) = (std::mem::take(&mut game.stats), game.world.item_rand.clone());
                self.difficulty = Some(game.world.difficulty);
                self.game = None;
                copy(&saves().join("w"), &saves().join(format!("snap{}", self.snapshots)));
                self.snapshots += 1;
                println!("quit");
            }
            "tick" => for _ in 0..i(p[1]) { self.tick(); },
            "press" => game.act(match p[1] { "l" => Action::Press(Button::Left), "r" => Action::Press(Button::Right), _ => Action::PickBlock }),
            "hold" => *(if p[1] == "l" { &mut game.input.left_held } else { &mut game.input.right_held }) = p[2] == "1",
            "wheel" => game.act(Action::Scroll(i(p[1]))),
            "move" => {
                use MoveKey::*;
                let key = match p[1] { "f" => Forward, "b" => Back, "l" => Left, "r" => Right, "j" => Jump, _ => Sneak };
                game.act(Action::Move(key, p[2] == "1"));
            }
            "select" => game.act(Action::Select(i(p[1]) as usize)),
            "drop" => game.act(Action::Drop),
            // The inventory key: an open window takes it and closes.
            "inventory" => {
                let open = game.player().is_some_and(|e| e.player().window.is_some());
                game.act(if open { Action::Window(WindowAction::Close) } else { Action::OpenInventory });
            }
            // The real client frees the mouse when the player dies, so only a script can turn a dead body.
            "turn" => if let Some(e) = me(game) { e.turn(d(p[1]) as f32, d(p[2]) as f32); },
            "click" => { with_entity(&mut game.world, id, |e, w| using::click_window(w, e, i(p[1]), i(p[2]) as u8, p[3] == "1")); }
            "write" => {
                let Some(at) = game.player().and_then(|e| e.player().editing_sign) else { panic!("no sign is being edited") };
                if let Some(TileEntity::Sign(t)) = game.world.tile_entities.get_mut(&at) { t.lines[i(p[1]) as usize] = p[2].into(); }
            }
            "close" | "done" => {
                if let Some(e) = me(game) {
                    let sign = e.player_mut().editing_sign.take();
                    if e.living.health <= 0 && (sign.is_some() || e.player().window.is_some()) { self.death_screen = true; }
                }
                with_entity(&mut game.world, id, |e, w| using::close_window(w, e));
            }
            "look" => if let Some(e) = me(game) { (e.yaw, e.pitch) = (d(p[1]) as f32, d(p[2]) as f32); },
            "tp" => if let Some(e) = me(game) {
                let (yaw, pitch) = (e.yaw, e.pitch);
                e.place(x as f64 + d(p[1]) + 0.5, y as f64 + d(p[2]), z as f64 + d(p[3]) + 0.5, yaw, pitch);
            },
            "goto" => if let Some(e) = me(game) {
                let (yaw, pitch) = (e.yaw, e.pitch);
                e.place(d(p[1]) + 0.5, d(p[2]), d(p[3]) + 0.5, yaw, pitch);
            },
            // Make the chunks in view, nearest first, as drawing them would.
            "view" => {
                let side = -i(p[1])..=i(p[1]);
                let mut all: Vec<_> = side.clone().flat_map(|dx| side.clone().map(move |dz| (dx * dx + dz * dz, (x >> 4) + dx, (z >> 4) + dz))).collect();
                all.sort_unstable();
                for (_, cx, cz) in all { game.world.load_chunk(cx, cz); }
            }
            "fancy" => set_fancy_leaves(p[1] == "1"),
            "to" => if let Some(e) = me(game) {
                let (yaw, pitch) = (e.yaw, e.pitch);
                e.place(d(p[1]) + 0.5, y as f64, d(p[2]) + 0.5, yaw, pitch);
            },
            "give" => if let Some(e) = me(game) { e.player_mut().inventory.slots[i(p[1]) as usize] = item(&p[2..]); },
            "wear" => if let Some(e) = me(game) { e.player_mut().inventory.armor[i(p[1]) as usize] = item(&[p[2], "1", "0"]); },
            "block" => { game.world.set_block_notify(x + i(p[1]), y + i(p[2]), z + i(p[3]), i(p[4]) as u8, i(p[5]) as u8); }
            "fill" => {
                for bx in i(p[1])..=i(p[4]) { for by in i(p[2])..=i(p[5]) { for bz in i(p[3])..=i(p[6]) {
                    game.world.set_block_notify(x + bx, y + by, z + bz, i(p[7]) as u8, 0);
                } } }
            }
            "summon" => {
                let mut e = mobs::new_by_name(p[1]).or_else(|| object(p[1])).expect("a mob or a thing");
                e.place(x as f64 + d(p[2]) + 0.5, y as f64 + d(p[3]), z as f64 + d(p[4]) + 0.5, 0.0, 0.0);
                game.world.spawn_entity(e);
            }
            "settle" => game.world.forget_scheduled_ticks(),
            "time" => game.world.time = p[1].parse().unwrap(),
            "rain" => {
                let w = &mut game.world.weather;
                (w.raining, w.rain_time, w.thundering, w.thunder_time) = (true, i(p[1]), p[2] == "1", i(p[1]));
            }
            "difficulty" => game.world.difficulty = i(p[1]) as u8,
            "health" => if let Some(e) = me(game) { e.living.health = i(p[1]); },
            "nether" => {
                for (before, health) in [(true, 0), (false, 20)] {
                    if let Some(e) = game.player_mut() { e.living.health = health; }
                    if before { game.travel(); }
                }
                if let Some(e) = game.player_mut() { e.place(e.x, 64.0, e.z, e.yaw, e.pitch); }
                let w = &mut game.world;
                (w.rand, w.tick_seed, w.cave_sound_wait) = (JavaRandom::new(seed + 5), seed as i32, 6000);
                self.dump(true);
            }
            "bolt" => game.world.strike_lightning((x + i(p[1])) as f64, (y + i(p[2])) as f64, (z + i(p[3])) as f64),
            "stock" => {
                let at = (x + i(p[1]), y + i(p[2]), z + i(p[3]));
                game.world.tile_entities.get_mut(&at).and_then(TileEntity::storage_mut).expect("a container").set(i(p[4]) as usize, item(&p[5..]));
            }
            "bare" => { game.world.remove_tile_entity(x + i(p[1]), y + i(p[2]), z + i(p[3])); }
            "dog" => {
                let mut e = mobs::new_by_name("Wolf").unwrap();
                if let EntityKind::Wolf(w) = &mut e.kind { (w.tamed, w.owner) = (true, p[4].into()); }
                e.place(x as f64 + d(p[1]) + 0.5, y as f64 + d(p[2]), z as f64 + d(p[3]) + 0.5, 0.0, 0.0);
                game.world.spawn_entity(e);
            }
            "hurt" => { with_entity(&mut game.world, id, |e, w| e.hurt(w, None, i(p[1]))); }
            "respawn" => {
                game.respawn();
                if let Some(e) = game.player_mut() { e.rand = JavaRandom::new(seed_of_player(seed)); }
                self.dump(true);
            }
            "revive" => if game.player().is_none_or(|e| e.living.health <= 0) { self.run(&["respawn"], "respawn") },
            other => panic!("unknown command {other}"),
        }
    }

    /// Open the saved world as the title screen does, or make it.
    fn enter(&mut self) {
        let mut game = Game::open(&saves(), "w", "w", self.seed).expect("the world opens");
        game.load_radius = 0;
        (game.stats, game.world.item_rand) = (std::mem::take(&mut self.stats), self.item_rand.clone());
        set_fancy_leaves(true);
        // An option of the player, not of the world.
        if let Some(d) = self.difficulty { game.world.difficulty = d; }
        if let Some(e) = game.player_mut() { e.rand = JavaRandom::new(seed_of_player(self.seed)); }
        println!("spawn {} {} {}", game.world.spawn.0, game.world.spawn.1, game.world.spawn.2);
        self.game = Some(game);
        if !self.quiet { self.dump(true); }
    }

    fn tick(&mut self) {
        self.count += 1;
        let game = self.game.as_mut().unwrap();
        reset(&mut game.world, self.seed, self.count, self.hands);
        self.death_screen = game.world.entity_or_departed(game.player_id).is_some_and(|e| e.living.health <= 0 && e.player().editing_sign.is_none());
        game.tick();
        game.world.drain_events();
        let (missed, at) = game.world.missed_reads();
        if missed > 0 && !self.hands { eprintln!("tick {}: {missed} reads outside loaded chunks, the last in chunk {at:?}", self.count); }
        self.dump_tick();
    }

    /// The state after a tick, with the land when it is due.
    pub fn dump_tick(&self) { self.dump(self.count % 20 == 0 || (self.from..=self.to).contains(&self.count)); }

    pub fn dump(&self, land: bool) {
        let detail = (self.from..=self.to).contains(&self.count);
        let game = self.game.as_ref().unwrap();
        let w = &game.world;
        if self.hands {
            println!("t {}", self.count);
            player(game, detail);
            return near(game, detail);
        }
        let mut s = format!("t {} time {} rand {:x} cells {} cave {} dark {}", self.count, w.time, w.rand.seed_state(), w.tick_seed, w.cave_sound_wait, w.sky_darkening);
        let sky = &w.weather;
        write!(s, " weather {} {} {} {}", sky.raining as i32, sky.rain_time, sky.thundering as i32, sky.thunder_time).unwrap();
        let note = |label: &str, prefix: &str, lines: Vec<String>| {
            let mut h = Hash::new();
            for l in &lines { h.text(l); if detail { println!("  {prefix}{l}"); } }
            format!(" {label}{} {:x}", lines.len(), h.0)
        };
        // Far from settled land there can be a million of these, so they are not made into text first.
        let mut due = Hash::new();
        for t in w.scheduled_ticks().iter() {
            for (n, v) in [t.x as i64, t.y as i64, t.z as i64, t.id as i64, t.time].into_iter().enumerate() {
                if n > 0 { due.i(b' ' as i32); }
                due.number(v);
            }
            if detail { println!("  due {} {} {} {} {}", t.x, t.y, t.z, t.id, t.time); }
        }
        write!(s, " due {} {:x}", w.scheduled_ticks().len(), due.0).unwrap();
        write!(s, " chunks {}", w.chunks.len()).unwrap();
        s += &note("entities ", "", w.entities.iter().map(|e| entity(w, e)).collect());
        let mut tiles: Vec<_> = w.tile_entities.iter().filter(|(_, t)| !matches!(t, TileEntity::Piston(_))).map(|(at, t)| tile(at, t)).collect();
        tiles.sort();
        s += &note("tiles ", "tile ", tiles);
        println!("{s}");
        if self.kinds {
            let mut all = std::collections::BTreeMap::new();
            for e in w.entities.iter().filter(|e| e.is_living() && !e.is_player()) {
                *all.entry(e.kind.save_name().unwrap_or("null")).or_insert(0) += 1;
                if e.vehicle.and_then(|v| w.entity(v)).is_some_and(|v| v.is_living()) { *all.entry("rider").or_insert(0) += 1; }
            }
            println!("  kinds{}", all.iter().map(|(name, number)| format!(" {name} {number}")).collect::<String>());
        }
        player(game, detail);
        if land { self.land(detail); }
    }

    fn land(&self, detail: bool) {
        let w = &self.game.as_ref().unwrap().world;
        let mut all: Vec<_> = w.chunks.values().collect();
        if detail {
            all.sort_by_key(|c| c.order);
            println!("  loaded{}", all.iter().map(|c| format!(" {},{}", c.x, c.z)).collect::<String>());
        }
        all.sort_by_key(|c| (c.x, c.z));
        let mut h = [(); 5].map(|_| Hash::new());
        for c in all {
            let parts = [&c.blocks[..], c.data.as_raw(), c.sky_light.as_raw(), c.block_light.as_raw(), &c.height_map[..]];
            let mut s = format!("  chunk {} {} {}", c.x, c.z, c.populated as i32);
            for (h, part) in h.iter_mut().zip(parts) {
                let v = array_hash(part);
                h.i(v);
                write!(s, " {v:x}").unwrap();
            }
            if detail { println!("{s}"); }
            if detail && std::env::var("MELON_CELLS").is_ok_and(|at| at == format!("{},{}", c.x, c.z)) {
                for (n, column) in c.blocks.chunks(128).enumerate() {
                    println!("  cells {} {} {}", n / 16, n % 16, column.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(" "));
                }
            }
        }
        println!("  land {}", h.map(|h| format!("{:x}", h.0)).join(" "));
    }
}

/// Things, blocks and stores around the player.
fn near(game: &Game, detail: bool) {
    let w = &game.world;
    let Some(me) = w.entity_or_departed(game.player_id) else { return };
    let (x, y, z) = (me.x.floor() as i32, me.y.floor() as i32, me.z.floor() as i32);
    let show = |lines: &[String], prefix: &str| {
        let mut h = Hash::new();
        for l in lines { h.text(l); if detail { println!("  {prefix}{l}"); } }
        format!("{} {:x}", lines.len(), h.0)
    };
    let close = |e: &&Entity| (e.x - x as f64).abs() <= 8.0 && (e.y - y as f64).abs() <= 8.0 && (e.z - z as f64).abs() <= 8.0;
    let body = |e: &Entity| {
        let b = &e.aabb;
        [b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z].iter().fold(entity(w, e) + " box", |s, v| format!("{s} {:x}", v.to_bits()))
    };
    let things = show(&w.entities.iter().filter(close).map(body).collect::<Vec<_>>(), "");
    let mut blocks = Hash::new();
    for bx in x - 5..=x + 5 { for by in y - 4..=y + 4 { for bz in z - 5..=z + 5 {
        let (id, meta) = (w.block_id(bx, by, bz), w.block_meta(bx, by, bz));
        blocks.i(id as i32 * 16 + meta as i32);
        if detail && id != 0 { println!("  block {} {} {} {id} {meta}", bx - x, by - y, bz - z); }
    } } }
    let mut tiles: Vec<_> = w.tile_entities.iter()
        .filter(|((tx, ty, tz), t)| !matches!(t, TileEntity::Piston(_)) && (tx - x).abs() <= 5 && (ty - y).abs() <= 4 && (tz - z).abs() <= 5)
        .map(|(at, t)| tile(at, t)).collect();
    tiles.sort();
    println!("  near {things} blocks {:x} tiles {}", blocks.0, show(&tiles, "tile "));
}

fn entity(w: &World, e: &Entity) -> String {
    let name = if e.is_player() { "Player" } else { e.kind.save_name().unwrap_or("null") };
    let mut s = format!("e {name} at");
    for v in [e.x, e.y, e.z] { write!(s, " {:x}", v.to_bits()).unwrap(); }
    s += " motion";
    for v in [e.motion_x, e.motion_y, e.motion_z] { write!(s, " {:x}", v.to_bits()).unwrap(); }
    write!(s, " view {:x} {:x} ground {} fire {} age {}", e.yaw.to_bits(), e.pitch.to_bits(), e.on_ground as i32, e.fire, e.ticks_existed).unwrap();
    if e.is_living() { write!(s, " health {} {} {}", e.living.health, e.living.hurt_time, e.living.death_time).unwrap(); }
    if let EntityKind::Item(t) = &e.kind { write!(s, " stack {} {} {}", stack(Some(t.stack)), t.age, t.pickup_delay).unwrap(); }
    write!(s, " rng {:x} fall {:x} air {}", e.rand.seed_state(), e.fall_distance.to_bits(), e.air).unwrap();
    let place = |id: Option<i32>| id.and_then(|id| w.entities.iter().position(|e| e.id == id)).map_or(-1, |n| n as i32);
    write!(s, " on {} under {}", place(e.vehicle), place(e.rider)).unwrap();
    s + &special(e)
}

/// What only this kind of entity has.
fn special(e: &Entity) -> String {
    match &e.kind {
        EntityKind::Painting(p) => format!(" picture {} {} {} {} {}", p.x, p.y, p.z, p.direction, p.art),
        EntityKind::Arrow(a) => format!(" stuck {} {} {}", a.in_ground as i32, a.shake, a.from_player as i32),
        EntityKind::Pig(p) => format!(" is {}", p.saddled as i32),
        EntityKind::Sheep(p) => format!(" is {}", p.color | (p.sheared as u8) << 4),
        EntityKind::Wolf(p) => format!(" is {} owner {}.", p.sitting as i32 | (p.angry as i32) << 1 | (p.tamed as i32) << 2, p.owner),
        EntityKind::Chicken(c) => format!(" egg {}", c.egg_timer),
        EntityKind::Boat(b) => format!(" hit {} {} {}", b.damage, b.time_since_hit, b.rocking_direction),
        EntityKind::Minecart(c) => {
            let mut s = format!(" hit {} {} {} cart {} fuel {} {:x} {:x}", c.damage, c.time_since_hit, c.rocking_direction, c.cart_type, c.fuel, c.push_x.to_bits(), c.push_z.to_bits());
            if c.cart_type == 1 { for slot in &c.cargo[..27] { write!(s, " {}", stack(*slot)).unwrap(); } }
            s
        }
        _ => String::new(),
    }
}

fn tile((x, y, z): (i32, i32, i32), t: &TileEntity) -> String {
    let mut s = format!("{x} {y} {z}");
    if let Some(store) = t.storage() { for n in 0..store.len() { write!(s, " {}", stack(store.get(n))).unwrap(); } }
    match t {
        TileEntity::Furnace(f) => write!(s, " burn {} {} {}", f.burn, f.burn_total, f.cook).unwrap(),
        TileEntity::MobSpawner(m) => write!(s, " mob {} wait {}", m.mob, m.delay).unwrap(),
        TileEntity::Sign(t) => write!(s, " text {}", t.lines.join("|")).unwrap(),
        TileEntity::Jukebox { record } => write!(s, " record {record}").unwrap(),
        TileEntity::Note { note, powered } => write!(s, " note {note} {}", *powered as i32).unwrap(),
        _ => {}
    }
    s
}

fn player(game: &Game, detail: bool) {
    let Some(e) = game.world.entity_or_departed(game.player_id) else { return println!("  me nowhere") };
    let p = e.player();
    let mut s = format!("  me {} dead {} held {} slots", e.living.health, e.dead as i32, p.inventory.selected);
    for t in p.inventory.slots.iter().chain(&p.inventory.armor) { write!(s, " {}", stack(*t)).unwrap(); }
    write!(s, " cursor {}", stack(p.inventory.held)).unwrap();
    // The stacks that still squash in the hotbar, by slot. 40 is the cursor.
    let all = p.inventory.slots.iter().chain(&p.inventory.armor).chain([&p.inventory.held]);
    let pops: Vec<_> = all.enumerate().filter_map(|(n, t)| t.filter(|t| t.pop > 0).map(|t| format!("{n}:{}", t.pop))).collect();
    write!(s, " pops {}", pops.join(",")).unwrap();
    s += &match &p.window {
        None => " window -".into(),
        Some(w) if w.at == Screen::Inventory => " window own".into(),
        Some(w) => format!(" window open {}", w.slots.slot_count()),
    };
    write!(s, " swing {} {} dips {} dig {:x} {:x}", p.swinging as i32, p.swing_ticks, p.hand_dips, p.digging.progress.to_bits(), p.digging.prev_progress.to_bits()).unwrap();
    write!(s, " bed {} {} score {} stats", p.sleeping as i32, p.sleep_timer, p.score).unwrap();
    for (id, n) in game.stats.iter() { if !(1000..=1003).contains(&id) { write!(s, " {id}:{n}").unwrap(); } }
    println!("{s}");
    for t in p.inventory.slots.iter().flatten().filter(|t| t.id == 358) {
        let Some(m) = game.world.maps.maps.get(&t.damage) else { continue };
        let pixels = m.pixels.iter().fold(1i32, |v, &b| v.wrapping_mul(31).wrapping_add(b as i8 as i32));
        let mut s = format!("  map {} centre {} {} steps {} pixels {pixels:x} marks {}", t.damage, m.center_x, m.center_z, m.updates, m.markers.len());
        for k in &m.markers { write!(s, " {} {} {} {}", k.kind, k.x, k.z, k.turn).unwrap(); }
        println!("{s}");
        if detail { for (z, row) in m.pixels.chunks(128).enumerate() { println!("  row {z} {}", row.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
    }
    s = "  eyes".into();
    for v in [e.x, e.y, e.z, e.prev_x, e.prev_y, e.prev_z] { write!(s, " {:x}", v.to_bits()).unwrap(); }
    for v in [e.yaw, e.pitch, e.prev_yaw, e.prev_pitch] { write!(s, " {:x}", v.to_bits()).unwrap(); }
    println!("{s} fallen {}", e.living.death_time);
}
