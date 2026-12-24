//! Probe for tools/test_world_parity.py: runs our world the way tools/oracle/src/WorldOracle.java
//! runs the real one, and prints the same lines. Commands come from stdin, one per line.

use melon_core::entity::{Entity, EntityKind};
use melon_core::events::Event;
use melon_core::lighting::{block_emission, opacity};
use melon_core::physics::Aabb;
use melon_core::world::{tables, BlockCall, Chunk, Climate, Generator, World, CHUNK_BLOCK_COUNT};
use melon_core::Vec3d;
use std::fmt::Write as _;
use std::io::BufRead;
use std::sync::{Arc, Mutex};

fn mix(a: i32, b: i32, c: i32, d: i32) -> i32 {
    let h = a.wrapping_mul(374761393).wrapping_add(b.wrapping_mul(668265263))
        .wrapping_add(c.wrapping_mul(1274126177)).wrapping_add(d.wrapping_mul(1911520717));
    let h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1103515245);
    h ^ ((h as u32) >> 16) as i32
}
fn pick(a: i32, b: i32, c: i32, d: i32, n: i32) -> i32 { (((mix(a, b, c, d) as u32) >> 1) as i32) % n }
fn real(a: i32, b: i32, c: i32, lo: f64, hi: f64) -> f64 { lo + (hi - lo) * pick(a, b, c, 0, 100003) as f64 / 100003.0 }

#[derive(Clone)]
struct Hash { h: u64, count: i64 }
impl Hash {
    fn new() -> Self { Self { h: 0xcbf29ce484222325, count: 0 } }
    fn one(&mut self, b: u8) { self.h = (self.h ^ b as u64).wrapping_mul(0x100000001b3); }
    fn i(&mut self, v: i32) { self.bytes(&v.to_le_bytes()); }
    fn l(&mut self, v: i64) { self.bytes(&v.to_le_bytes()); }
    fn f(&mut self, v: f32) { self.i((v + 0.0).to_bits() as i32); }
    fn d(&mut self, v: f64) { self.l((v + 0.0).to_bits() as i64); }
    fn bytes(&mut self, b: &[u8]) { for &v in b { self.one(v); } }
}
impl std::fmt::Display for Hash {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{:016x}", self.h) }
}

#[derive(Default)]
struct Line(String);
impl Line {
    fn put(&mut self, key: &str, value: impl std::fmt::Display) {
        let comma = if self.0.is_empty() { "" } else { "," };
        write!(self.0, "{comma}\"{key}\":\"{value}\"").unwrap();
    }
    fn end(&mut self) { println!("{{{}}}", self.0); self.0.clear(); }
}

struct Calls { hash: Hash, text: Option<String> }
type Log = Arc<Mutex<Calls>>;

fn log(calls: &Log, kind: char, x: i32, y: i32, z: i32, id: i32, extra: i32) {
    let mut c = calls.lock().unwrap();
    c.hash.count += 1;
    for v in [kind as i32, x, y, z, id, extra] { c.hash.i(v); }
    if let Some(t) = &mut c.text { writeln!(t, "{kind} {x} {y} {z} {id} {extra}").unwrap(); }
}

/// Log the sounds and darkness changes that happened since the last block callback, in their place.
fn flush(w: &mut World, calls: &Log) {
    for e in w.drain_events() {
        match e {
            Event::Sound { x, y, z, volume, pitch, .. } => {
                log(calls, 'S', x.floor() as i32, y.floor() as i32, z.floor() as i32, volume.to_bits() as i32, pitch.to_bits() as i32);
            }
            Event::SkyDarkeningChanged => log(calls, 'D', 0, 0, 0, 0, 0),
            _ => {}
        }
    }
}

struct Terrain { seed: i32, style: i32, nether: bool, calls: Log }

const CLEAR: [i32; 6] = [1, 20, 8, 9, 10, 51];

