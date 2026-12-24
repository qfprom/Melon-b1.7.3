//! Replays block scripts in a Melon world and prints what changed after every tick.
//! Input and output match tools/oracle/src/CircuitOracle.java, which documents both.
use melon_core::block::{self, fluids, pistons, redstone};
use melon_core::entity::{Entity, EntityKind, ItemData};
use melon_core::events::Event;
use melon_core::item::ItemStack;
use melon_core::java_random::JavaRandom;
use melon_core::world::{Chunk, World};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};

struct Probe {
    world: World,
    name: String,
    area: [i32; 6],
    last: Option<Vec<(u8, u8)>>,
    tick: i32,
    /// Script number to entity ID.
    entities: BTreeMap<i32, i32>,
}

fn bits(v: f64) -> String { format!("{:x}", v.to_bits()) }
fn bits32(v: f32) -> String { format!("{:x}", v.to_bits()) }

fn entity(kind: EntityKind, at: (f64, f64, f64)) -> Entity {
    let mut e = Entity::new(kind);
    e.set_position(at.0, at.1, at.2);
    e
}

fn mob(at: (f64, f64, f64)) -> Entity { entity(EntityKind::Pig(Default::default()), at) }

impl Probe {
    fn new(name: &str) -> Self {
        let mut world = World::with_seed(0);
        world.rand = JavaRandom::new(0);
        for cx in -4..8 { for cz in -4..8 { world.put_chunk(Chunk::new(cx, cz)); } }
        world.rand = JavaRandom::new(0);
        redstone::reset_shared_state();
        pistons::reset_shared_state();
        Self { world, name: name.into(), area: [0; 6], last: None, tick: 0, entities: BTreeMap::new() }
    }

    fn cells(&self) -> Vec<(i32, i32, i32)> {
        let [x0, y0, z0, x1, y1, z1] = self.area;
        (x0..=x1).flat_map(|x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| (x, y, z)))).collect()
    }

    fn step(&mut self) {
        pistons::tick_moving_blocks(&mut self.world);
        self.world.time += 1;
        self.world.run_scheduled_ticks(false);
    }

    fn events(&mut self) -> Vec<String> {
        let world = &mut self.world;
        let events = world.drain_events();
        events.into_iter().filter_map(|e| Some(match e {
            Event::Sound { name, x, y, z, volume, pitch } =>
                format!("snd {name} {} {} {} {} {}", bits(x), bits(y), bits(z), bits32(volume), bits32(pitch)),
            Event::Aux { kind, x, y, z, data, .. } => format!("aux {kind} {x} {y} {z} {data}"),
            // No action replaces its own block, but later events of the tick may, so read the ID the event carries.
            Event::BlockAction { x, y, z, a, b } => format!("act {x} {y} {z} {a} {b}"),
            Event::EntityAdded { id } => {
                let e = world.entity(id)?;
                let at = format!("{} {} {}", bits(e.x), bits(e.y), bits(e.z));
                match &e.kind {
                    EntityKind::Item(i) => format!("item {} {} {} {at}", i.stack.id, i.stack.count, i.stack.damage),
                    EntityKind::PrimedTnt(t) => format!("tnt {} {at}", t.fuse),
                    EntityKind::FallingSand(_) => "entity ju".into(),
                    _ => return None,
                }
            }
            _ => return None,
        })).collect()
    }

    fn report(&mut self, out: &mut String) {
        let cells = self.cells();
        let now: Vec<_> = cells.iter().map(|&(x, y, z)| (self.world.block_id(x, y, z), self.world.block_meta(x, y, z))).collect();
        let changed: Vec<String> = cells.iter().enumerate()
            .filter(|(i, _)| match &self.last { Some(l) => l[*i] != now[*i], None => now[*i] != (0, 0) })
            .map(|(i, (x, y, z))| format!("[{x},{y},{z},{},{}]", now[i].0, now[i].1)).collect();
        self.last = Some(now);
        let events: Vec<String> = self.events().iter().map(|e| format!("\"{e}\"")).collect();
        let places: Vec<String> = self.entities.iter().filter_map(|(n, id)| {
            self.world.entity(*id).map(|e| format!("\"{n} {} {} {}\"", bits(e.x), bits(e.y), bits(e.z)))
        }).collect();
        let _ = writeln!(out, "{{\"c\":\"{}\",\"t\":{},\"d\":[{}],\"r\":\"{:x}\",\"e\":[{}],\"p\":[{}]}}", self.name, self.tick,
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
            if !self.world.moving_blocks.get(x, y, z).is_some_and(|m| m.id != 0 && m.id != pistons::MOVING_BLOCK) { continue; }
            let b = block::shape::render_bounds(&self.world, melon_core::BlockPos::new(x, y, z));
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
        if !redstone_replaceable(w.block_id(x, y, z)) || !block::can_place_on_face(w, x, y, z, id, face) { return; }
        if w.block_id(x, y, z) == id || !w.set_block_notify(x, y, z, id, 0) { return; }
        block::on_placed_on_face(w, x, y, z, id, face);
        if pistons::is_piston(id) { return w.set_meta_notify(x, y, z, face); }
        let mut placer = mob((x as f64 + 0.5, y as f64, z as f64 + 0.5));
        placer.yaw = yaw;
        block::on_placed_by(w, x, y, z, id, &placer);
    }

    fn put_entity(&mut self, n: i32, kind: &str, at: (f64, f64, f64)) {
        if let Some(id) = self.entities.remove(&n) {
            self.world.remove_entity(id);
            self.world.sweep_dead_entities();
        }
        let e = match kind {
            "item" => entity(EntityKind::Item(ItemData::new(ItemStack::new(1, 1, 0))), at),
            "mob" => mob(at),
            "cart" => entity(EntityKind::Minecart(Default::default()), at),
            _ => return,
        };
        let id = self.world.spawn_entity(e);
        self.world.events.retain(|e| *e != Event::EntityAdded { id });
        self.entities.insert(n, id);
    }

    fn run(&mut self, p: &[&str], out: &mut String) {
        let n = |i: usize| p.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let (x, y, z) = (n(1), n(2), n(3));
        let here = self.world.block_id(x, y, z);
        let w = &mut self.world;
        let mut nobody = Entity::default();
        match p[0] {
            "seed" => w.rand = JavaRandom::new(p[1].parse().unwrap()),
            "nether" => w.set_dimension(-1),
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
            "use" => { block::on_activated(w, x, y, z, here, &mut nobody); }
            "hit" => block::on_clicked(w, x, y, z, here, &mut nobody),
            "btick" => block::update_tick(w, x, y, z, here),
            "ent" => {
                let f = |i: usize| p.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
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
