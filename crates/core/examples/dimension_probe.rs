//! Rust side of `tools/test_dimension_parity.py`. Reads the same case lines as the Java `DimensionOracle` and
//! prints the same JSON.

use melon_core::dimension::colors::SkyState;
use melon_core::dimension::needle::{clock_target, compass_target, Needle};
use melon_core::dimension::nether::due_after_load;
use melon_core::dimension::travel::{blow_up_bed, destination, portal_pitch, PortalTimer, Teleporter, BED_BLAST_POWER};
use melon_core::dimension::{
    blocks, portal, BlockStorage, Dimension, EditSpace, NetherGenerator, Reactor, SkyGenerator,
};
use melon_core::java_random::JavaRandom;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::io::{BufRead, Write as _};

struct Column {
    blocks: Vec<u8>,
    meta: Vec<u8>,
    height: Vec<u8>,
}

impl Column {
    fn new(blocks: Vec<u8>) -> Self {
        Self { blocks, meta: vec![0; 16384], height: vec![0; 256] }
    }

    fn json(&self, cx: i32, cz: i32) -> String {
        format!(
            "{{\"cx\":{cx},\"cz\":{cz},\"blocks\":\"{}\",\"meta\":\"{}\",\"height\":\"{}\"}}",
            rle(&self.blocks),
            rle(&self.meta),
            rle(&self.height)
        )
    }
}

struct Store {
    chunks: BTreeMap<(i32, i32), Column>,
    rand: JavaRandom,
    /// (x, y, z, id) and delay. The world's clock stands at 0 in every case.
    ticks: Vec<([i32; 4], i32)>,
}

fn index(x: i32, y: i32, z: i32) -> usize {
    ((x & 15) << 11 | (z & 15) << 7 | y) as usize
}

fn opaque_to_light(id: u8) -> bool {
    blocks::is_opaque_cube(id) || matches!(id, 8..=11 | 18 | 30 | 43 | 44 | 60 | 79)
}

impl Store {
    fn new(seed: i64) -> Self {
        Self { chunks: BTreeMap::new(), rand: JavaRandom::new(seed), ticks: Vec::new() }
    }

    fn ticks_json(&self) -> String {
        let mut t: Vec<_> = self.ticks.clone();
        t.sort_by_key(|t| t.1); // stable: same time keeps insertion order
        let t: Vec<_> = t.iter().map(|([x, y, z, id], d)| format!("[{x},{y},{z},{id},{d}]")).collect();
        format!("[{}]", t.join(","))
    }

    fn box_rle(&self, lo: [i32; 3], hi: [i32; 3]) -> String {
        let mut out = Vec::new();
        for x in lo[0]..=hi[0] {
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    out.push(self.id(x, y, z));
                }
            }
        }
        rle(&out)
    }
}

