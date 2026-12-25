//! Repeatable headless benchmark. See docs/PERFORMANCE.md for how to read and compare results.
//!
//!   cargo run --release -p melon-core --example perf_bench -- [scenario ...] [--runs N] [--ticks N] [--radius N] [--pace MS] [--chunks N]
//!
//! Scenarios: gen fill save idle walk fly trip nether stream. All but `stream` do the same work every time and end with
//! `hash=`, a digest of the blocks, light, entities, events and random numbers they produced: a change that is
//! only about speed must not change it. Counts (`allocs`, `cells`) do not depend on what else the PC is doing.
use melon_core::dimension::Dimension;
use melon_core::entity::{unseeded, EntityKind};
use melon_core::entity::spawner::Habitat;
use melon_core::game::{unsaved_terrain, Game, Overworld, Source};
use melon_core::input::{Action, MoveKey};
use melon_core::world::{Chunk, Climate, Generator, World};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

// --- counting allocations ---

struct Counting;
static LIVE: AtomicI64 = AtomicI64::new(0);
thread_local! { static ALLOCS: Cell<u64> = const { Cell::new(0) }; }

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
        LIVE.fetch_add(l.size() as i64, Relaxed);
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
        LIVE.fetch_add(l.size() as i64, Relaxed);
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as i64, Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
        LIVE.fetch_add(n as i64 - l.size() as i64, Relaxed);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocs() -> u64 { ALLOCS.with(|a| a.get()) }

// --- numbers ---

/// Processor cycles this thread has used. Unlike the clock, this leaves out the time the thread had to wait
/// for a processor, so it says more on a busy PC.
#[cfg(windows)]
fn cycles() -> u64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut n = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut n) };
    n
}
#[cfg(not(windows))]
fn cycles() -> u64 { 0 }

/// Times of many equal pieces of work, in nanoseconds, and the cycles they took.
#[derive(Default)]
struct Times(Vec<u64>, Vec<u64>);

impl Times {
    fn measure<R>(&mut self, f: impl FnOnce() -> R) -> R {
        let (start, used) = (Instant::now(), cycles());
        let r = f();
        self.1.push(cycles() - used);
        self.0.push(start.elapsed().as_nanos() as u64);
        r
    }
    fn line(&self, name: &str) {
        let (mut v, mut c) = (self.0.clone(), self.1.clone());
        let worst = (0..c.len()).max_by_key(|&i| c[i]).unwrap_or(0);
        v.sort_unstable();
        c.sort_unstable();
        if v.is_empty() { return; }
        let ms = |n: u64| n as f64 / 1e6;
        let at = |q: f64| ms(v[((v.len() - 1) as f64 * q) as usize]);
        println!("  {name:<12} n={:<6} median={:.3}ms p99={:.3}ms worst={:.3}ms mean={:.3}ms Mcycles median={:.2} p99={:.2} worst={:.2} (no. {worst}) mean={:.2}",
            v.len(), at(0.5), at(0.99), at(1.0), ms(v.iter().sum::<u64>() / v.len() as u64),
            ms(c[(c.len() - 1) / 2]), ms(c[((c.len() - 1) as f64 * 0.99) as usize]), ms(c[c.len() - 1]), ms(c.iter().sum::<u64>() / c.len() as u64));
    }
}

struct Digest(u64);
impl Digest {
    fn word(&mut self, x: u64) { self.0 = (self.0 ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23); }
    fn bytes(&mut self, b: &[u8]) {
        for c in b.chunks(8) {
            let mut w = [0; 8];
            w[..c.len()].copy_from_slice(c);
            self.word(u64::from_le_bytes(w));
        }
    }
    fn chunk(&mut self, c: &Chunk) {
        self.word((c.x as u32 as u64) << 32 | c.z as u32 as u64);
        self.bytes(&c.build_raw_payload());
        self.bytes(&c.height_map);
        self.word(c.populated as u64 | (c.modified as u64) << 1 | (c.lowest_height as u64) << 8);
        for s in &c.sections { for &id in s { self.word(id as u64); } self.word(77); }
    }
    fn world(&mut self, w: &mut World) {
        let mut at: Vec<_> = w.chunks.keys().copied().collect();
        at.sort_unstable();
        for k in at { self.chunk(&w.chunks[&k]); }
        for e in &w.entities {
            self.word(e.id as u64);
            for v in [e.x, e.y, e.z, e.motion_x, e.motion_y, e.motion_z, e.yaw as f64, e.pitch as f64] { self.word(v.to_bits()); }
        }
        for (p, t) in w.tile_entities.iter() { self.bytes(format!("{p:?}{t:?}").as_bytes()); }
        for t in w.scheduled_ticks().iter() { self.bytes(format!("{t:?}").as_bytes()); }
        self.word(w.rand.clone().next_long() as u64);
        self.word(w.item_rand.clone().next_long() as u64);
        self.word(w.tick_seed as u64);
        self.word(w.time as u64);
        self.events(w);
    }
    fn events(&mut self, w: &mut World) {
        for e in w.drain_events() { self.bytes(format!("{e:?}").as_bytes()); }
    }
}

