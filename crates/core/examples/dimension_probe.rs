//! Rust side of `tools/test_dimension_parity.py`. Reads the same case lines as the Java `DimensionOracle` and
//! prints the same JSON.

use melon_core::dimension::colors::SkyState;
use melon_core::dimension::needle::{clock_target, compass_target, Needle};
use melon_core::dimension::travel::{destination, portal_pitch, PortalTimer, Teleporter, BED_BLAST_POWER};
use melon_core::dimension::{blocks, portal, Dimension, NetherGenerator, SkyGenerator};
use melon_core::entity::player::{use_bed, BedUse};
use melon_core::entity::{new_player, EntityKind};
use melon_core::game::Nether;
use melon_core::item::ItemStack;
use melon_core::java_random::JavaRandom;
use melon_core::world::{Chunk, World};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::io::{BufRead, Write as _};
use std::sync::Arc;

fn index(x: i32, y: i32, z: i32) -> usize {
    ((x & 15) << 11 | (z & 15) << 7 | y) as usize
}

fn chunk_json(c: &Chunk) -> String {
    format!(
        "{{\"cx\":{},\"cz\":{},\"blocks\":\"{}\",\"meta\":\"{}\",\"height\":\"{}\"}}",
        c.x, c.z, rle(&c.blocks), rle(c.data.as_raw()), rle(&c.height_map)
    )
}

fn ticks_json(w: &World) -> String {
    let t: Vec<_> = w.scheduled_ticks().iter().map(|t| format!("[{},{},{},{},{}]", t.x, t.y, t.z, t.id, t.time)).collect();
    format!("[{}]", t.join(","))
}

fn box_rle(lo: [i32; 3], hi: [i32; 3], at: impl Fn(i32, i32, i32) -> u8) -> String {
    let mut out = Vec::new();
    for x in lo[0]..=hi[0] {
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                out.push(at(x, y, z));
            }
        }
    }
    rle(&out)
}

fn new_world(dimension: i32, seed: i64) -> World {
    let mut w = World::with_seed(1);
    w.set_dimension(dimension);
    w.rand = JavaRandom::new(seed);
    w
}

fn rle(a: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < a.len() {
        let n = a[i..].iter().take_while(|&&b| b == a[i]).count();
        write!(s, "{}*{n},", a[i]).unwrap();
        i += n;
    }
    s
}

fn f(v: f32) -> i32 {
    v.to_bits() as i32
}

fn d(v: f64) -> i64 {
    v.to_bits() as i64
}

fn vec3(v: [f64; 3]) -> String {
    format!("[{},{},{}]", d(v[0]), d(v[1]), d(v[2]))
}

fn color(v: [f32; 3]) -> String {
    vec3(v.map(|c| c as f64))
}

/// Terrain under construction. Chunks appear on first write, as in the oracle.
#[derive(Default)]
struct Fuzz(HashMap<(i32, i32), Vec<u8>>);

impl Fuzz {
    fn set(&mut self, x: i32, y: i32, z: i32, id: u8) {
        self.0.entry((x >> 4, z >> 4)).or_insert_with(|| vec![0; 32768])[index(x, y, z)] = id;
    }

    fn terrain(&mut self, r: &mut JavaRandom, radius: i32) {
        const FILL: [u8; 10] = [87, 87, 87, 88, 13, 11, 49, 89, 1, 51];
        let style = r.next_i32_bound(4);
        let base = 5 + r.next_i32_bound(90);
        let rough = 1 + r.next_i32_bound(12);
        for x in -radius..=radius {
            for z in -radius..=radius {
                let mut top = base + r.next_i32_bound(rough);
                if style == 3 && r.next_i32_bound(3) != 0 {
                    top = 1;
                }
                for y in 0..top {
                    self.set(x, y, z, if y == 0 { 7 } else { 87 });
                }
                if style == 1 || style == 2 {
                    let ceil = 126.min(top + 1 + r.next_i32_bound(if style == 1 { 6 } else { 14 }));
                    for y in ceil..128 {
                        self.set(x, y, z, if y == 127 { 7 } else { 87 });
                    }
                }
                for _ in 0..r.next_i32_bound(3) {
                    let y = 1 + r.next_i32_bound(120);
                    self.set(x, y, z, FILL[r.next_i32_bound(10) as usize]);
                }
            }
        }
    }