impl Generator for Terrain {
    fn generate(&self, cx: i32, cz: i32) -> Chunk {
        let seed = self.seed;
        let mut out = vec![0u8; CHUNK_BLOCK_COUNT];
        for (i, cell) in out.iter_mut().enumerate() {
            let (wx, wz, y) = (cx * 16 + (i >> 11) as i32, cz * 16 + (i >> 7 & 15) as i32, (i & 127) as i32);
            let r = pick(seed + 1, wx, y, wz, 400);
            if self.style == 1 {
                if r < 60 { *cell = CLEAR[pick(seed + 2, wx, y, wz, 6) as usize] as u8; }
                continue;
            }
            let any = || 1 + pick(seed + 2, wx, y, wz, 96);
            let base = 48 + pick(seed, wx >> 2, 0, wz >> 2, 24);
            let tall = pick(seed + 5, wx, 0, wz, 60) == 0;
            *cell = if y == 0 { 7 }
                else if y < base { match r { ..280 => 1, 280..340 => 0, _ => any() } }
                else if y == base { match pick(seed + 3, wx, 0, wz, 8) { 0 => 12, 1 | 2 => 9, 3 => 0, _ => 2 } }
                else if tall && y > 120 { 1 }
                else if r == 0 { any() } else { 0 } as u8;
        }
        Chunk::from_blocks(cx, cz, out)
    }

    fn populate(&self, w: &mut World, cx: i32, cz: i32) {
        log(&self.calls, 'G', cx, 0, cz, 0, 0);
        if self.style == 1 { return; }
        for i in 0..40 {
            let at = |n: i32, of: i32| pick(self.seed + n, cx, i, cz, of);
            let (x, z, y, id) = (cx * 16 + 8 + at(20, 16), cz * 16 + 8 + at(21, 16), at(22, 128), at(23, 97) as u8);
            if i % 2 == 0 { w.set_block_raw(x, y, z, id, at(24, 16) as u8); } else { w.set_block_id(x, y, z, id); }
        }
    }

    fn lights_new_chunks(&self) -> bool { !self.nether }

    fn climate(&self, x: i32, z: i32) -> Climate {
        let kind = pick(self.seed + 9, x >> 3, 0, z >> 3, 4);
        Climate { snows: kind == 0 || kind == 3, rains: kind < 2 }
    }
}

struct Test { w: World, calls: Log, line: Line }

impl Drop for Test {
    fn drop(&mut self) {
        if let Some(text) = &self.calls.lock().unwrap().text { eprint!("{text}"); }
    }
}

impl Test {
    fn new(seed: i32, dim: i32, style: i32) -> Self {
        let text = std::env::var("MELON_TRACE").is_ok().then(String::new);
        let calls: Log = Arc::new(Mutex::new(Calls { hash: Hash::new(), text }));
        let mut w = World::with_generator(seed as i64, Arc::new(Terrain { seed, style, nether: dim == -1, calls: calls.clone() }));
        (w.spawn_hostile, w.spawn_peaceful, w.difficulty) = (false, false, 0);
        // The jar's leaves stay opaque until a renderer turns fancy graphics on; until then snow lies on them.
        melon_core::block::set_fancy_leaves(false);
        w.set_dimension(dim);
        let mut t = Self { w, calls, line: Line::default() };
        t.react(None);
        t
    }

    /// Record all block callbacks. With a seed, also answer some of them.
    fn react(&mut self, seed: Option<i32>) {
        let calls = self.calls.clone();
        self.w.block_hook = Some(Arc::new(move |w, call, x, y, z, id| {
            let (kind, from) = match call {
                BlockCall::Placed => ('P', 0),
                BlockCall::Removed => ('R', 0),
                BlockCall::Neighbor(from) => ('N', from),
                BlockCall::Tick => ('T', 0),
            };
            flush(w, &calls);
            log(&calls, kind, x, y, z, id as i32, from as i32);
            let Some(s) = seed else { return; };
            let t = w.time as i32;
            if kind == 'N' && pick(s, x, y, z, 4) == 0 { w.schedule_tick(x, y, z, id, 1 + pick(s + 1, x, y, z, 12)); }
            if kind == 'T' {
                if pick(s + 2, x ^ t, y, z, 3) != 0 { w.schedule_tick(x, y, z, id, pick(s + 3, x, y ^ t, z, 20)); }
                if pick(s + 4, x, y, z ^ t, 6) == 0 { w.set_block_id_notify(x, y + 1, z, pick(s + 5, x, y, z, 97) as u8); }
            }
        }));
    }

