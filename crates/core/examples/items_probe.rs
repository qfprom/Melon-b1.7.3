//! Probe for the item harnesses. Reads the case lines of `ItemsOracle.java` and prints the same JSON.
//! `use` cases carry one more token: the block facts the oracle reported.
use melon_core::container::{Container, ContainerHost, ContainerKind, DoubleChest, NoStorage, Storage};
use melon_core::furnace::Furnace;
use melon_core::item::*;
use melon_core::java_random::JavaRandom;
use melon_core::stats::{self, StatId};
use melon_core::tile_entity::{Chest, Dispenser};
use std::cell::RefCell;
use std::collections::HashMap;

fn main() {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let p: Vec<&str> = line.split_whitespace().collect();
        let out = match p.first() {
            Some(&"blocks") => blocks(),
            Some(&"use") => use_item(&p),
            Some(&"strike") => strike(&p),
            Some(&"click") => click(&p),
            Some(&"inv") => inventory(&p),
            Some(&"furnace") => furnace(&p),
            Some(&"dispense") => dispense(&p),
            Some(&"map") => map(&p),
            Some(&"mapnet") => map_packets(&p),
            _ => continue,
        };
        println!("{out}");
    }
}

fn num<T: std::str::FromStr>(s: &str) -> T { s.parse().ok().unwrap_or_else(|| panic!("bad number {s}")) }
fn show(s: Option<ItemStack>) -> String { s.map_or("null".into(), |s| format!("[{},{},{}]", s.id, s.count, s.damage)) }
fn list(items: impl IntoIterator<Item = String>) -> String { format!("[{}]", items.into_iter().collect::<Vec<_>>().join(",")) }
fn stack(s: &str) -> Option<ItemStack> {
    let p: Vec<&str> = s.split(':').collect();
    (s != "-").then(|| ItemStack::new(num(p[0]), num(p[1]), num(p[2])))
}

fn blocks() -> String {
    let real = |id: &u8| !matches!(id, 0 | 97..);
    list((0..=255u8).filter(real).map(|id| {
        let (name, volume, pitch) = step_sound(id);
        format!("[{id},{},{},\"{name}\",{volume:?},{pitch:?},{}]", solid_material(id), normal_cube(id), map_color(id))
    }))
}

#[derive(Default)]
struct Mock {
    cells: HashMap<(i32, i32, i32), (u8, u8)>,
    floor: i32,
    base: u8,
    remote: bool,
    boils: bool,
    buildable: bool,
    ray: Option<RayTarget>,
    hook: Option<i16>,
    facts: Vec<Vec<i32>>,
    item_rand: Option<JavaRandom>,
    world_rand: Option<JavaRandom>,
    next_map: i16,
    log: RefCell<Vec<String>>,
}

impl Mock {
    fn say(&self, entry: String) { self.log.borrow_mut().push(format!("[{entry}]")); }
    fn take_log(&self) -> String { list(self.log.take()) }
}