    fn frame(&mut self, r: &mut JavaRandom, [x, y, z]: [i32; 3], along_x: bool, inner: u8, defects: i32) {
        let at = |i: i32| if along_x { (x + i, z) } else { (x, z + i) };
        for i in -1..=2 {
            for j in -1..=3 {
                let edge = i == -1 || i == 2 || j == -1 || j == 3;
                self.set(at(i).0, y + j, at(i).1, if edge { 49 } else { inner });
            }
        }
        for _ in 0..defects {
            let i = r.next_i32_bound(4) - 1;
            let j = r.next_i32_bound(5) - 1;
            self.set(at(i).0, y + j, at(i).1, [0, 87, 51, 49, 90][r.next_i32_bound(5) as usize]);
        }
    }

    /// Loads chunks, everything else that was built stays out of the world unless listed.
    fn load(mut self, xs: impl Iterator<Item = (i32, i32)>, dimension: i32) -> World {
        let mut w = new_world(dimension, 7);
        for (x, z) in xs {
            w.insert_generated(Chunk::from_blocks(x, z, self.0.remove(&(x, z)).unwrap_or_else(|| vec![0; 32768])));
        }
        w
    }
}

/// Things that react to a portal being built through them.
fn furnish(w: &mut World, r: &mut JavaRandom) {
    const THINGS: [u8; 12] = [54, 54, 81, 18, 17, 50, 12, 8, 39, 78, 64, 61];
    for _ in 0..120 {
        let (x, z) = (r.next_i32_bound(24) - 12, r.next_i32_bound(24) - 12);
        let mut y = r.next_i32_bound(118) + 1;
        let id = THINGS[r.next_i32_bound(12) as usize];
        while y > 1 && w.block_id(x, y - 1, z) == 0 {
            y -= 1;
        }
        if w.block_id(x, y, z) != 0 {
            continue;
        }
        if id == 81 {
            w.set_block_raw(x, y - 1, z, 12, 0);
        }
        w.set_block_raw(x, y, z, id, if id == 50 { 5 } else { 0 });
        if id == 64 {
            w.set_block_raw(x, y + 1, z, 64, 8);
        }
        if let Some(store) = w.tile_entities.get_mut(&(x, y, z)).and_then(|t| t.storage_mut()) {
            store.set(0, Some(ItemStack::new(264, 7, 0)));
            store.set(2, Some(ItemStack::new(4, 40, 0)));
        }
    }
}

fn square(lo: i32, hi: i32) -> impl Iterator<Item = (i32, i32)> {
    (lo..=hi).flat_map(move |x| (lo..=hi).map(move |z| (x, z)))
}

fn dimension(id: i32) -> Dimension {
    Dimension::from_id(id).expect("dimension id")
}