    fn put(&mut self, key: &str, value: impl std::fmt::Display) { self.line.put(key, value); }

    fn load(&mut self, x: std::ops::RangeInclusive<i32>, z: std::ops::RangeInclusive<i32>) {
        for cx in x { for cz in z.clone() { self.w.load_chunk(cx, cz); } }
    }

    fn world_tick(&mut self) {
        self.w.events.clear();
        self.w.tick();
        flush(&mut self.w, &self.calls);
    }

    fn chunks(&mut self, x: std::ops::RangeInclusive<i32>, z: std::ops::RangeInclusive<i32>) {
        let mut h: [Hash; 5] = std::array::from_fn(|_| Hash::new());
        let mut each = String::new();
        for cx in x {
            for cz in z.clone() {
                let c = &self.w.chunks[&(cx, cz)];
                h[0].bytes(&c.blocks); h[1].bytes(c.data.as_raw()); h[2].bytes(c.sky_light.as_raw()); h[3].bytes(c.block_light.as_raw());
                h[4].bytes(&c.height_map[..]); h[4].i(c.lowest_height as i32);
                let mut one = Hash::new();
                one.bytes(c.sky_light.as_raw()); one.bytes(c.block_light.as_raw()); one.bytes(&c.height_map[..]);
                each.push_str(&one.to_string()[12..]);
            }
        }
        for (name, h) in ["blocks", "meta", "sky", "glow", "height"].into_iter().zip(h) { self.put(name, h); }
        self.put("each", each);
    }

    fn state(&mut self) {
        let calls = { let c = self.calls.lock().unwrap(); format!("{}:{}", c.hash.count, c.hash) };
        self.put("calls", calls);
        self.put("rand", format!("{:x}", self.w.rand.seed_state()));
        self.put("lcg", self.w.tick_seed);
        self.put("wait", self.w.cave_sound_wait);
        self.put("ticks", self.w.scheduled_ticks().len());
        self.put("queue", self.w.pending_light());
    }

    fn end(&mut self) { self.line.end(); }
}

fn tables_mode() {
    let mut line = Line::default();
    for id in 0..=255u8 {
        line.put("id", id); line.put("opacity", opacity(id)); line.put("emission", block_emission(id));
        line.put("random", tables::ticks_randomly(id)); line.put("redraw", tables::meta_redraws(id));
        line.put("tile", tables::has_tile_entity(id));
        line.put("blocks", tables::blocks_movement(id)); line.put("liquid", tables::is_liquid(id));
        line.put("cube", tables::is_normal_cube(id));
        line.end();
    }
}