impl ItemWorld for Mock {
    fn remote(&self) -> bool { self.remote }
    fn water_boils(&self) -> bool { self.boils }
    fn block(&self, x: i32, y: i32, z: i32) -> u8 { self.cells.get(&(x, y, z)).map_or(if y <= self.floor { self.base } else { 0 }, |c| c.0) }
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 { self.cells.get(&(x, y, z)).map_or(0, |c| c.1) }
    fn solid_material(&self, id: u8) -> bool { solid_material(id) }
    fn normal_cube(&self, x: i32, y: i32, z: i32) -> bool { normal_cube(self.block(x, y, z)) }
    fn can_place_at(&self, id: u8, x: i32, y: i32, z: i32) -> bool { self.facts.contains(&vec![id as i32, x, y, z]) }
    fn can_build(&self, id: u8, x: i32, y: i32, z: i32, side: u8) -> bool {
        self.say(format!("\"can_build\",{id},{x},{y},{z},{side}"));
        self.buildable
    }
    fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) -> bool {
        self.say(format!("\"set\",{x},{y},{z},{id},{meta}"));
        self.cells.insert((x, y, z), (id, meta));
        true
    }
    fn set_block_id(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        self.say(format!("\"setid\",{x},{y},{z},{id}"));
        self.cells.insert((x, y, z), (id, 0));
        true
    }
    fn placed(&mut self, _x: i32, _y: i32, _z: i32, _id: u8, _side: u8) {}
    fn pause_updates(&mut self, _paused: bool) {}
    fn notify_neighbors(&mut self, x: i32, y: i32, z: i32, id: u8) { self.say(format!("\"notify\",{x},{y},{z},{id}")); }
    fn ray(&self, a: [f64; 3], b: [f64; 3], liquids: bool) -> Option<RayTarget> {
        self.say(format!("\"ray\",{:?},{:?},{:?},{:?},{:?},{:?},{liquids}", a[0], a[1], a[2], b[0], b[1], b[2]));
        self.ray
    }
    fn block_sound(&self, id: u8) -> (&'static str, f32, f32) { step_sound(id) }
    fn sound(&mut self, x: f64, y: f64, z: f64, name: &'static str, volume: f32, pitch: f32) {
        self.say(format!("\"sound\",\"{name}\",{x:?},{y:?},{z:?},{volume:?},{pitch:?}"));
    }
    fn aux(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) { self.say(format!("\"aux\",{kind},{x},{y},{z},{data}")); }
    fn particle(&mut self, name: &'static str, _x: f64, _y: f64, _z: f64) { self.say(format!("\"particle\",\"{name}\"")); }
    fn item_rand(&mut self) -> &mut JavaRandom { self.item_rand.as_mut().unwrap() }
    fn world_rand(&mut self) -> &mut JavaRandom { self.world_rand.as_mut().unwrap() }
    fn loose_random(&mut self) -> f64 { 0.0 }
    fn spawn(&mut self, what: ItemSpawn) {
        self.say(match what {
            ItemSpawn::Arrow => "\"spawn\",\"arrow\"".into(),
            ItemSpawn::Snowball => "\"spawn\",\"snowball\"".into(),
            ItemSpawn::Egg => "\"spawn\",\"egg\"".into(),
            ItemSpawn::FishHook => "\"spawn\",\"hook\"".into(),
            ItemSpawn::Boat { x, y, z } => format!("\"spawn\",\"boat\",{x:?},{y:?},{z:?}"),
            ItemSpawn::Minecart { x, y, z, kind } => format!("\"spawn\",\"minecart\",{x:?},{y:?},{z:?},{kind}"),
        });
    }
    fn hang_painting(&mut self, x: i32, y: i32, z: i32, direction: u8) -> bool {
        let fits = self.facts.contains(&vec![0]);
        if fits && !self.remote { self.say(format!("\"painting\",{x},{y},{z},{direction}")); }
        fits
    }
    fn reel_in(&mut self) -> Option<i16> {
        if self.hook.is_some() { self.say("\"reel\"".into()); }
        self.hook
    }
    fn edit_sign(&mut self, x: i32, y: i32, z: i32) { self.say(format!("\"sign\",{x},{y},{z}")); }
    fn insert_record(&mut self, x: i32, y: i32, z: i32, item: i16) { self.say(format!("\"record\",{x},{y},{z},{item}")); }
    fn grow_sapling(&mut self, x: i32, y: i32, z: i32) { self.say(format!("\"grow\",{x},{y},{z}")); }
    fn ripen_crops(&mut self, x: i32, y: i32, z: i32) { self.say(format!("\"ripen\",{x},{y},{z}")); }
    fn swing(&mut self) { self.say("\"swing\"".into()); }
    fn heal(&mut self, amount: i32) { self.say(format!("\"heal\",{amount}")); }
    fn add_stat(&mut self, stat: StatId, amount: i32) { self.say(format!("\"stat\",{stat},{amount}")); }
}

impl ContainerHost for Mock {
    fn drop_stack(&mut self, s: ItemStack) { self.say(format!("\"drop\",{},{},{}", s.id, s.count, s.damage)); }
    fn add_stat(&mut self, stat: StatId, amount: i32) { ItemWorld::add_stat(self, stat, amount); }
    fn new_map(&mut self) -> i16 {
        self.next_map += 1;
        self.next_map - 1
    }
}

fn use_item(p: &[&str]) -> String {
    let f = |i: usize| num::<f64>(p[i]);
    let g = |i: usize| num::<f32>(p[i]);
    let user = ItemUser {
        x: f(11), y: f(12), z: f(13), prev_x: f(14), prev_y: f(15), prev_z: f(16),
        yaw: g(17), pitch: g(18), prev_yaw: g(19), prev_pitch: g(20), y_offset: g(21),
    };
    let ray: Vec<i32> = p[9].split(',').filter_map(|v| v.parse().ok()).collect();
    let (x, y, z, side) = (num(p[22]), num::<i32>(p[23]), num(p[24]), num(p[25]));
    let cells = p[27].split(';').filter(|c| *c != "-").map(|c| {
        let v: Vec<i32> = c.split(',').map(num).collect();
        ((v[0], v[1], v[2]), (v[3] as u8, v[4] as u8))
    });
    let mut w = Mock {
        cells: cells.collect(),
        floor: y,
        base: num(p[26]),
        remote: p[4] == "1",
        boils: p[5] == "1",
        buildable: p[8] == "1",
        ray: (ray.len() == 4).then(|| RayTarget { x: ray[0], y: ray[1], z: ray[2], side: ray[3] as u8 }),
        hook: p[10].parse().ok(),
        facts: p[28].split(']').map(|t| t.trim_matches(|c| c == ',' || c == '[').split(',').filter_map(|v| v.parse().ok()).collect()).collect(),
        item_rand: Some(JavaRandom::new(num(p[6]))),
        world_rand: Some(JavaRandom::new(num(p[7]))),
        ..Default::default()
    };
    let mut inv = Inventory::new();
    inv.slots[0] = stack(p[2]);
    inv.slots[5] = stack(p[3]);
    let done = if p[1] == "block" {
        use_on_block(&mut w, &user, inv.slots[0].as_mut().unwrap(), x, y, z, side)
    } else {
        use_on_air(&mut w, &user, &mut inv)
    };
    format!("{{\"done\":{done},\"held\":{},\"arrows\":{},\"log\":{}}}", show(inv.slots[0]), show(inv.slots[5]), w.take_log())
}

fn strike(p: &[&str]) -> String {
    let mut w = Mock::default();
    let mut held = stack(p[2]).unwrap();
    let flag = p[4] == "1";
    let mut target = match p[3] {
        "pig" => UseTarget::Pig { saddled: flag },
        "sheep" => UseTarget::Sheep { sheared: flag, color: num(p[5]) },
        _ => UseTarget::Other,
    };
    let new = match p[1] {
        "use" => use_on_entity(&mut held, target),
        "hit" => hit_entity(&mut |s| ItemWorld::add_stat(&mut w, s, 1), &mut held, target),
        _ => { hit_block(&mut |s| ItemWorld::add_stat(&mut w, s, 1), &mut held, num(p[6])); None }
    };
    target = new.unwrap_or(target);
    let state = match target {
        UseTarget::Pig { saddled } => saddled.to_string(),
        UseTarget::Sheep { color, .. } => color.to_string(),
        UseTarget::Other => "null".into(),
    };
    format!("{{\"held\":{},\"target\":{state},\"log\":{}}}", show(Some(held)), w.take_log())
}

fn click(p: &[&str]) -> String {
    let (mut chest, mut second, mut dispenser, mut furnace) = (Chest::default(), Chest::default(), Dispenser::default(), Furnace::default());
    let mut none = NoStorage;
    let mut pair;
    let (kind, block): (_, &mut dyn Storage) = match p[1] {
        "player" => (ContainerKind::Player, &mut none),
        "workbench" => (ContainerKind::Workbench, &mut none),
        "chest" => (ContainerKind::Chest { rows: 3 }, &mut chest),
        "double" => {
            pair = DoubleChest(&mut chest, &mut second);
            (ContainerKind::Chest { rows: 6 }, &mut pair)
        }
        "furnace" => (ContainerKind::Furnace, &mut furnace),
        _ => (ContainerKind::Dispenser, &mut dispenser),
    };
    let mut window = Container::new(kind);
    let mut inv = Inventory { held: stack(p[2]), ..Default::default() };
    for s in p[3].split(',').filter(|s| *s != "-") {
        let (slot, content) = s.split_once('=').unwrap();
        window.put(num(slot), stack(content), &mut inv, block);
    }
    let mut host = Mock::default();
    list(p[4].split(',').map(|action| {
        let mut result = None;
        if action == "close" {
            window.close(&mut inv, &mut host);
        } else {
            let a: Vec<&str> = action.split(':').collect();
            result = window.click(num(a[0]), num(a[1]), a[2] == "1", &mut inv, block, &mut host);
        }
        let slots = list((0..window.slot_count()).map(|i| show(window.get(i, &inv, block))));
        format!("[{},{},{slots},{}]", show(result), show(inv.held), host.take_log())
    }))
}

fn inventory(p: &[&str]) -> String {
    let mut inv = Inventory::new();
    for (i, s) in p[1].split(',').enumerate() { inv.set(i, stack(s)); }
    list(p[2..].iter().map(|op| {
        let a: Vec<&str> = op.split('=').collect();
        let mut log = Vec::new();
        let result = match a[0] {
            "add" => {
                let mut s = stack(a[1]).unwrap();
                let taken = inv.add_stack(&mut s);
                format!("{taken},{}", s.count)
            }
            "consume" => inv.consume(num(a[1])).to_string(),
            "wear" => {
                log = inv.damage_armor(num(a[1])).into_iter().filter_map(stats::broken).map(|s| format!("[\"stat\",{s},1]")).collect();
                "null".into()
            }
            "scroll" => { inv.scroll(num(a[1])); "null".into() }
            "pick" => { inv.select_item(num(a[1])); "null".into() }
            "take" => show(inv.take(num(a[1]), num(a[2]))),
            "block" => {
                // Materials that need no tool are the block's business, so the runner only asks about others.
                let block = num(a[1]);
                format!("{},{},{}", inv.dig_speed(block).to_bits(), inv.can_harvest(block), inv.attack_damage())
            }
            _ => "null".into(),
        };
        format!("[[{result}],{},{},{},{}]", inv.selected, inv.armor_value(), list((0..40).map(|i| show(inv.get(i)))), list(log))
    }))
}

fn furnace(p: &[&str]) -> String {
    let mut f = Furnace::default();
    for i in 0..3 { f.set(i, stack(p[3 + i])); }
    let mut block = 61;
    list((0..num::<usize>(p[2])).map(|tick| {
        for e in p.get(6).into_iter().flat_map(|e| e.split(',')) {
            let (at, edit) = e.split_once(':').unwrap();
            if num::<usize>(at) == tick { f.set(num(&edit[..1]), stack(&edit[2..])); }
        }
        let step = f.step(p[1] == "1");
        if let Some(lit) = step.lit { block = if lit { 62 } else { 61 }; }
        let state = format!("{},{},{},{},{block},3,{}", f.burn, f.burn_total, f.cook, step.changed, f.slots.map(show).join(","));
        // Reading the fire gauge can change the total, as in the jar, so it comes last.
        format!("[{state},{},{}]", f.cook_scaled(24), f.burn_scaled(12))
    }))
}

fn dispense(p: &[&str]) -> String {
    let mut rand = JavaRandom::new(num(p[1]));
    let mut d = Dispenser::default();
    for (i, s) in p[3].split(',').enumerate() { d.set(i, stack(s)); }
    let mut out: Vec<String> = (0..num::<usize>(p[2])).map(|_| show(d.take_random(&mut rand))).collect();
    out.extend(d.slots.map(show));
    list(out)
}

/// The made-up land of `ItemsChunk` in the oracle.
struct Land { seed: i32, dimension: i32 }

impl Land {
    fn mix(&self, x: i32, y: i32, z: i32) -> i32 {
        let h = x.wrapping_mul(73428767) ^ y.wrapping_mul(912931) ^ z.wrapping_mul(42317861) ^ self.seed.wrapping_mul(19349663);
        let h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
        (h ^ ((h as u32) >> 16) as i32) & 0x7fffffff
    }
}

impl MapTerrain for Land {
    fn dimension(&self) -> i32 { self.dimension }
    fn no_sky(&self) -> bool { self.dimension == -1 }
    fn height(&self, x: i32, z: i32) -> i32 {
        if self.mix(x, 2, z) % 97 == 0 { return 0; }
        30 + self.mix(x >> 3, 0, z >> 3) % 24 + self.mix(x, 1, z) % 3
    }
    fn block(&self, x: i32, y: i32, z: i32) -> u8 {
        let top = self.height(x, z);
        if y < 0 || y >= top { return 0; }
        if y < 5 { return 7; }
        if self.mix(x >> 3, 3, z >> 3) % 3 == 0 { return if y > top - 2 - self.mix(x >> 2, 4, z >> 2) % 12 { 9 } else { 12 }; }
        if y > top - 4 { (self.mix(x >> 1, y, z >> 1) % 97) as u8 } else { 1 }
    }
}

/// Map packets and drawn maps on a client: `p<id>.<bytes in hex>` or `d<id>`.
fn map_packets(p: &[&str]) -> String {
    let mut store = MapStore::default();
    let java_hash = |values: &mut dyn Iterator<Item = i32>| values.fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(v));
    list(p[2].split(',').map(|step| {
        let mut shown = -1;
        if let Some(packet) = step.strip_prefix('p') {
            let (id, hex) = packet.split_once('.').expect("id.hex");
            let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex")).collect();
            store.received(num(id)).apply_packet(&bytes);
        } else {
            let mut item = ItemStack::new(358, 1, num(&step[1..]));
            store.of(&mut item, (-37, 81), num(p[1]));
            shown = item.damage;
        }
        let mut ids: Vec<i16> = store.maps.keys().copied().collect();
        ids.sort_unstable();
        let maps = list(ids.iter().map(|id| {
            let m = &store.maps[id];
            let markers = list(m.markers.iter().map(|k| format!("[{},{},{},{}]", k.kind, k.x, k.z, k.turn)));
            let pixels = java_hash(&mut m.pixels.iter().map(|&v| v as i8 as i32));
            format!("[{id},{},{},{},{},{markers},{pixels}]", m.center_x, m.center_z, m.scale, m.dimension)
        }));
        format!("[{shown},{maps}]")
    }))
}

