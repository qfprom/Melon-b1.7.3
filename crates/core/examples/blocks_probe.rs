//! Our side of tools/test_blocks_parity.py. Speaks the same commands and prints the same lines as
//! tools/oracle/src/BlocksOracle.java, which documents them.
use melon_core::block::{self, glue, material::Material, Tint};
use melon_core::entity::using::use_stack_on;
use melon_core::entity::{new_player, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::java_random::JavaRandom;
use melon_core::item::ItemStack;
use melon_core::lighting::LightKind;
use melon_core::physics::Aabb;
use melon_core::tile_entity::TileEntity;
use melon_core::world::{Chunk, Climate, Generator, World};
use melon_core::{BlockPos, Vec3d};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::sync::Arc;

/// Chunks -R..R exist.
const R: i32 = 3;

/// Empty land without light all around, noting the order in which it is made.
#[derive(Default)]
struct Blank(std::sync::Mutex<String>);

impl Generator for Blank {
    fn generate(&self, cx: i32, cz: i32) -> Chunk { Chunk::new(cx, cz) }
    fn populate(&self, _: &mut World, _: i32, _: i32) {}
    fn climate(&self, _: i32, _: i32) -> Climate { Climate::default() }
    fn lights_new_chunks(&self) -> bool { false }
    fn entered(&self, cx: i32, cz: i32) { *self.0.lock().unwrap() += &format!(" {cx},{cz}"); }
}

struct Bench {
    w: World,
    seen: HashMap<(i32, i32), (Vec<u8>, Vec<u8>)>,
    show_motion: bool,
    held: i16,
    made: Arc<Blank>,
}

impl Bench {
    fn new(seed: i64) -> Self {
        let mut w = World::with_seed(0);
        w.rand = JavaRandom::new(seed);
        for x in -R..R { for z in -R..R { w.put_chunk(Chunk::new(x, z)); } }
        Self { w, seen: HashMap::new(), show_motion: false, held: 0, made: Default::default() }
    }

    fn raw(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        let Some(c) = self.w.chunks.get_mut(&(x >> 4, z >> 4)) else { return };
        let (lx, lz) = ((x & 15) as usize, (z & 15) as usize);
        c.blocks[lx << 11 | lz << 7 | y as usize] = id;
        c.data.set(lx, y as usize, lz, meta);
        self.w.remove_tile_entity(x, y, z);
        if let Some(t) = TileEntity::for_block(id) { self.w.set_tile_entity(x, y, z, t); }
    }

    /// Compute height maps and light from scratch, as loading the chunks would.
    fn light(&mut self) {
        for x in -R..R { for z in -R..R {
            let Some(c) = self.w.chunks.get_mut(&(x, z)) else { continue };
            c.init_sky_light();
            let shining: Vec<[i32; 3]> = (0..32768).filter(|&i| block::info(c.blocks[i as usize]).light > 0)
                .map(|i| [x * 16 + (i >> 11), i & 127, z * 16 + (i >> 7 & 15)]).collect();
            let heights = c.height_map;
            for i in 0..256 { self.w.queue_steps_around(x * 16 + (i & 15), z * 16 + (i >> 4), heights[i as usize] as i32); }
            for at in shining { self.w.queue_light(LightKind::Block, at, at); }
        } }
        self.settle();
    }

    fn settle(&mut self) { self.w.finish_lighting(); }

    fn delta(&mut self) -> String {
        let made = std::mem::take(&mut *self.made.0.lock().unwrap()); // before light looks around
        self.settle();
        self.made.0.lock().unwrap().clear();
        let mut s = if made.is_empty() { made } else { format!(";made{made}") };
        for cx in -R..R { for cz in -R..R {
            let c = &self.w.chunks[&(cx, cz)];
            let old = self.seen.get(&(cx, cz));
            if old.is_some_and(|(b, m)| *b == c.blocks && *m == c.data.as_raw()) { continue; }
            if let Some((ob, om)) = old {
                for i in 0..32768 {
                    let nibble = |m: &[u8]| m[i >> 1] >> ((i & 1) * 4) & 15;
                    let (m, o) = (nibble(c.data.as_raw()), nibble(om));
                    if ob[i] != c.blocks[i] || m != o {
                        let _ = write!(s, " {},{},{}={}:{m}", cx * 16 + (i >> 11) as i32, i & 127, cz * 16 + (i >> 7 & 15) as i32, c.blocks[i]);
                    }
                }
            }
            self.seen.insert((cx, cz), (c.blocks.clone(), c.data.as_raw().to_vec()));
        } }
        let _ = write!(s, ";rng {}", self.w.rand.seed_state());
        for e in self.w.entities.drain(..) {
            let (x, y, z) = (e.x, e.y, e.z);
            let _ = match &e.kind {
                EntityKind::Item(i) => {
                    let motion = if self.show_motion { format!(" v {:?} {:?} {:?}", e.motion_x, e.motion_y, e.motion_z) } else { String::new() };
                    write!(s, ";item {}x{}:{} {x:?} {y:?} {z:?}{motion} {}", i.stack.id, i.stack.count, i.stack.damage, i.pickup_delay)
                }
                EntityKind::FallingSand(f) => write!(s, ";fall {} {x:?} {y:?} {z:?}", f.block_id),
                EntityKind::PrimedTnt(t) => write!(s, ";tnt {} {x:?} {y:?} {z:?}", t.fuse),
                EntityKind::Arrow(_) => write!(s, ";shot 262 {x:?} {y:?} {z:?}"),
                EntityKind::Egg(_) => write!(s, ";shot 344 {x:?} {y:?} {z:?}"),
                EntityKind::Snowball(_) => write!(s, ";shot 332 {x:?} {y:?} {z:?}"),
                other => write!(s, ";? {other:?}"),
            };
        }
        for e in self.w.drain_events() {
            let _ = match e {
                Event::Sound { name, x, y, z, volume, pitch } if name.starts_with("random.door_") => write!(s, ";snd random.door {x:?} {y:?} {z:?} {volume:?} {pitch:?}"),
                Event::Sound { name, x, y, z, volume, pitch } => write!(s, ";snd {name} {x:?} {y:?} {z:?} {volume:?} {pitch:?}"),
                Event::Particle { name, x, y, z, vx, vy, vz } => write!(s, ";par {name} {x:?} {y:?} {z:?} {vx:?} {vy:?} {vz:?}"),
                Event::Record { name, x, y, z } => write!(s, ";rec {} {x} {y} {z}", name.unwrap_or("null")),
                Event::Aux { kind, x, y, z, data, .. } => write!(s, ";aux {kind} {x} {y} {z} {data}"),
                Event::Chat { text } => write!(s, ";say {text}"),
                _ => Ok(()),
            };
        }
        s
    }
}

fn boxed(b: &Aabb) -> String {
    format!("[{:?} {:?} {:?} {:?} {:?} {:?}]", b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z)
}

fn statics(id: u8) -> String {
    let b = block::info(id);
    if id == 0 || b.id != id { return "none".into(); }
    let m = b.material;
    format!(
        "{} mat={} hard={:?} res={:?} slip={:?} opacity={} light={} opaque={} tile={} grassy={} ticks={} self={} place={} step={} \
         vol={:?} pitch={:?} render={} normal={} pass={} push={} rate={} hit={} hit0={} hit0l={} power={} stats={} item={} fire={}/{} \
         M {} {} {} {} {} {} {} {} {}",
        if b.name.is_empty() { "null".into() } else { format!("tile.{}", b.name) }, m as usize, b.hardness, b.resistance, b.slipperiness, b.opacity, b.light, b.opaque, b.has_tile_entity,
        !m.covers(), b.ticks_randomly, b.sends_changes, b.sound.place(), b.sound.step(), b.sound.volume(), b.sound.pitch(),
        block::render_type(id), b.cube, b.translucent as i32, b.push as i32, b.tick_rate,
        id != block::ids::FIRE, block::is_targetable(id, 0, false), block::is_targetable(id, 0, true),
        b.provides_power, b.in_stats, boxed(&block::item_box(id)), b.catches_fire, b.burns_away,
        m.is_liquid(), m.is_solid(), m.covers(), m.blocks_movement(), m.burns(), m.is_replaceable(), m.is_opaque(),
        m.harvested_by_hand(), m.push() as i32,
    )
}

fn tile(t: Option<&TileEntity>) -> String {
    match t {
        None => "none".into(),
        Some(TileEntity::Note { note, powered }) => format!("note {note} {powered}"),
        Some(TileEntity::Jukebox { record }) => format!("record {record}"),
        Some(TileEntity::Sign(_)) => "sign".into(),
        Some(TileEntity::MobSpawner(_)) => "spawner".into(),
        Some(other) => match other.storage() {
            Some(store) => (0..store.len()).filter_map(|i| store.get(i).map(|k| (i, k)))
                .fold("slots".to_string(), |s, (i, k)| format!("{s} {i}={}x{}:{}", k.id, k.count, k.damage)),
            None => "other".into(),
        },
    }
}

/// A player holding one `held` (0 for nothing) with `health` points.
fn player(yaw: f32, held: i16, health: i32) -> Entity {
    let mut e = new_player("p");
    (e.id, e.yaw, e.living.health) = (1, yaw, health);
    if held != 0 { e.player_mut().inventory.slots[0] = Some(ItemStack::new(held, 1, 0)); }
    e
}

fn run(b: &mut Bench, line: &str) -> Option<String> {
    let p: Vec<&str> = line.split_whitespace().collect();
    let a = |i: usize| p.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let n = |i: usize| a(i) as i32;
    let (x, y, z) = (n(1), n(2), n(3));
    let pos = BlockPos::new(x, y, z);
    let here = if p.len() > 3 { b.w.block_id(x, y, z) } else { 0 };
    let air = || Some("air".to_string());
    match p[0] {
        "static" => return Some(statics(a(1) as u8)),
        "tex" => {
            let (id, meta) = (a(1) as u8, a(2) as u8);
            let tiles: String = (0..6).map(|f| format!("{} ", block::texture(id, f, meta))).collect();
            return Some(format!("{tiles}#{}", block::item_tint(id, meta)));
        }
        "world" => *b = Bench::new(a(1)),
        "raw" => b.raw(x, y, z, a(4) as u8, a(5) as u8),
        "fill" => for i in n(1)..=n(4) { for j in n(2)..=n(5) { for k in n(3)..=n(6) { b.raw(i, j, k, a(7) as u8, a(8) as u8); } } },
        "base" => { b.delta(); }
        "light" => { b.light(); b.delta(); }
        "seed" => b.w.rand = JavaRandom::new(a(1)),
        "grow" => {
            b.w.generator = Some(b.made.clone());
            let outside: Vec<_> = b.w.chunks.keys().copied().filter(|(x, z)| !(-R..R).contains(x) || !(-R..R).contains(z)).collect();
            for at in outside { b.w.chunks.remove(&at); }
        }
        "motion" => b.show_motion = a(1) != 0,
        "rain" => {
            // Rain asks the climate, so the world gets the terrain the oracle's world has: seed 0.
            b.w.generator = Some(std::sync::Arc::new(melon_core::game::Overworld::new(0)));
            (b.w.weather.rain_strength, b.w.weather.prev_rain_strength) = (a(1) as f32, a(1) as f32);
        }
        "hold" => b.held = a(1) as i16,
        "note" => glue::set_note(&mut b.w, pos, a(4) as u8, a(5) != 0),
        "record" => glue::set_record(&mut b.w, pos, n(4)),
        "slot" => {
            let store = b.w.tile_entities.get_mut(&(x, y, z)).and_then(|t| t.storage_mut()).expect("container");
            store.set(n(4) as usize, Some(ItemStack::new(a(5) as i16, a(6) as i8, a(7) as i16)));
        }
        "privaterand" => {
            glue::seed_block_rand(a(4));
            if let Some(melon_core::tile_entity::TileEntity::Dispenser(d)) = b.w.tile_entities.get_mut(&(x, y, z)) { d.rand = JavaRandom::new(a(4)); }
        }
        "heard" => b.w.played_here = true,
        "effect" => { b.w.play_aux(n(4), x, y, z, n(5)); return Some(b.delta()); }
        "tile" => return Some(tile(b.w.tile_entities.get(&(x, y, z)))),
        "tint" => return Some(match block::tint(&b.w, x, y, z) {
            Tint::Fixed(c) => c.to_string(),
            Tint::Grass { x, z } | Tint::Foliage { x, z } => format!("climate {x} {z}"),
        }),
        "time" => b.w.time = a(1),
        "set" => { let ok = b.w.set_block_notify(x, y, z, a(4) as u8, a(5) as u8); return Some(format!("{ok}{}", b.delta())); }
        "meta" => { b.w.set_meta_notify(x, y, z, a(4) as u8); return Some(b.delta()); }
        "tick" | "display" | "notify" | "broken" | "exploded" | "walk" if here == 0 => return air(),
        "tick" => { block::update_tick(&mut b.w, x, y, z, here); return Some(b.delta()); }
        "display" => { block::random_display_tick(&mut b.w, x, y, z, here); return Some(b.delta()); }
        "notify" => { block::on_neighbor_change(&mut b.w, x, y, z, here, a(4) as u8); return Some(b.delta()); }
        "dropid" => { block::drop_items(&mut b.w, x, y, z, a(4) as u8, a(5) as u8, p[6].parse().unwrap()); return Some(b.delta()); }
        "harvest" => { block::harvest(&mut b.w, x, y, z, a(4) as u8, a(5) as u8, &mut player(0.0, n(6) as i16, 20)); return Some(b.delta()); }
        "broken" => {
            let meta = b.w.block_meta(x, y, z);
            b.w.set_block_notify(x, y, z, 0, 0);
            block::on_broken(&mut b.w, x, y, z, here, meta);
            return Some(b.delta());
        }
        "exploded" => { block::on_exploded(&mut b.w, x, y, z, here); return Some(b.delta()); }
        "nether" => b.w.set_dimension(-1),
        "remote" => b.w.remote = a(1) != 0,
        "item" => {
            let mut who = new_player("p");
            who.place(0.5, 100.0, 0.5, p[7].parse().unwrap(), 0.0);
            who.player_mut().inventory.slots[0] = Some(ItemStack::new(a(4) as i16, 5, a(5) as i16));
            b.w.item_rand = JavaRandom::new(a(4) * 31 + x as i64);
            let id = b.w.spawn_entity(who);
            b.w.events.clear();
            let used = use_stack_on(&mut b.w, id, ItemStack::new(a(4) as i16, 5, a(5) as i16), (x, y, z), a(6) as u8);
            let left = b.w.entity(id).unwrap().player().inventory.slots[0].map_or("0:0".into(), |s| format!("{}:{}", s.count, s.damage));
            b.w.entities.retain(|e| e.id != id);
            return Some(format!("{used} {left}{}", b.delta()));
        }
        "heights" => {
            b.settle();
            let mut s = String::new();
            for i in -2..=2 { for j in -2..=2 { let _ = write!(s, "{} ", b.w.height(x + i, z + j)); } }
            for j in -2..=2 { let _ = write!(s, "{}/{} ", b.w.sky_light(x, y + j, z), b.w.block_light(x, y + j, z)); }
            return Some(s);
        }
        "stand" => {
            let (px, pz) = (x as f64 + a(4) as f64 / 16.0, z as f64 + a(5) as f64 / 16.0);
            let id = b.w.entities.iter().find(|e| e.is_player()).map(|e| e.id).unwrap_or_else(|| b.w.spawn_entity(Entity { x: px, y: y as f64, z: pz, ..new_player("p") }));
            let e = b.w.entity_mut(id).unwrap();
            e.place(px, y as f64, pz, 0.0, 0.0);
            return Some(boxed(&e.aabb));
        }
        "canplace" => {
            let (id, face) = (a(4) as u8, a(5) as u8);
            return Some(format!("{} {} {}", block::can_player_place(&b.w, x, y, z, id, face, a(6) != 0),
                block::can_place_at(&b.w, x, y, z, id), block::can_place_on_face(&b.w, x, y, z, id, face)));
        }
        "canstay" => return if here == 0 { air() } else { Some(block::can_stay(&b.w, x, y, z, here).to_string()) },
        "place" => {
            let id = a(4) as u8;
            if !b.w.set_block_notify(x, y, z, id, a(7) as u8) { return Some(format!("no{}", b.delta())); }
            block::on_placed_on_face(&mut b.w, x, y, z, id, a(5) as u8);
            block::on_placed_by(&mut b.w, x, y, z, id, &player(p[6].parse().unwrap(), 0, 20));
            return Some(b.delta());
        }
        "use" | "click" => {
            if here == 0 { return air(); }
            let mut who = player(0.0, b.held, 10);
            let mut s = String::new();
            if p[0] == "use" { s = block::on_activated(&mut b.w, x, y, z, here, &mut who).to_string(); }
            else { block::on_clicked(&mut b.w, x, y, z, here, &mut who); }
            let _ = write!(s, " hp{}", glue::health(&who));
            for e in &b.w.events { if let Event::Chat { text } = e { let _ = write!(s, ";say {text}"); } }
            b.w.events.retain(|e| !matches!(e, Event::Chat { .. })); // told to the player, who comes first
            if let Some(screen) = who.player_mut().window.take().map(|w| w.at) {
                s += match screen {
                    glue::Screen::Workbench(_) => ";open workbench",
                    glue::Screen::Furnace(_) => ";open furnace",
                    glue::Screen::Dispenser(_) => ";open dispenser",
                    glue::Screen::Chest(_) => ";open chest 27",
                    glue::Screen::LargeChest(..) => ";open chest 54",
                    glue::Screen::Inventory | glue::Screen::Cart(_) => ";open other",
                };
            }
            return Some(s + &b.delta());
        }
        "walk" => { block::on_entity_walk(&mut b.w, x, y, z, here, &mut player(0.0, 0, 20)); return Some(b.delta()); }
        "inside" => {
            if here == 0 { return air(); }
            let mut who = Entity { motion_x: 0.3, motion_y: -0.1, motion_z: -0.2, ..player(0.0, 0, 20) };
            block::on_entity_collide(&mut b.w, x, y, z, here, &mut who);
            // The entity's own random sets the pitch of its cry; tools/test_player_parity.py covers that.
            b.w.events.retain(|e| !matches!(e, Event::Sound { name: "random.hurt", .. }));
            return Some(format!("{:?} {:?} {:?} hp{} web{}{}", who.motion_x, who.motion_y, who.motion_z, glue::health(&who), who.in_web, b.delta()));
        }
        "run" => {
            let mut s = String::new();
            for _ in 0..a(1) {
                b.w.time += 1;
                b.w.run_scheduled_ticks(false);
                b.settle();
                let d = b.delta();
                let _ = write!(s, " |{d}");
            }
            return Some(s);
        }
        "shape" => {
            if here == 0 { return air(); }
            let mut all = Vec::new();
            let near = Aabb::new(x as f64 - 2.0, y as f64 - 2.0, z as f64 - 2.0, x as f64 + 3.0, y as f64 + 3.0, z as f64 + 3.0);
            block::collision_boxes(&b.w, x, y, z, &near, &mut all);
            let one = block::shape::single_collision_box(&b.w, pos, here).map_or("null".into(), |b| boxed(&b));
            return Some(format!("sel{} all{} one{one}", boxed(&block::selection_box(&b.w, x, y, z)), all.iter().map(boxed).collect::<String>()));
        }
        "look" => {
            if here == 0 { return air(); }
            let tiles: String = (0..6).map(|f| format!("{} ", block::texture_at(&b.w, x, y, z, f))).collect();
            let drawn: String = (0..6).map(|f| if block::should_draw_face(&b.w, x, y, z, f) { '1' } else { '0' }).collect();
            return Some(tiles + &drawn);
        }
        "trace" => {
            if here == 0 { return air(); }
            let at = |i: usize| Vec3d::new(x as f64 + a(i) as f64 / 16.0, y as f64 + a(i + 1) as f64 / 16.0, z as f64 + a(i + 2) as f64 / 16.0);
            return Some(match block::ray_hit(&b.w, x, y, z, at(4), at(7)) {
                Some((face, h)) => format!("{face} {:?} {:?} {:?}", h.x, h.y, h.z),
                None => "miss".into(),
            });
        }
        "outline" => return if here == 0 { air() } else { Some(boxed(&block::selection_box(&b.w, x, y, z))) },
        "collide" => {
            let mut all = Vec::new();
            let near = Aabb::new(x as f64 - 2.0, y as f64 - 2.0, z as f64 - 2.0, x as f64 + 3.0, y as f64 + 3.0, z as f64 + 3.0);
            if here != 0 { block::collision_boxes(&b.w, x, y, z, &near, &mut all); }
            return Some(format!("all{}", all.iter().map(boxed).collect::<String>()));
        }
        "ray" => {
            let at = |i: usize| Vec3d::new(x as f64 + a(i) as f64 / 16.0, y as f64 + a(i + 1) as f64 / 16.0, z as f64 + a(i + 2) as f64 / 16.0);
            return Some(match b.w.ray_trace(at(4), at(7), a(10) != 0, a(11) != 0) {
                Some(h) => format!("{} {} {} {} {:?} {:?} {:?}", h.x, h.y, h.z, h.face, h.pos.x, h.pos.y, h.pos.z),
                None => "miss".into(),
            });
        }
        "portal" => { let ok = block::fire::light_portal(&mut b.w, pos); return Some(format!("{ok}{}", b.delta())); }
        "lit" => return Some(format!("{} {} {}", b.w.light_value(x, y, z), b.w.sky_light(x, y, z), b.w.block_light(x, y, z))),
        other => return Some(format!("?{other}")),
    }
    None
}

fn main() {
    // The oracle turns fancy graphics on, as the client does once a world is shown.
    melon_core::block::set_fancy_leaves(true);
    debug_assert_eq!(Material::Piston as usize, 27);
    let mut out = std::io::BufWriter::new(std::io::stdout());
    let mut bench = Bench::new(0);
    for (i, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.unwrap();
        if line.trim().is_empty() { continue; }
        if let Some(r) = run(&mut bench, &line) { writeln!(out, "[{},\"{r}\"]", i + 1).unwrap(); }
    }
}
