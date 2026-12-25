//! Replays block scripts in a Melon world and prints what changed after every tick.
//! Input and output match tools/oracle/src/CircuitOracle.java, which documents both.
use melon_core::block::{self, fluids, glue::{self, Screen}, pistons, redstone};
use melon_core::entity::{mobs::new_mob, new_player, unseeded, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::item::ItemStack;
use melon_core::java_random::JavaRandom;
use melon_core::lighting::LightKind;
use melon_core::save::{chunk_from_record, chunk_to_record, ChunkRecord, LoadedChunk};
use melon_core::tile_entity::TileEntity;
use melon_core::world::{Chunk, ChunkBundle, ChunkStore, Climate, Generator, NibbleArray, World};
use melon_core::{BlockPos, Vec3d};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::sync::{Arc, Mutex};

/// The chunks that were unloaded. `returned` counts the entities of those that came back by themselves.
#[derive(Default, Clone)]
struct Away(Arc<Mutex<Saved>>);
#[derive(Default)]
struct Saved { chunks: BTreeMap<(i32, i32), ChunkRecord>, returned: Vec<usize> }

impl Away {
    fn has(&self, at: (i32, i32)) -> bool { self.0.lock().unwrap().chunks.contains_key(&at) }
    fn put(&self, at: (i32, i32), record: ChunkRecord) { self.0.lock().unwrap().chunks.insert(at, record); }
    fn take(&self, at: (i32, i32)) -> Option<ChunkBundle> {
        let record = self.0.lock().unwrap().chunks.remove(&at)?;
        Some(chunk_from_record(LoadedChunk { record, needs_sky_light: false, needs_block_light: false }))
    }
}

impl ChunkStore for Away {
    fn load(&mut self, cx: i32, cz: i32) -> melon_core::Result<Option<ChunkBundle>> {
        let bundle = self.take((cx, cz));
        if let Some(b) = &bundle { self.0.lock().unwrap().returned.push(b.entities.len()); }
        Ok(bundle)
    }
    fn save_chunk(&mut self, _: &World, _: i32, _: i32) -> melon_core::Result<()> { Ok(()) }
    fn save_level(&mut self, _: &World) -> melon_core::Result<()> { Ok(()) }
}

/// Nothing but air where there is no save. The world only looks for a missing chunk if it could make one.
struct Nothing;
impl Generator for Nothing {
    fn generate(&self, cx: i32, cz: i32) -> Chunk { Chunk::new(cx, cz) }
    fn populate(&self, _: &mut World, _: i32, _: i32) {}
    fn climate(&self, _: i32, _: i32) -> Climate { Climate { snows: false, rains: true } }
    fn lights_new_chunks(&self) -> bool { false }
}

struct Probe {
    world: World,
    name: String,
    area: [i32; 6],
    last: Option<Vec<(u8, u8)>>,
    tick: i32,
    /// Script number to entity ID.
    entities: BTreeMap<i32, i32>,
    /// Things to report that are not world events, in with those that came before them.
    log: Vec<String>,
    /// Run whole game ticks with light.
    full: bool,
    away: Away,
    /// The chunk everything lies around.
    origin: (i32, i32),
}

fn bits(v: f64) -> String { format!("{:x}", v.to_bits()) }
fn bits32(v: f32) -> String { format!("{:x}", v.to_bits()) }

fn entity(kind: EntityKind, at: (f64, f64, f64)) -> Entity {
    let mut e = Entity::new(kind);
    e.set_position(at.0, at.1, at.2);
    e
}

fn vec(x: f64, y: f64, z: f64) -> String { format!("{} {} {}", bits(x), bits(y), bits(z)) }

fn describe(e: &Entity) -> String {
    let kind = match &e.kind {
        EntityKind::Item(i) => format!("item {} {} {} {}", i.stack.id, i.stack.count, i.stack.damage, i.pickup_delay),
        EntityKind::PrimedTnt(t) => format!("tnt {}", t.fuse),
        EntityKind::FallingSand(f) => format!("falling {}", f.block_id),
        EntityKind::Arrow(_) => "arrow".into(),
        EntityKind::Snowball(_) => "snowball".into(),
        EntityKind::Egg(_) => "egg".into(),
        kind => format!("mob {}", kind.save_name().unwrap_or("?")),
    };
    format!("{kind} {} {} {} {}", vec(e.x, e.y, e.z), vec(e.motion_x, e.motion_y, e.motion_z), bits32(e.yaw), bits32(e.pitch))
}

/// A player holding `item`, for clicks.
fn hand(item: i32) -> Entity {
    let mut e = new_player("p");
    if item != 0 { e.player_mut().inventory.set_selected(Some(ItemStack::new(item as i16, 1, 0))); }
    e
}

fn mob(at: (f64, f64, f64)) -> Entity {
    let mut e = new_mob(EntityKind::Pig(Default::default()));
    e.set_position(at.0, at.1, at.2);
    e
}

impl Probe {
    fn new(name: &str) -> Self {
        let mut world = World::with_seed(0);
        world.weather = Default::default();
        world.tick_seed = JavaRandom::new(0).next_i32();
        world.cave_sound_wait = 12000;
        (world.spawn_hostile, world.spawn_peaceful) = (false, false);
        for cx in -4..8 { for cz in -4..8 { world.put_chunk(Chunk::new(cx, cz)); } }
        world.rand = JavaRandom::new(0);
        redstone::reset_shared_state();
        pistons::reset_shared_state();
        glue::seed_block_rand(0);
        unseeded::reset(0);
        Self { world, name: name.into(), area: [0; 6], last: None, tick: 0, entities: BTreeMap::new(), log: Vec::new(), full: false, away: Away::default(), origin: (0, 0) }
    }

    fn cells(&self) -> Vec<(i32, i32, i32)> {
        let [x0, y0, z0, x1, y1, z1] = self.area;
        (x0..=x1).flat_map(|x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| (x, y, z)))).collect()
    }

    fn step(&mut self) {
        if self.full {
            self.world.update_entities();
            self.world.tick();
            self.world.finish_lighting();
            return;
        }
        self.world.tick_tile_entities();
        self.world.time += 1;
        self.world.run_scheduled_ticks(false);
    }

    fn events(&mut self) -> Vec<String> {
        let world = &mut self.world;
        let events = world.drain_events();
        let mut returned = std::mem::take(&mut self.away.0.lock().unwrap().returned).into_iter();
        let mut out: Vec<Option<String>> = Vec::new();
        for e in events {
            // What came back with its chunk is announced right before the chunk. The oracle lists only what is new.
            if let Event::ChunkLoaded { .. } = e {
                let n = out.len() - returned.next().unwrap_or(0);
                out.truncate(n);
                continue;
            }
            out.push(Self::word(world, e));
        }
        out.into_iter().flatten().collect()
    }

    fn word(world: &World, e: Event) -> Option<String> {
        Some(match e {
            Event::Sound { name, x, y, z, volume, pitch } =>
                format!("snd {name} {} {} {} {} {}", bits(x), bits(y), bits(z), bits32(volume), bits32(pitch)),
            Event::Aux { kind, x, y, z, data, .. } => format!("aux {kind} {x} {y} {z} {data}"),
            // No action replaces its own block, but later events of the tick may, so read the ID the event carries.
            Event::BlockAction { x, y, z, a, b } => format!("act {x} {y} {z} {a} {b}"),
            Event::Particle { name, x, y, z, vx, vy, vz } => format!("par {name} {} {}", vec(x, y, z), vec(vx, vy, vz)),
            Event::EntityAdded { id } => describe(world.entity(id)?),
            _ => return None,
        })
    }

    fn report(&mut self, out: &mut String) {
        let cells = self.cells();
        let now: Vec<_> = cells.iter().map(|&(x, y, z)| (self.world.block_id(x, y, z), self.world.block_meta(x, y, z))).collect();
        let changed: Vec<String> = cells.iter().enumerate()
            .filter(|(i, _)| match &self.last { Some(l) => l[*i] != now[*i], None => now[*i] != (0, 0) })
            .map(|(i, (x, y, z))| format!("[{x},{y},{z},{},{}]", now[i].0, now[i].1)).collect();
        self.last = Some(now);
        let mut events = std::mem::take(&mut self.log);
        events.extend(self.events());
        let events: Vec<String> = events.iter().map(|e| format!("\"{e}\"")).collect();
        // One that was killed after its own turn stays in the world until the next tick.
        let places: Vec<String> = self.entities.iter().filter_map(|(n, id)| {
            self.world.entity(*id).map(|e| format!("\"{n} {}\"", vec(e.x, e.y, e.z)))
        }).collect();
        let mut more = String::new();
        if self.full {
            let mut light = 0i64;
            for &(x, y, z) in &cells {
                let at = |kind| self.world.light(kind, x, y, z) as i64;
                light = light.wrapping_mul(31).wrapping_add(at(LightKind::Sky) * 16 + at(LightKind::Block));
            }
            more = format!(",\"l\":\"{light:x} {} {}\"", self.world.tick_seed, self.world.entities.len());
        }
        let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"d\":[{}],\"r\":\"{:x}\",\"e\":[{}],\"p\":[{}]{more}}}", self.name, self.tick,
            changed.join(","), self.world.rand.clone().next_long(), events.join(","), places.join(","));
    }

    fn power(&self, out: &mut String) {
        let w = &self.world;
        let mut s = String::new();
        for (x, y, z) in self.cells() {
            let id = w.block_id(x, y, z);
            let mut m = 0;
            for side in 0..6u8 {
                m |= (redstone::is_providing_strong_power(w, x, y, z, id, side) as u32) << side;
                m |= (redstone::power_from(w, x, y, z, side) as u32) << (6 + side);
                m |= (redstone::is_providing_weak_power(w, x, y, z, id, side) as u32) << (14 + side);
            }
            m |= (redstone::is_strongly_powered(w, x, y, z) as u32) << 12;
            m |= (redstone::is_powered(w, x, y, z) as u32) << 13;
            let _ = write!(s, "{m:x} ");
        }
        let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"power\":\"{s}\"}}", self.name, self.tick);
    }

    fn boxes(&self, out: &mut String) {
        let mut s = String::new();
        for (x, y, z) in self.cells() {
            if self.world.block_id(x, y, z) != pistons::MOVING_BLOCK { continue; }
            match pistons::moving_collision_box(&self.world, x, y, z) {
                None => s.push_str("none "),
                Some(b) => for v in [b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z] { let _ = write!(s, "{} ", bits(v)); },
            }
            if !self.world.tile_entities.moving(&(x, y, z)).is_some_and(|m| m.block != 0 && m.block != pistons::MOVING_BLOCK) { continue; }
            let b = block::shape::render_bounds(&self.world, BlockPos::new(x, y, z));
            for v in [b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z] { let _ = write!(s, "{} ", bits32(v as f32)); }
        }
        let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"boxes\":\"{s}\"}}", self.name, self.tick);
    }

    fn flow(&self, out: &mut String) {
        let mut s = String::new();
        for (x, y, z) in self.cells() {
            let Some(f) = fluids::Fluid::of(self.world.block_id(x, y, z)) else { continue };
            let v = fluids::flow_vector(&self.world, x, y, z, f);
            let _ = write!(s, "{} {} {} {} ", bits(v.x), bits(v.y), bits(v.z), bits(fluids::flow_angle(&self.world, x, y, z, f)));
        }
        let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"flow\":\"{s}\"}}", self.name, self.tick);
    }

    fn place(&mut self, x: i32, y: i32, z: i32, id: u8, face: u8, yaw: f32) {
        let w = &mut self.world;
        if !w.look(|w| redstone_replaceable(w.block_id(x, y, z)) && block::can_place_on_face(w, x, y, z, id, face)) { return; }
        if w.block_id(x, y, z) == id || !w.set_block_id_notify(x, y, z, id) { return; }
        let mut placer = mob((x as f64 + 0.5, y as f64, z as f64 + 0.5));
        placer.yaw = yaw;
        block::on_placed_on_face(w, x, y, z, id, face);
        if pistons::is_piston(id) { return w.set_meta_notify(x, y, z, face); }
        block::on_placed_by(w, x, y, z, id, &placer);
    }

    fn put_entity(&mut self, n: i32, kind: &str, at: (f64, f64, f64)) {
        if let Some(id) = self.entities.remove(&n) {
            if kind == "body" { self.world.entity_mut(id).unwrap().dead = true; } else { self.world.remove_entity(id); }
            self.world.sweep_dead_entities();
        }
        let e = match kind {
            "item" => Entity::new_item(at.0, at.1, at.2, ItemStack::new(1, 1, 0)),
            "player" => {
                let mut e = new_player("p");
                e.set_position(at.0, at.1, at.2);
                e
            }
            "mob" => mob(at),
            "cart" => entity(EntityKind::Minecart(Default::default()), at),
            _ => return,
        };
        let id = self.world.spawn_entity(e);
        self.world.events.retain(|e| *e != Event::EntityAdded { id });
        self.entities.insert(n, id);
    }

    /// Report what a click opened after what it did.
    fn after_click(&mut self, who: &Entity) {
        let events = self.events();
        self.log.extend(events);
        let at = |p: BlockPos| format!("{} {} {}", p.x, p.y, p.z);
        self.log.extend(who.player().window.iter().map(|window| match window.at {
            Screen::Workbench(p) => format!("open workbench {}", at(p)),
            Screen::Furnace(p) => format!("open furnace {}", at(p)),
            Screen::Dispenser(p) => format!("open dispenser {}", at(p)),
            Screen::Chest(p) => format!("open chest {}", at(p)),
            Screen::LargeChest(a, b) => format!("open chest {} {}", at(a), at(b)),
            // No block opens these.
            Screen::Inventory | Screen::Cart(_) => "open something else".into(),
        }));
    }

    /// Put every chunk in again, one by one, giving each its first light as a new chunk gets it.
    fn light(&mut self) {
        self.full = true;
        let (ox, oz) = self.origin;
        let mut old: BTreeMap<(i32, i32), Chunk> = self.world.chunks.drain().collect();
        let mut add = |mut chunk: Chunk, needs_sky_light| {
            chunk.populated = true;
            self.world.insert_loaded(ChunkBundle { chunk, entities: Vec::new(), tile_entities: Vec::new(), needs_sky_light });
        };
        for x in -11..12 { for z in -11..12 {
            if old.contains_key(&(ox + x, oz + z)) { continue; }
            // Empty and bright, and there because random ticks reach nine chunks out, from a player up to two chunks off.
            let mut chunk = Chunk::new(ox + x, oz + z);
            chunk.sky_light = NibbleArray::from_raw(vec![255; 16384]);
            chunk.height_map.fill(0);
            add(chunk, false);
        } }
        for x in -4..8 { for z in -4..8 {
            if let Some(chunk) = old.remove(&(ox + x, oz + z)) { add(chunk, true); }
        } }
        self.world.finish_lighting();
        self.world.drain_events();
    }

    fn run(&mut self, p: &[&str], out: &mut String) {
        let n = |i: usize| p.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let (x, y, z) = (n(1), n(2), n(3));
        // The game looks at a block before it does something with it.
        let at_block = p.len() > 3 && !["ent", "box", "ray", "unload", "load"].contains(&p[0]);
        let here = if at_block { self.world.look(|w| w.block_id(x, y, z)) } else { 0 };
        let w = &mut self.world;
        let f = |i: usize| p.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        match p[0] {
            "seed" => w.rand = JavaRandom::new(p[1].parse().unwrap()),
            "origin" => {
                self.origin = (x, y);
                w.chunks.drain().for_each(drop);
                for cx in -4..8 { for cz in -4..8 { w.put_chunk(Chunk::new(x + cx, y + cz)); } }
            }
            "nether" => w.set_dimension(-1),
            "storm" => {
                let s = &mut w.weather;
                (s.rain_strength, s.prev_rain_strength, s.thunder_strength, s.prev_thunder_strength) = (1.0, 1.0, 1.0, 1.0);
                (s.raining, s.thundering, s.rain_time, s.thunder_time) = (true, true, 6000, 6000);
            }
            "box" => self.area = [1, 2, 3, 4, 5, 6].map(n),
            "init" => {
                let c = w.get_or_create_chunk(x >> 4, z >> 4);
                let (lx, y, lz) = ((x & 15) as usize, y as usize, (z & 15) as usize);
                c.blocks[lx << 11 | lz << 7 | y] = n(4) as u8;
                c.data.set(lx, y, lz, n(5) as u8);
            }
            "raw" => { w.set_block_raw(x, y, z, n(4) as u8, n(5) as u8); }
            "set" => { w.set_block_notify(x, y, z, n(4) as u8, n(5) as u8); }
            "place" => self.place(x, y, z, n(4) as u8, n(5) as u8, n(6) as f32),
            "use" | "hit" | "dig" if here == 0 => {}
            "use" => {
                let mut who = hand(n(4));
                block::on_activated(w, x, y, z, here, &mut who);
                self.after_click(&who);
            }
            "hit" => {
                let mut who = hand(n(4));
                block::on_clicked(w, x, y, z, here, &mut who);
                self.after_click(&who);
            }
            "dig" => {
                let meta = w.block_meta(x, y, z);
                if w.set_block_id_notify(x, y, z, 0) { block::on_broken(w, x, y, z, here, meta); }
            }
            "put" => if let Some(store) = w.tile_entity_mut(x, y, z).and_then(|t| t.storage_mut()) {
                let slot = n(4) as usize;
                if slot < store.len() { store.set(slot, Some(ItemStack::new(n(5) as i16, n(6) as i8, n(7) as i16))); }
            },
            "spawner" => if let Some(TileEntity::MobSpawner(s)) = w.tile_entity_mut(x, y, z) {
                (s.mob, s.delay) = (p[4].into(), n(5));
            },
            "ray" => {
                let hit = w.look(|w| w.ray_trace(Vec3d::new(f(1), f(2), f(3)), Vec3d::new(f(4), f(5), f(6)), n(7) == 1, n(8) == 1));
                let text = hit.map_or("none".into(), |h| format!("{} {} {} {} {}", h.x, h.y, h.z, h.face, vec(h.pos.x, h.pos.y, h.pos.z)));
                let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"ray\":\"{text}\"}}", self.name, self.tick);
            }
            "display" => w.display_ticks(x, y, z),
            "unload" if self.away.has((x, y)) => {}
            "load" if !self.away.has((x, y)) => {}
            "lazy" => {
                w.store = Some(Box::new(self.away.clone()));
                w.generator = Some(Arc::new(Nothing));
            }
            "unload" => {
                let events = self.events();
                self.log.extend(events);
                let w = &mut self.world;
                let record = chunk_to_record(w, &w.chunks[&(x, y)]);
                w.unload_chunk(x, y);
                self.away.put((x, y), record);
            }
            "load" => {
                let bundle = self.away.take((x, y)).expect("an unloaded chunk");
                let known = w.events.len();
                w.insert_loaded(bundle);
                w.events.truncate(known);
            }
            "full" => self.light(),
            "remote" => w.remote = true,
            "btick" => block::update_tick(w, x, y, z, here),
            "ent" => {
                self.put_entity(n(1), p[2], (f(3), f(4), f(5)));
            }
            "touch" => {
                if let Some(&id) = self.entities.get(&n(4)) {
                    let mut e = self.world.entity(id).unwrap().clone();
                    block::on_entity_collide(&mut self.world, x, y, z, here, &mut e);
                }
            }
            "tick" => {
                for _ in 0..n(1) { self.report(out); self.step(); self.tick += 1; }
                self.report(out);
            }
            "power" => self.power(out),
            "flow" => self.flow(out),
            "boxes" => self.boxes(out),
            other => panic!("unknown command {other}"),
        }
    }
}

/// What a placed block may overwrite.
fn redstone_replaceable(id: u8) -> bool { matches!(id, 0 | 8..=11 | 51 | 78) }

fn main() {
    // The oracle turns fancy graphics on, as the client does once a world is shown.
    melon_core::block::set_fancy_leaves(true);
    let mut out = String::new();
    let mut probe = Probe::new("");
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let p: Vec<&str> = line.split_whitespace().collect();
        match p.as_slice() {
            [] => {}
            ["case", name] => probe = Probe::new(name),
            p => probe.run(p, &mut out),
        }
    }
    std::io::stdout().write_all(out.as_bytes()).unwrap();
}