fn light(seed: i32, dim: i32, steps: i32) {
    let mut t = Test::new(seed, dim, 0);
    for x in -3..=3 {
        for z in -3..=3 {
            t.w.load_chunk(x, z);
            if seed % 2 == 0 { for _ in 0..pick(seed + 30, x, 0, z, 3) { t.w.update_lighting(); } }
        }
    }
    t.put("light", "loaded"); t.state(); t.chunks(-3..=3, -3..=3); t.end();
    if seed % 3 == 0 { t.w.finish_lighting(); }
    for step in 0..steps {
        for i in 0..60 {
            let k = step * 100 + i;
            let at = |n: i32, of: i32| pick(seed + n, k, 0, 0, of);
            let (mut x, mut z) = (at(40, 108) - 46, at(41, 108) - 46);
            if i % 3 == 0 { x = at(42, 6) - 3; z = pick(seed + 42, k, 1, 0, 6) - 3; }
            let y = if i % 5 == 0 { t.w.height(x, z) - 1 + at(43, 3) } else { at(43, 130) - 1 };
            let id = match at(44, 10) { ..4 => 0, 4 | 5 => 1, _ => at(45, 97) as u8 };
            let meta = at(46, 16) as u8;
            let did = match at(47, 6) {
                0 => t.w.set_block_raw(x, y, z, id, meta),
                1 => t.w.set_block_id(x, y, z, id),
                2 => t.w.set_block_notify(x, y, z, id, meta),
                3 => t.w.set_block_id_notify(x, y, z, id),
                4 => { t.w.set_meta_notify(x, y, z, meta); false }
                _ => { t.w.set_meta_raw(x, y, z, meta); false }
            };
            t.calls.lock().unwrap().hash.i(did as i32);
        }
        t.put("light", format!("edited {step}")); t.state(); t.chunks(-3..=3, -3..=3); t.end();
        for _ in 0..pick(seed + 48, step, 0, 0, 4) { t.w.update_lighting(); }
        t.put("light", format!("partly {step}")); t.state(); t.chunks(-3..=3, -3..=3); t.end();
        if step % 3 == 2 {
            t.w.finish_lighting();
            t.put("light", format!("settled {step}")); t.state(); t.chunks(-3..=3, -3..=3); t.end();
        }
    }
    t.w.finish_lighting();
    for dark in [0, 11] {
        t.w.sky_darkening = dark;
        let (mut value, mut stored, mut open, mut drawn) = (Hash::new(), Hash::new(), Hash::new(), Hash::new());
        let w = &t.w;
        for x in -46..=61 {
            for z in -46..=61 {
                for y in -2..=129 {
                    value.i(w.light_value(x, y, z) as i32); stored.i(w.stored_light(x, y, z) as i32);
                    stored.i(w.sky_light(x, y, z) as i32); stored.i(w.block_light(x, y, z) as i32);
                    if (0..128).contains(&y) { open.i(w.can_see_sky(x, y, z) as i32); }
                    drawn.f(w.brightness(x, y, z, 0)); drawn.f(w.brightness(x, y, z, 7));
                }
            }
        }
        let far = 40_000_000;
        let outside = format!("{} {} {} {} {}", w.light_value(far, 64, 0), w.sky_light(far, 64, 0), w.block_light(far, 64, 0), w.sky_light(900, 64, 900), w.block_light(900, 64, 900));
        t.put("light", format!("read {dark}"));
        t.put("value", value); t.put("stored", stored); t.put("open", open); t.put("drawn", drawn); t.put("outside", outside);
        t.end();
    }
}

fn ticks(seed: i32, count: i32, length: i32) {
    let mut t = Test::new(seed, 0, 0);
    t.load(-3..=3, -3..=3);
    t.w.finish_lighting();
    t.react(Some(seed));
    for i in 0..count {
        let at = |n: i32, of: i32| pick(seed + n, i, 0, 0, of);
        let (x, z, y) = (at(50, 100) - 42, at(51, 100) - 42, at(52, 128));
        let id = if i % 9 == 0 { at(53, 97) as u8 } else { t.w.block_id(x, y, z) };
        t.w.schedule_tick(x, y, z, id, at(54, 40));
        if i % 7 == 0 { t.w.schedule_tick(x, y, z, id, 1); }
    }
    t.put("ticks", "queued"); t.state(); t.end();
    for n in 0..length {
        t.world_tick();
        t.put("ticks", n); t.state(); t.end();
    }
    t.react(None);
    for _ in 0..3 {
        let more = t.w.run_scheduled_ticks(true);
        t.put("ticks", format!("all {more}")); t.state(); t.end();
    }
    t.w.immediate_ticks = true;
    for i in 0..200 {
        let (x, z, y) = (pick(seed + 55, i, 0, 0, 100) - 42, pick(seed + 56, i, 0, 0, 100) - 42, pick(seed + 57, i, 0, 0, 80));
        let id = t.w.block_id(x, y, z);
        t.w.schedule_tick(x, y, z, id, 5);
    }
    t.put("ticks", "immediate"); t.state(); t.chunks(-3..=3, -3..=3); t.end();
}