// --- terrain that knows what it costs ---

static POPULATE: AtomicU64 = AtomicU64::new(0);
static GENERATE: AtomicU64 = AtomicU64::new(0);

/// Overworld terrain that adds up the time spent on it, and hands out chunks made ahead of time.
struct Timed { terrain: Arc<dyn Generator>, ready: HashMap<(i32, i32), Chunk> }

impl Generator for Timed {
    fn generate(&self, cx: i32, cz: i32) -> Chunk {
        if let Some(c) = self.ready.get(&(cx, cz)) { return c.clone(); }
        let start = Instant::now();
        let c = self.terrain.generate(cx, cz);
        GENERATE.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
        c
    }
    fn populate(&self, world: &mut World, cx: i32, cz: i32) {
        let (start, inner) = (Instant::now(), GENERATE.load(Relaxed));
        self.terrain.populate(world, cx, cz);
        let inner = GENERATE.load(Relaxed) - inner;
        POPULATE.fetch_add((start.elapsed().as_nanos() as u64).saturating_sub(inner), Relaxed);
    }
    fn climate(&self, x: i32, z: i32) -> Climate { self.terrain.climate(x, z) }
    fn habitat(&self, cx: i32, cz: i32) -> Habitat { self.terrain.habitat(cx, cz) }
    fn lights_new_chunks(&self) -> bool { self.terrain.lights_new_chunks() }
    fn entered(&self, cx: i32, cz: i32) { self.terrain.entered(cx, cz) }
}

fn timed(seed: i64) -> Arc<dyn Generator> { Arc::new(Timed { terrain: Arc::new(Overworld::new(seed)), ready: HashMap::new() }) }

fn square(r: i32) -> impl Iterator<Item = (i32, i32)> { (-r..=r).flat_map(move |x| (-r..=r).map(move |z| (x, z))) }

/// Everything a run may start from is fixed: the clock seeds nothing.
fn new_game(seed: i64, source: Source) -> Game {
    unseeded::reset(seed);
    melon_core::block::glue::seed_block_rand(seed);
    let mut game = Game::with_source(seed, source);
    if let Some(p) = game.player_mut() { p.rand = melon_core::java_random::JavaRandom::new(seed + 77); }
    game.load_radius = 0;
    game
}

struct Options { runs: usize, ticks: i32, radius: i32, pace: u64, chunks: usize }

/// Ticks `game` while `drive` steers it, and reports.
fn play(name: &str, game: &mut Game, ticks: i32, mut drive: impl FnMut(&mut Game, i32)) {
    let mut times = Times::default();
    let mut digest = Digest(1);
    digest.world(&mut game.world);
    let (mut made, light) = (0, game.world.light_work());
    for n in 0..ticks {
        let before = allocs();
        times.measure(|| { drive(game, n); game.tick(); });
        made += allocs() - before;
        digest.events(&mut game.world);
    }
    let (boxes, cells) = game.world.light_work();
    times.line(name);
    digest.world(&mut game.world);
    let mobs = game.world.entities.iter().filter(|e| !matches!(e.kind, EntityKind::Item(_))).count();
    println!("  {:<12} allocs/tick={} light boxes/tick={} cells/tick={} chunks={} entities={} mobs={mobs} hash={:016x}", "",
        made / ticks as u64, (boxes - light.0) / ticks as u64, (cells - light.1) / ticks as u64,
        game.world.chunks.len(), game.world.entities.len(), digest.0);
}