fn run(a: &[&str]) -> Option<String> {
    let int = |i: usize| a[i].parse::<i32>().unwrap();
    let long = |i: usize| a[i].parse::<i64>().unwrap();
    let float = |i: usize| a[i].parse::<f32>().unwrap();
    Some(match a[0] {
        "raw" => {
            let (cx, cz) = (int(3), int(4));
            let blocks = match dimension(int(1)) {
                Dimension::Nether => NetherGenerator::new(long(2)).generate(cx, cz),
                Dimension::Sky => SkyGenerator::new(long(2)).generate(cx, cz),
                Dimension::Overworld => return None,
            };
            let mut c = Chunk::from_blocks(cx, cz, blocks);
            if int(1) == 1 {
                c.rebuild_heights();
            }
            format!("\"chunk\":{}", chunk_json(&c))
        }
        "pop" => {
            let mut w = World::with_generator(long(1), Arc::new(Nether::new(long(1))));
            w.set_dimension(-1);
            w.rand = JavaRandom::new(long(2));
            for i in (3..a.len()).step_by(2) {
                w.load_chunk(int(i), int(i + 1));
            }
            let mut chunks: Vec<_> = w.chunks.values().collect();
            chunks.sort_by_key(|c| (c.x, c.z));
            let chunks: Vec<_> = chunks.into_iter().map(chunk_json).collect();
            format!("\"chunks\":[{}],\"ticks\":{},\"rand\":{}", chunks.join(","), ticks_json(&w), w.rand.next_i32())
        }
        "ignite" | "broken" => {
            let broken = a[0] == "broken";
            let inner = if broken { 90 } else { 0 };
            let r = &mut JavaRandom::new(long(1));
            let mut w = Fuzz::default();
            for (x, z) in square(-12, 12) {
                for y in 0..60 {
                    w.set(x, y, z, 87);
                }
            }
            let along_x = r.next_bool();
            let px = r.next_i32_bound(5) - 2;
            let py = 60 + r.next_i32_bound(3);
            let pz = r.next_i32_bound(5) - 2;
            let defects = if r.next_i32_bound(3) == 0 { 1 + r.next_i32_bound(2) } else { 0 };
            w.frame(r, [px, py, pz], along_x, inner, defects);
            if r.next_i32_bound(4) == 0 {
                let at = [px + r.next_i32_bound(5) - 2, py, pz + r.next_i32_bound(5) - 2];
                let along_x = r.next_bool();
                w.frame(r, at, along_x, inner, 0);
            }
            let mut w = w.load(square(-1, 1), -1);
            for _ in 0..if broken { 1 + r.next_i32_bound(3) } else { 1 } {
                let mut i = r.next_i32_bound(4) - 1;
                let mut j = r.next_i32_bound(5) - 1;
                if !broken {
                    i = r.next_i32_bound(2);
                    j = if r.next_i32_bound(3) == 0 { r.next_i32_bound(3) } else { 0 };
                }
                let id = if broken { [0, 0, 87, 11, 13][r.next_i32_bound(5) as usize] } else { 51 };
                let (x, z) = if along_x { (px + i, pz) } else { (px, pz + i) };
                w.set_block_id_notify(x, py + j, z, id);
            }
            format!("\"box\":\"{}\",\"ticks\":{}", box_rle([-7, 57, -7], [7, 72, 7], |x, y, z| w.block_id(x, y, z)), ticks_json(&w))
        }
        "travel" => {
            let r = &mut JavaRandom::new(long(1));
            let nether = r.next_bool();
            let mut w = Fuzz::default();
            w.terrain(r, 24);
            for _ in 0..if r.next_i32_bound(3) == 0 { 1 + r.next_i32_bound(2) } else { 0 } {
                let at = [r.next_i32_bound(40) - 20, 3 + r.next_i32_bound(100), r.next_i32_bound(40) - 20];
                let along_x = r.next_bool();
                w.frame(r, at, along_x, 90, 0);
            }
            // The oracle's chunk cache loads on demand, so the whole search area exists there.
            let mut w = w.load(square(-9, 9), if nether { -1 } else { 0 });
            furnish(&mut w, r);
            w.rand = JavaRandom::new(7);
            let ex = r.next_f64() * 12.0 - 6.0;
            let ey = r.next_i32_bound(128) as f64 + r.next_f64();
            let ez = r.next_f64() * 12.0 - 6.0;
            let mut teleporter = Teleporter::new(r.next_i32() as i64);
            let at = [ex, ey + 0.125, ez]; // the traveller is an item, 0.125 above its feet
            let feet = teleporter.arrive(&mut w, at)?;
            let (lo, hi) = ([-32, 0, -32], [31, 127, 31]);
            let world = box_rle(lo, hi, |x, y, z| w.block_id(x, y, z));
            let meta = box_rle(lo, hi, |x, y, z| w.block_meta(x, y, z));
            let heights = box_rle([-32, 0, -32], [31, 0, 31], |x, _, z| w.height(x, z) as u8);
            let mut spilled = BTreeMap::new();
            for e in &w.entities {
                let EntityKind::Item(i) = &e.kind else { continue };
                *spilled.entry(i.stack.id).or_insert(0) += i.stack.count as i32;
            }
            let spilled: Vec<_> = spilled.iter().map(|(id, n)| format!("[{id},{n}]")).collect();
            let ticks = ticks_json(&w);
            let next = teleporter.rand().next_i32();
            // The oracle gives the position back as stored minus the offset.
            let feet = [feet[0], (feet[1] + 0.125) - 0.125, feet[2]];
            format!("\"pos\":{},\"yaw\":{},\"box\":\"{world}\",\"meta\":\"{meta}\",\"height\":\"{heights}\",\"items\":[{}],\"ticks\":{ticks},\"rand\":{next},\"worldrand\":{}", vec3(feet), f(45.0), spilled.join(","), w.rand.next_i32())
        }
        "switch" => {
            let r = &mut JavaRandom::new(long(1));
            let from = r.next_i32_bound(3) - 1;
            let ex = r.next_f64() * 400.0 - 200.0;
            let ey = r.next_i32_bound(110) as f64 + r.next_f64();
            let ez = r.next_f64() * 400.0 - 200.0;
            let k = if from == -1 { 8.0 } else { 0.125 };
            let (cx, cz) = ((ex * k).floor() as i32, (ez * k).floor() as i32);
            let mut w = Fuzz::default();
            for _ in 0..2 + r.next_i32_bound(4) {
                let at = [cx + r.next_i32_bound(9) - 4, 2 + r.next_i32_bound(120), cz + r.next_i32_bound(9) - 4];
                let along_x = r.next_bool();
                w.frame(r, at, along_x, 90, 0);
            }
            let eye = 1.62f32 as f64;
            let (to, at) = destination(dimension(from), [ex, ey + eye, ez]);
            let near: Vec<_> = w.0.keys().copied().collect();
            let w = w.load(near.into_iter(), if from == -1 { 0 } else { -1 });
            let feet = Teleporter::find(&w, at)?;
            format!("\"dim\":{},\"pos\":{}", to.id(), vec3([feet[0], (feet[1] + eye) - eye, feet[2]]))
        }
        "timer" => {
            let r = &mut JavaRandom::new(long(1));
            let mut player = JavaRandom::new(r.next_i32() as i64);
            let mut timer = PortalTimer::default();
            let (mut left, mut inside) = (0, false);
            let (mut steps, mut sounds) = (Vec::new(), Vec::new());
            let mut play = |name: &str, on: bool| {
                if on {
                    sounds.push(format!("[\"{name}\",{},{}]", f(1.0), f(portal_pitch(&mut player))));
                }
            };
            for _ in 0..600 {
                if left == 0 {
                    left = r.next_i32_bound(120);
                    inside = r.next_i32_bound(3) != 0;
                } else {
                    left -= 1;
                }
                if inside {
                    timer.touch();
                }
                let step = timer.tick();
                play("portal.trigger", step.trigger_sound);
                play("portal.travel", step.travel);
                let (now, prev) = (f(timer.charge), f(timer.prev_charge));
                steps.push(format!("[{now},{prev},{},{}]", timer.cooldown, step.travel as i32));
            }
            format!("\"steps\":[{}],\"sounds\":[{}]", steps.join(","), sounds.join(","))
        }
        "needle" => {
            let r = &mut JavaRandom::new(long(1));
            let (mut clock, mut compass) = (Needle::default(), Needle::default());
            let (mut time, mut spawn, mut at, mut yaw) = (0, (0, 0), [0.0; 2], 0.0);
            let mut steps = Vec::new();
            for t in 0..200 {
                if t % 40 == 0 {
                    time = r.next_i32_bound(48000);
                    spawn = (r.next_i32_bound(200) - 100, r.next_i32_bound(200) - 100);
                    at = [r.next_f64() * 400.0 - 200.0, r.next_f64() * 400.0 - 200.0];
                    yaw = r.next_f32() * 1440.0 - 720.0;
                }
                let dim = Dimension::Overworld;
                clock.step(clock_target(dim, dim.celestial_angle(time as i64, 1.0), 0.0));
                compass.step(compass_target(dim, at, yaw, spawn, 0.0));
                steps.push(format!("[{},{}]", d(clock.angle), d(compass.angle)));
            }
            format!("\"steps\":[{}]", steps.join(","))
        }
        "tables" => {
            let mut s = String::new();
            for id in -1..=1 {
                let dim = dimension(id);
                let b: Vec<_> = dim.brightness().iter().map(|v| f(*v).to_string()).collect();
                write!(
                    s,
                    "\"brightness{id}\":[{}],\"flags{id}\":[{},{},{},{},{},{},{id}],",
                    b.join(","),
                    !dim.has_visible_sky(),
                    dim.evaporates_water(),
                    !dim.has_sky_light(),
                    dim.allows_respawn(),
                    dim.has_dark_horizon(),
                    f(dim.cloud_height())
                )
                .unwrap();
                let spawn: Vec<_> = (0..=255u8)
                    .map(|b| ((1..=96).contains(&b) && dim.can_spawn_on(b)) as i32)
                    .map(|b| b.to_string())
                    .collect();
                write!(s, "\"spawn{id}\":[{}],", spawn.join(",")).unwrap();
            }
            s + "\"end\":0"
        }
        "materials" => {
            // The ids come from the runner, taken from the oracle's list.
            let ids: Vec<_> = a[1..]
                .iter()
                .map(|id| id.parse::<u8>().unwrap())
                .map(|id| {
                    let row = [
                        blocks::is_solid(id),
                        blocks::blocks_movement(id),
                        blocks::is_normal_cube(id),
                        blocks::is_opaque_cube(id),
                        blocks::is_flammable(id),
                    ];
                    format!("[{id},{}]", row.map(|b| b.to_string()).join(","))
                })
                .collect();
            return Some(format!("{{\"case\":\"materials\",\"ids\":[{}]}}", ids.join(",")));
        }
        "sky" => {
            let dim = dimension(int(1));
            // Thunder reaches the sky scaled by rain.
            let s = SkyState {
                time: long(2),
                partial: float(3),
                rain: float(4),
                thunder: float(5) * float(4),
                flash: int(7),
            };
            let angle = dim.angle(&s);
            let rise = dim
                .sunrise(angle)
                .map_or("null".into(), |c| format!("[{},{},{},{}]", f(c[0]), f(c[1]), f(c[2]), f(c[3])));
            format!(
                "\"angle\":{},\"sunrise\":{rise},\"fog\":{},\"sky\":{},\"cloud\":{},\"stars\":{},\"dark\":{}",
                f(angle),
                color(dim.fog(angle)),
                color(dim.sky(&s, float(6))),
                color(dim.clouds(&s)),
                f(dim.stars(&s)),
                dim.sky_light_loss(&s)
            )
        }
        "effects" => {
            let r = &mut JavaRandom::new(long(1));
            let (x, z) = (r.next_i32_bound(200) - 100, r.next_i32_bound(200) - 100);
            let mut w = Fuzz::default();
            for (i, j) in square(-3, 3) {
                if r.next_i32_bound(3) == 0 {
                    w.set(x + i, 64, z + j, 90);
                }
            }
            let near: Vec<_> = w.0.keys().copied().collect();
            let w = w.load(near.into_iter(), 0);
            let id = |x, y, z| w.block_id(x, y, z);
            let t = &mut JavaRandom::new(r.next_i32() as i64);
            let mut events = String::new();
            for _ in 0..100 {
                let e = portal::effects(id, x, 64, z, t);
                if let Some(pitch) = e.hum {
                    write!(events, "[{},{}],", f(1.0), f(pitch)).unwrap();
                }
                for p in e.particles {
                    let v: Vec<_> = p.pos.iter().chain(&p.motion).map(|v| d(*v).to_string()).collect();
                    write!(events, "[{}],", v.join(",")).unwrap();
                }
            }
            let bounds = portal::bounds(id, x, 64, z).map(|v| f(v).to_string()).join(",");
            let faces = [0, 1, 2, 3, 4, 5].map(|side| portal::face_visible(id, x, 64, z, side).to_string()).join(",");
            format!("\"events\":[{events}0],\"bounds\":[{bounds}],\"faces\":[{faces}]")
        }
        "bed" => {
            let r = &mut JavaRandom::new(long(1));
            let mut w = Fuzz::default().load(square(-1, 1), -1);
            let dir = r.next_i32_bound(4) as usize;
            let (x, z) = (r.next_i32_bound(7) - 3, r.next_i32_bound(7) - 3);
            let step = [(0, 1), (-1, 0), (0, -1), (1, 0)][dir];
            let (hx, hz) = (x + step.0, z + step.1);
            w.set_block_raw(x, 64, z, 26, dir as u8);
            w.set_block_raw(hx, 64, hz, 26, dir as u8 | 8);
            let at = if r.next_bool() { (hx, 64, hz) } else { (x, 64, z) };
            let mut user = new_player("Player");
            user.player_mut().dimension = -1;
            let BedUse::Explodes(boom) = use_bed(&mut user, &mut w, at) else { return None };
            let boom = [boom.x, boom.y, boom.z, BED_BLAST_POWER as f64, 1.0].map(|v| d(v).to_string());
            format!("\"boom\":[{}],\"head\":{}", boom.join(","), w.block_id(hx, 64, hz))
        }
        _ => return None,
    })
    .map(|body| format!("{{\"case\":\"{}\",{body}}}", a.join(" ")))
}

fn main() {
    let out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let args: Vec<_> = line.split_whitespace().collect();
        if args.is_empty() {
            continue;
        }
        let res = run(&args).unwrap_or_else(|| format!("{{\"case\":\"{line}\",\"error\":\"no result\"}}"));
        writeln!(out.lock(), "{res}").unwrap();
    }
}