fn player(id: i32, x: f64, y: f64, z: f64) -> Entity { Entity { id, x, y, z, kind: EntityKind::Player(Default::default()), ..Entity::default() } }

fn play(seed: i32, dim: i32, length: i32) {
    let mut t = Test::new(seed, dim, 0);
    t.load(-11..=14, -13..=11);
    t.w.finish_lighting();
    t.put("play", "loaded"); t.state(); t.end();
    t.w.spawn_entity(player(0, 8.5, 60.0, 8.5));
    t.w.spawn_entity(player(0, 60.3, 40.0, -40.7));
    let weather = &mut t.w.weather;
    (weather.raining, weather.rain_time, weather.thundering, weather.thunder_time) = (true, length * 2 / 3, true, length * 3 / 4);
    t.w.cave_sound_wait = 5;
    t.w.time = 11500;
    for n in 0..length {
        if n % 400 == 390 { t.w.cave_sound_wait = 5; }
        t.world_tick();
        if n % 20 == 0 { for _ in 0..3 { t.w.update_lighting(); } }
        if n % 10 == 9 {
            let mut bolts = Hash::new();
            for b in &t.w.bolts { bolts.d(b.x); bolts.d(b.y); bolts.d(b.z); }
            let bolts = format!("{}:{}", t.w.bolts.len(), bolts);
            let (time, dark, since) = (t.w.time, t.w.sky_darkening, t.w.weather.since_strike);
            t.put("play", n); t.state(); t.put("bolts", bolts); t.put("time", time); t.put("dark", dark); t.put("since", since); t.end();
        }
    }
    t.put("play", "end"); t.chunks(-11..=14, -13..=11); t.end();
}

fn weather(seed: i32, dim: i32, length: i32) {
    let mut t = Test::new(seed, dim, 0);
    let mut h = Hash::new();
    for n in 1..=length {
        t.world_tick();
        let w = &t.w.weather;
        h.i(w.raining as i32); h.i(w.rain_time); h.i(w.thundering as i32); h.i(w.thunder_time);
        for p in [1.0, 0.0, 0.5] { h.f(w.rain_at(p)); }
        for p in [1.0, 0.0, 0.5] { h.f(w.thunder_at(p)); }
        h.i(w.is_thundering() as i32); h.i(w.is_raining() as i32);
        h.i(t.w.sky_darkening); h.l(t.w.time);
        if n % 5000 == 0 {
            let (rain, thunder) = (format!("{} {}", w.raining, w.rain_time), format!("{} {}", w.thundering, w.thunder_time));
            t.put("weather", n); t.put("hash", h.clone()); t.put("rain", rain); t.put("thunder", thunder); t.state(); t.end();
        }
    }
}

fn sky(dim: i32) {
    let mut t = Test::new(1, dim, 0);
    let strengths = [0.0f32, 0.13, 0.5, 1.0];
    for mode in 0..6 {
        let (rain, thunder) = (strengths[mode.min(3)], if mode < 3 { 0.0 } else { strengths[mode - 2] });
        let w = &mut t.w.weather;
        (w.prev_rain_strength, w.rain_strength, w.prev_thunder_strength, w.thunder_strength) = (rain * 0.9, rain, thunder * 0.9, thunder);
        w.flash = if mode == 5 { 2 } else { 0 };
        let mut h: [Hash; 7] = std::array::from_fn(|_| Hash::new());
        for time in 0..=24000 {
            for p in 0..3 {
                let partial = p as f32 * 0.5;
                t.w.time = time as i64 * if mode == 1 { 7919 } else { 1 };
                let temperature = pick(time, p, mode as i32, 0, 1001) as f64 / 1000.0;
                let (w, rules, now) = (&t.w, t.w.rules(), t.w.sky_state(partial));
                h[0].f(w.sun_angle(partial)); h[1].i(w.compute_sky_darkening(partial)); h[2].f(rules.stars(&now));
                for v in rules.sky(&now, temperature as f32) { h[3].f(v); }
                for v in rules.clouds(&now) { h[4].f(v); }
                for v in rules.fog(w.sun_angle(partial)) { h[5].f(v); }
                let glow = rules.sunrise(w.sun_angle(partial));
                h[6].i(glow.is_some() as i32);
                for v in glow.into_iter().flatten() { h[6].f(v); }
                if time % 500 == 0 && p == 2 {
                    t.put("sky", format!("{mode} {time}"));
                    for (name, h) in ["angle", "dark", "star", "color", "cloud", "fog", "glow"].into_iter().zip(&h) { t.line.put(name, h); }
                    t.end();
                }
            }
        }
    }
    let table: String = t.w.rules().brightness().iter().map(|v| format!("{:x} ", v.to_bits())).collect();
    t.put("sky", "brightness"); t.put("table", table); t.end();
}