fn map(p: &[&str]) -> String {
    let mut land = Land { seed: num(p[7]), dimension: num(p[6]) };
    let mut item = ItemStack::new(358, 1, 7);
    let mut store = MapStore::default();
    match p[1] {
        "have" => {
            let mut map = MapData::new(num(p[2]), num(p[3]), num(p[5]));
            map.scale = num(p[4]);
            store.maps.insert(7, map);
        }
        "craft" => item.damage = store.craft(num(p[2]), num(p[3]), land.dimension),
        _ => {}
    }
    let java_hash = |values: &mut dyn Iterator<Item = i32>| values.fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(v));
    list(p[9].split(',').map(|step| {
        let s: Vec<&str> = step.split(':').collect();
        let states: Vec<Vec<&str>> = s[2].split('+').map(|q| q.split('/').collect()).collect();
        let holder = |id: i32| {
            let q = &states[id as usize];
            MapHolder { id, x: num(q[0]), z: num(q[1]), yaw: num(q[2]), dimension: num(q[3]) }
        };
        let carrier = |id: i32, _: &ItemStack| (states[id as usize][4] == "1" && states[id as usize][5] == "0").then(|| holder(id));
        let who = holder(num(s[0]));
        store.tick(&mut item, &who, (-37, 81), land.dimension, carrier);
        if s[1] == "1" { store.explore(item.damage, &mut land, &who); }
        let m = &store.maps[&item.damage];
        let markers = list(m.markers.iter().map(|k| format!("[{},{},{},{}]", k.kind, k.x, k.z, k.turn)));
        let rows = list(m.unsent_rows().map(|(_, first, last)| {
            let hash = |r: &[i16; 128]| java_hash(&mut r.iter().map(|&v| v as i32));
            hash(first).wrapping_mul(31).wrapping_add(hash(last)).to_string()
        }));
        let pixels = java_hash(&mut m.pixels.iter().map(|&v| v as i8 as i32));
        format!("[{},{},{},{},{},{},{markers},{rows},{pixels}]", item.damage, m.center_x, m.center_z, m.scale, m.dimension, m.updates)
    }))
}