impl BlockStorage for Store {
    fn chunk_loaded(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }
    fn id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.chunks.get(&(x >> 4, z >> 4)).map_or(0, |c| c.blocks[index(x, y, z)])
    }
    fn meta(&self, x: i32, y: i32, z: i32) -> u8 {
        let i = index(x, y, z);
        self.chunks.get(&(x >> 4, z >> 4)).map_or(0, |c| c.meta[i >> 1] >> ((i & 1) * 4) & 15)
    }
    fn store(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8, keeps_meta: bool) {
        let c = self.chunks.get_mut(&(x >> 4, z >> 4)).unwrap();
        c.blocks[index(x, y, z)] = id;
        if !keeps_meta {
            let h = &mut c.height[((z & 15) << 4 | (x & 15)) as usize];
            let from = if opaque_to_light(id) && y >= *h as i32 {
                Some(y + 1)
            } else if !opaque_to_light(id) && y == *h as i32 - 1 {
                Some(y)
            } else {
                None
            };
            if let Some(from) = from {
                let mut top = from.max(*h as i32);
                while top > 0 && !opaque_to_light(c.blocks[index(x, top - 1, z)]) {
                    top -= 1;
                }
                *h = top as u8;
            }
        }
        self.store_meta(x, y, z, meta);
    }
    fn store_meta(&mut self, x: i32, y: i32, z: i32, meta: u8) {
        let i = index(x, y, z);
        let b = &mut self.chunks.get_mut(&(x >> 4, z >> 4)).unwrap().meta[i >> 1];
        let shift = (i & 1) * 4;
        *b = *b & !(15 << shift) | meta << shift;
    }
    fn light(&self, _x: i32, _y: i32, _z: i32) -> u8 {
        0 // the oracle does not drain its light queue either
    }
    fn rand(&mut self) -> &mut JavaRandom {
        &mut self.rand
    }
    fn schedule(&mut self, x: i32, y: i32, z: i32, id: u8, delay: i32) {
        let key = [x, y, z, id as i32];
        if !self.ticks.iter().any(|t| t.0 == key) {
            self.ticks.push((key, delay));
        }
    }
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
    fn load(mut self, xs: impl Iterator<Item = (i32, i32)>, seed: i64) -> Store {
        let mut s = Store::new(seed);
        for at in xs {
            s.chunks.insert(at, Column::new(self.0.remove(&at).unwrap_or_else(|| vec![0; 32768])));
        }
        s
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
            let mut c = Column::new(blocks);
            if int(1) == 1 {
                for i in 0..256 {
                    let col = &c.blocks[index(i & 15, 0, i >> 4)..][..128];
                    c.height[i as usize] = col.iter().rposition(|&b| opaque_to_light(b)).map_or(0, |y| y as u8 + 1);
                }
            }
            format!("\"chunk\":{}", c.json(cx, cz))
        }
        "pop" => {
            let mut gen = NetherGenerator::new(long(1));
            let mut s = Store::new(long(2));
            let mut done = std::collections::HashSet::new();
            for i in (3..a.len()).step_by(2) {
                let (cx, cz) = (int(i), int(i + 1));
                if s.chunk_loaded(cx, cz) {
                    continue;
                }
                s.chunks.insert((cx, cz), Column::new(gen.generate(cx, cz)));
                for (x, z) in due_after_load(cx, cz, |x, z| s.chunk_loaded(x, z)) {
                    if done.insert((x, z)) {
                        gen.populate(&mut Reactor::new(&mut s, true), x, z);
                    }
                }
            }
            let chunks: Vec<_> = s.chunks.iter().map(|(&(x, z), c)| c.json(x, z)).collect();
            format!("\"chunks\":[{}],\"ticks\":{},\"rand\":{}", chunks.join(","), s.ticks_json(), s.rand.next_i32())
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
            let mut s = w.load(square(-1, 1), 7);
            for _ in 0..if broken { 1 + r.next_i32_bound(3) } else { 1 } {
                let mut i = r.next_i32_bound(4) - 1;
                let mut j = r.next_i32_bound(5) - 1;
                if !broken {
                    i = r.next_i32_bound(2);
                    j = if r.next_i32_bound(3) == 0 { r.next_i32_bound(3) } else { 0 };
                }
                let id = if broken { [0, 0, 87, 11, 13][r.next_i32_bound(5) as usize] } else { 51 };
                let (x, z) = if along_x { (px + i, pz) } else { (px, pz + i) };
                Reactor::new(&mut s, true).set(x, py + j, z, id);
            }
            format!("\"box\":\"{}\",\"ticks\":{}", s.box_rle([-7, 57, -7], [7, 72, 7]), s.ticks_json())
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
            let ex = r.next_f64() * 12.0 - 6.0;
            let ey = r.next_i32_bound(128) as f64 + r.next_f64();
            let ez = r.next_f64() * 12.0 - 6.0;
            let mut teleporter = Teleporter::new(r.next_i32() as i64);
            // The oracle's chunk cache loads on demand, so the whole search area exists there.
            let mut s = w.load(square(-9, 9), 7);
            let at = [ex, ey + 0.125, ez]; // the traveller is an item, 0.125 above its feet
            let feet = teleporter.arrive(&mut Reactor::new(&mut s, nether), at)?;
            let world = s.box_rle([-32, 0, -32], [31, 127, 31]);
            let ticks = s.ticks_json();
            let next = teleporter.rand().next_i32();
            // The oracle gives the position back as stored minus the offset.
            let feet = [feet[0], (feet[1] + 0.125) - 0.125, feet[2]];
            format!("\"pos\":{},\"yaw\":{},\"box\":\"{world}\",\"ticks\":{ticks},\"rand\":{next}", vec3(feet), f(45.0))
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
            let mut s = w.load(near.into_iter(), 7);
            let feet = Teleporter::find(&Reactor::new(&mut s, false), at)?;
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
            let s = w.load(near.into_iter(), 7);
            let id = |x, y, z| s.id(x, y, z);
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
            let mut s = Fuzz::default().load(square(-1, 1), 7);
            let dir = r.next_i32_bound(4) as usize;
            let (x, z) = (r.next_i32_bound(7) - 3, r.next_i32_bound(7) - 3);
            let step = [(0, 1), (-1, 0), (0, -1), (1, 0)][dir];
            let (hx, hz) = (x + step.0, z + step.1);
            s.store(x, 64, z, 26, dir as u8, true);
            s.store(hx, 64, hz, 26, dir as u8 | 8, true);
            let (at, meta) = if r.next_bool() { ((hx, 64, hz), dir as u8 | 8) } else { ((x, 64, z), dir as u8) };
            let boom = blow_up_bed(&mut Reactor::new(&mut s, true), at, meta)?;
            let boom = [boom[0], boom[1], boom[2], BED_BLAST_POWER as f64, 1.0].map(|v| d(v).to_string());
            format!("\"boom\":[{}],\"head\":{}", boom.join(","), s.id(hx, 64, hz))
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