fn trace(seed: i32, count: i32) {
    let mut t = Test::new(seed, 0, 1);
    t.load(-4..=4, -4..=4);
    let (mut hits, mut h) = (0, Hash::new());
    for i in 0..count {
        let at = |c: i32, lo: f64, hi: f64| real(seed + 60, i, c, lo, hi);
        let (mut x, mut y, z) = (at(0, -20.0, 20.0), at(1, 5.0, 120.0), at(2, -20.0, 20.0));
        let reach = if i % 4 == 0 { 40.0 } else { 6.0 };
        let (mut tx, mut ty, tz) = (x + at(3, -reach, reach), y + at(4, -6.0, 6.0), z + at(5, -reach, reach));
        if i % 11 == 0 { tx = x; }
        if i % 13 == 0 { y = y.floor(); ty = y; }
        if i % 17 == 0 { x = x.floor(); }
        match t.w.ray_trace(Vec3d::new(x, y, z), Vec3d::new(tx, ty, tz), i % 3 == 0, i % 5 == 0) {
            None => h.i(-1),
            Some(hit) => {
                hits += 1;
                for v in [hit.x, hit.y, hit.z, hit.face as i32] { h.i(v); }
                for v in [hit.pos.x, hit.pos.y, hit.pos.z] { h.d(v); }
            }
        }
        let size = |c: i32| real(seed + 61, i, c, 0.1, 3.0);
        let area = Aabb::new(x, y, z, x + size(0), y + size(1), z + size(2));
        let found = t.w.collision_boxes(&area);
        h.i(found.len() as i32);
        for b in &found { for v in [b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z] { h.d(v); } }
        h.i(t.w.has_liquid_in(&area) as i32); h.i(t.w.is_burning_in(&area) as i32);
        if i % 8 == 0 { h.f(t.w.exposure(Vec3d::new(tx, ty, tz), &area)); }
        if i % 100 == 99 { t.put("trace", i); t.put("hits", hits); t.put("hash", h.clone()); t.end(); }
    }
}

fn spawn(seed: i32) {
    let mut t = Test::new(seed, 0, 0);
    let mut show = |t: &mut Test, key: &str| {
        let (x, y, z) = t.w.spawn;
        t.put(key, format!("{x} {y} {z}"));
        let state = format!("{:x}", t.w.rand.seed_state());
        t.put("rand", state); t.end();
    };
    t.w.rand = melon_core::java_random::JavaRandom::new(seed as i64);
    t.w.find_spawn();
    show(&mut t, "spawn");
    for i in 0..20 {
        t.w.spawn = (pick(seed + 70, i, 0, 0, 400) - 200, if i % 4 == 0 { 0 } else { 70 }, pick(seed + 71, i, 0, 0, 400) - 200);
        t.w.repair_spawn();
        show(&mut t, "moved");
    }
}