fn scenario(name: &str, o: &Options) {
    match name {
        // Bare terrain, one chunk after the other on one thread.
        "gen" => {
            let mut digest = Digest(1);
            let mut times = Times::default();
            let before = allocs();
            for seed in [1i64, 42, -7_777_777] {
                let g = Overworld::new(seed);
                for (x, z) in square(8) {
                    let c = times.measure(|| g.generate(x * 3, z * 3));
                    digest.chunk(&c);
                }
            }
            let made = allocs() - before;
            times.line("generate");
            println!("  {:<12} allocs/chunk={} hash={:016x}", "", made / times.0.len() as u64, digest.0);
        }
        // What happens to a chunk on the game's own thread: entering, features, light.
        "fill" => {
            let mut world = World::with_generator(42, timed(42));
            unseeded::reset(42);
            POPULATE.store(0, Relaxed);
            GENERATE.store(0, Relaxed);
            let live = LIVE.load(Relaxed);
            let (mut whole, mut light) = (Times::default(), Times::default());
            let (before, mut lit) = (allocs(), 0);
            for (x, z) in square(o.radius) {
                whole.measure(|| world.load_chunk(x, z));
                let a = allocs();
                light.measure(|| world.finish_lighting());
                lit += allocs() - a;
            }
            let made = allocs() - before;
            let n = world.chunks.len() as u64;
            let per = |t: &AtomicU64| t.load(Relaxed) as f64 / 1e6 / n as f64;
            light.line("light");
            println!("  {:<12} generate={:.3}ms populate={:.3}ms rest={:.3}ms", "per chunk", per(&GENERATE), per(&POPULATE),
                whole.0.iter().sum::<u64>() as f64 / 1e6 / n as f64 - per(&GENERATE) - per(&POPULATE));
            let (boxes, cells) = world.light_work();
            let mut digest = Digest(1);
            digest.world(&mut world);
            world.events = Vec::new();
            println!("  {:<12} allocs/chunk={} (light {}) boxes/chunk={} cells/chunk={} memory/chunk={} bytes hash={:016x}", "",
                made / n, lit / n, boxes / n, cells / n, (LIVE.load(Relaxed) - live) / n as i64, digest.0);
        }
        // A saved world: everything written, then everything read again.
        "save" => {
            let dir = std::env::temp_dir().join(format!("melon_perf_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            unseeded::reset(42);
            let mut game = Game::open(&dir, "w", "w", 42).expect("a new save");
            game.load_around_player(o.radius, |_| {});
            for c in game.world.chunks.values_mut() { c.modified = true; }
            let n = game.world.chunks.len() as u32;
            let (before, start) = (allocs(), Instant::now());
            assert!(game.save());
            let (took, made) = (start.elapsed(), allocs() - before);
            println!("  save         n={n} per chunk {:.3}ms allocs/chunk={}", took.as_secs_f64() * 1e3 / n as f64, made / n as u64);
            for c in game.world.chunks.values_mut() { c.modified = true; }
            let start = Instant::now();
            assert!(game.save());
            println!("  save again   n={n} per chunk {:.3}ms", start.elapsed().as_secs_f64() * 1e3 / n as f64);
            let at: Vec<_> = { let mut v: Vec<_> = game.world.chunks.keys().copied().collect(); v.sort_unstable(); v };
            let size: u64 = std::fs::read_dir(dir.join("w/region")).map_or(0, |d| d.flatten().map(|f| std::fs::metadata(f.path()).map_or(0, |m| m.len())).sum());
            drop(game);
            let (save, _) = melon_core::save::WorldSave::open(&dir, "w", "w", 42).expect("the save");
            let mut world = World::with_seed(42);
            world.store = Some(save.chunks(Dimension::Overworld));
            let before = allocs();
            let mut times = Times::default();
            for &(x, z) in &at { assert!(times.measure(|| world.load_saved_chunk(x, z))); }
            let made = allocs() - before;
            times.line("load");
            let mut digest = Digest(1);
            for k in &at { digest.chunk(&world.chunks[k]); }
            println!("  {:<12} allocs/chunk={} region bytes/chunk={} hash={:016x}", "", made / n as u64, size / n as u64, digest.0);
            drop(world);
            let _ = std::fs::remove_dir_all(&dir);
        }
        // Standing still in a loaded world, by day and through the night.
        "idle" => {
            let mut game = new_game(42, unsaved_terrain());
            game.load_around_player(o.radius, |_| {});
            game.world.time = 12_000;
            play("tick", &mut game, o.ticks, |_, _| {});
        }
        // Walking and jumping through the land.
        "walk" => {
            let mut game = new_game(7, unsaved_terrain());
            game.load_around_player(o.radius, |_| {});
            game.act(Action::Move(MoveKey::Forward, true));
            game.act(Action::Move(MoveKey::Jump, true));
            play("tick", &mut game, o.ticks, |game, n| if n % 200 == 0 { game.turn(600.0, 0.0) });
        }
        // Flying over new land at 20 blocks a second. The terrain is made beforehand, so this is the work
        // that stays on the game's own thread: four chunks a tick enter, nearest first, as `Game` does it.
        "fly" => {
            let terrain = Arc::new(Overworld::new(42));
            let end = o.ticks / 16;
            let columns: Vec<i32> = (-o.radius..=end + o.radius).collect();
            let r = o.radius;
            let ready: HashMap<_, _> = std::thread::scope(|s| {
                let parts: Vec<_> = columns.chunks(columns.len().div_ceil(4)).map(|part| {
                    let terrain = terrain.clone();
                    s.spawn(move || part.iter().flat_map(|&x| (-r - 20..=r + 20).map(move |z| (x, z)))
                        .map(|(x, z)| ((x, z), terrain.generate(x, z))).collect::<Vec<_>>())
                }).collect();
                parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
            });
            let made: Arc<dyn Generator> = Arc::new(Timed { terrain, ready });
            let source: Source = Arc::new(move |_, _| (made.clone(), None));
            let mut game = new_game(42, source);
            game.load_around_player(3, |_| {});
            let (x0, z0) = game.player().map_or((0.0, 0.0), |p| (p.x, p.z));
            let generator = game.world.generator.clone().unwrap();
            play("tick", &mut game, o.ticks, |game, n| {
                if let Some(p) = game.player_mut() {
                    let (yaw, pitch) = (p.yaw, p.pitch);
                    p.place(x0 + n as f64, 110.0, z0, yaw, pitch);
                    (p.motion_x, p.motion_y, p.motion_z, p.fall_distance) = (0.0, 0.0, 0.0, 0.0);
                }
                let (px, pz) = game.player_chunk();
                let mut missing: Vec<_> = square(r).map(|(dx, dz)| (dx * dx + dz * dz, px + dx, pz + dz))
                    .filter(|&(_, cx, cz)| !game.world.has_chunk(cx, cz)).collect();
                missing.sort_unstable();
                for (_, cx, cz) in missing.into_iter().take(4) { game.world.insert_generated(generator.generate(cx, cz)); }
            });
        }
        // A long trip in one direction through a saved world, 20 blocks a second, with all chunks in range loaded
        // as in "fly". Chunks are never dropped, so whatever looks at all of them gets slower and slower.
        // Chunks enter between the measured ticks. Each line is about the last 400 ticks before it.
        "trip" => {
            let dir = std::env::temp_dir().join(format!("melon_trip_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            unseeded::reset(42);
            melon_core::block::glue::seed_block_rand(42);
            let live = LIVE.load(Relaxed);
            let mut game = Game::open(&dir, "w", "w", 42).expect("a new save");
            game.load_radius = 0;
            if let Some(p) = game.player_mut() { p.rand = melon_core::java_random::JavaRandom::new(119); }
            let (x0, z0) = game.player().map_or((0.0, 0.0), |p| (p.x, p.z));
            let generator = game.world.generator.clone().unwrap();
            let r = o.radius;
            let (mut plain, mut saving) = (Times::default(), Times::default());
            let mut digest = Digest(1);
            let mut goals = [1000, 2000, 3000, 4500, 6000, 7500].into_iter().filter(|&g| g <= o.chunks).peekable();
            let mut n = 0;
            while let Some(&goal) = goals.peek() {
                if let Some(p) = game.player_mut() {
                    let (yaw, pitch) = (p.yaw, p.pitch);
                    p.place(x0 + n as f64, 110.0, z0, yaw, pitch);
                    (p.motion_x, p.motion_y, p.motion_z, p.fall_distance) = (0.0, 0.0, 0.0, 0.0);
                    p.living.health = 20;
                }
                let (px, pz) = game.player_chunk();
                let mut missing: Vec<_> = square(r).map(|(dx, dz)| (dx * dx + dz * dz, px + dx, pz + dz))
                    .filter(|&(_, cx, cz)| !game.world.has_chunk(cx, cz)).collect();
                missing.sort_unstable();
                for (_, cx, cz) in missing.into_iter().take(4) { game.world.insert_generated(generator.generate(cx, cz)); }
                let times = if (game.world.time + 1) % 40 == 0 { &mut saving } else { &mut plain };
                times.measure(|| game.tick());
                digest.events(&mut game.world);
                n += 1;
                for (t, keep) in [(&mut plain, 390), (&mut saving, 10)] {
                    if t.0.len() > keep { t.0.remove(0); t.1.remove(0); }
                }
                if game.world.chunks.len() < goal { continue; }
                goals.next();
                plain.line("tick");
                saving.line("autosave");
                let w = &mut game.world;
                println!("  {:<12} chunks={} tick={n} entities={} tiles={} due={} light queue={} memory={} MB", "", w.chunks.len(),
                    w.entities.len(), w.tile_entities.iter().count(), w.scheduled_ticks().iter().count(), w.pending_light(), (LIVE.load(Relaxed) - live) >> 20);
            }
            digest.world(&mut game.world);
            println!("  {:<12} hash={:016x}", "", digest.0);
            drop(game);
            let _ = std::fs::remove_dir_all(&dir);
        }
        "nether" => {
            let mut game = new_game(42, unsaved_terrain());
            game.travel();
            game.load_around_player(o.radius, |_| {});
            play("tick", &mut game, o.ticks, |_, _| {});
        }
        // The real thing, workers and all, in real time (or `--pace` ms per tick). Not repeatable to the bit.
        "stream" => {
            let mut game = new_game(42, unsaved_terrain());
            game.load_radius = o.radius;
            let (x0, z0) = game.player().map_or((0.0, 0.0), |p| (p.x, p.z));
            let (mut times, mut missing) = (Times::default(), Vec::new());
            for n in 0..o.ticks {
                let start = Instant::now();
                if let Some(p) = game.player_mut() {
                    let (yaw, pitch) = (p.yaw, p.pitch);
                    p.place(x0 + n as f64, 110.0, z0, yaw, pitch);
                    (p.motion_x, p.motion_y, p.motion_z, p.fall_distance) = (0.0, 0.0, 0.0, 0.0);
                }
                times.measure(|| game.tick());
                game.world.drain_events();
                let (px, pz) = game.player_chunk();
                missing.push(square(o.radius).filter(|(x, z)| !game.world.has_chunk(px + x, pz + z)).count());
                std::thread::sleep(Duration::from_millis(o.pace).saturating_sub(start.elapsed()));
            }
            times.line("tick");
            let settled = missing.iter().position(|&m| m == 0);
            let late = &mut missing[(o.ticks / 2) as usize..];
            late.sort_unstable();
            println!("  {:<12} everything in range first loaded at tick {settled:?}; later missing median={} worst={} of {}", "",
                late[late.len() / 2], late[late.len() - 1], (2 * o.radius + 1).pow(2));
        }
        _ => panic!("no scenario {name}"),
    }
}

fn main() {
    let mut o = Options { runs: 1, ticks: 1200, radius: 14, pace: 50, chunks: 6000 };
    let mut names = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut number = || args.next().and_then(|n| n.parse::<u64>().ok()).expect("a number");
        match a.as_str() {
            "--runs" => o.runs = number() as usize,
            "--ticks" => o.ticks = number() as i32,
            "--radius" => o.radius = number() as i32,
            "--pace" => o.pace = number(),
            "--chunks" => o.chunks = number() as usize,
            _ => names.push(a),
        }
    }
    if names.is_empty() { names = ["gen", "fill", "save", "idle", "walk", "fly", "nether"].map(String::from).to_vec(); }
    for run in 0..o.runs {
        for name in &names {
            println!("{name} (run {})", run + 1);
            scenario(name, &o);
        }
    }
}