fn entities(seed: i32, steps: i32) {
    let mut t = Test::new(seed, 0, 1);
    t.load(-3..=3, -3..=3);
    let mut all = Vec::new();
    for i in 0..80 {
        let at = |c: i32, lo: f64, hi: f64| real(seed + 80, i, c, lo, hi);
        let mut e = Entity { width: 0.6, height: 1.8, ..Entity::default() };
        e.set_position(at(0, -40.0, 55.0), at(1, -30.0, 150.0), at(2, -40.0, 55.0));
        all.push(t.w.spawn_entity(e));
    }
    for step in 0..steps {
        for (i, &id) in all.iter().enumerate() {
            let i = i as i32;
            let e = t.w.entity_mut(id).unwrap();
            if pick(seed + 81, step, i, 0, 3) == 0 {
                let by = |n: i32| real(seed + n, step, i, -9.0, 9.0);
                e.set_position(e.x + by(82), e.y + by(83), e.z + by(84));
            }
            if e.x > -45.0 && e.x < 60.0 && e.z > -45.0 && e.z < 60.0 { t.w.tick_entity(id, false); }
        }
        let mut s = String::new();
        for q in 0..6 {
            let (x, y, z) = (real(seed + 85, step, q, -30.0, 40.0), real(seed + 86, step, q, -20.0, 140.0), real(seed + 87, step, q, -30.0, 40.0));
            let skip = all[pick(seed + 88, step, q, 0, 80) as usize];
            for id in t.w.entities_in_aabb_except(&Aabb::new(x, y, z, x + 25.0, y + 30.0, z + 25.0), skip) {
                write!(s, "{} ", all.iter().position(|&a| a == id).unwrap()).unwrap();
            }
            s.push_str("/ ");
        }
        t.put("entities", step); t.put("found", s); t.end();
    }
}

/// Real Nether chunks: through the world, on worker threads for odd seeds, light partly drained.
fn nether(seed: i32, radius: i32) {
    use melon_core::{game::Nether, world::ChunkWorkers};
    let mut t = Test::new(seed, -1, 1);
    let generator: Arc<dyn Generator> = Arc::new(Nether::new(seed as i64));
    t.w.generator = Some(generator.clone());
    t.w.block_hook = None;
    let mut workers = (seed % 2 != 0).then(|| ChunkWorkers::new(generator, 4));
    let side = radius * 2 + 1;
    let order: Vec<_> = (0..side * side).map(|i| i * 31 % (side * side)).map(|i| (i / side - radius, i % side - radius)).collect();
    if let Some(w) = &mut workers { for &(x, z) in &order { w.request(x, z); } }
    for (i, &(x, z)) in order.iter().enumerate() {
        match &mut workers {
            Some(w) => { let chunk = w.next(true).unwrap(); t.w.insert_generated(chunk); }
            None => { t.w.load_chunk(x, z); }
        }
        for _ in 0..pick(seed + 90, i as i32, 0, 0, 4) { t.w.update_lighting(); }
        if i % 20 == 19 { t.put("nether", i); t.state(); t.end(); }
    }
    t.put("nether", "loaded"); t.state(); t.chunks(-radius..=radius, -radius..=radius); t.end();
    t.w.finish_lighting();
    t.put("nether", "settled"); t.state(); t.chunks(-radius..=radius, -radius..=radius); t.end();
}

fn main() {
    let lines: Vec<String> = std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).collect();
    assert!(!lines.is_empty(), "no commands");
    for l in lines {
        let mut words = l.split_whitespace();
        let mode = words.next().unwrap();
        let n: Vec<i32> = words.map(|v| v.parse().expect("number")).collect();
        match mode {
            "tables" => tables_mode(),
            "light" => light(n[0], n[1], n[2]),
            "ticks" => ticks(n[0], n[1], n[2]),
            "play" => play(n[0], n[1], n[2]),
            "weather" => weather(n[0], n[1], n[2]),
            "sky" => sky(n[0]),
            "trace" => trace(n[0], n[1]),
            "spawn" => spawn(n[0]),
            "nether" => nether(n[0], n[1]),
            "entities" => entities(n[0], n[1]),
            _ => panic!("unknown command {mode}"),
        }
    }
}
