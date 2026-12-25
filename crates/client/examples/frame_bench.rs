//! Times the frames of a real client without a window: `frame_bench [seconds of play] [--still]`.
//!
//! The world is new, at Far render distance, and the player runs through it. The game clock moves 1/60 second per
//! frame however long the frame took, so every run plays the same ticks. Terrain and meshes come from worker
//! threads, so what a single frame has to do differs a little between runs.

use melon_client::app::{App, Config, Parts};
use melon_client::audio::{engine::Engine, Seeds, SoundManager};
use melon_client::figures::Figures;
use melon_client::gui::Resources;
use melon_client::menus::Menus;
use melon_client::options::Options;
use melon_client::painter::Painter;
use melon_client::play::{records::Records, Worlds};
use melon_client::plug::StartRequest;
use melon_client::render::Renderer;
use melon_client::timer::Now;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::rc::Rc;
use std::time::{Duration, Instant};

const SIZE: (i32, i32) = (1280, 720);
const FRAMES_PER_SECOND: usize = 60;
const STEP_NS: i64 = 1_000_000_000 / FRAMES_PER_SECOND as i64;
/// Give up on a world that does not load.
const LONGEST_LOAD: Duration = Duration::from_secs(120);

/// Processor cycles this thread has used. Unlike wall time they leave out waiting for a processor.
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
fn cycles() -> u64 {
    0
}

/// Wall time in ms and million cycles of one frame.
type Cost = (f64, f64);

fn show(name: &str, costs: &[Cost]) {
    let line = |mut v: Vec<f64>| {
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        v.sort_by(f64::total_cmp);
        let at = |part: f64| v.get((v.len().saturating_sub(1) as f64 * part) as usize).copied().unwrap_or(0.0);
        format!("median={:.2} p99={:.2} worst={:.2} mean={mean:.2}", at(0.5), at(0.99), at(1.0))
    };
    println!("{name:8} n={} Mcycles {}", costs.len(), line(costs.iter().map(|c| c.1).collect()));
    println!("{:8} ms {}", "", line(costs.iter().map(|c| c.0).collect()));
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let seconds = words.iter().find_map(|w| w.parse().ok()).unwrap_or(30usize);
    let still = words.iter().any(|w| w == "--still");
    let dir = std::env::temp_dir().join(format!("melon_frames_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder for the world");

    let options = Options::default();
    let surface = Renderer::new_offscreen(SIZE.0 as u32, SIZE.1 as u32);
    let resources = Resources::load(&surface).expect("the Beta 1.7.3 jar");
    let saves = dir.join("saves");
    let records = Records::open(&dir, "Bench", &String::from_utf8_lossy(&surface.resource("achievement/map.txt").unwrap_or_default()));
    let parts = Parts {
        models: Box::new(Figures::new(resources.font.clone())),
        gui: Box::new(Menus::new(resources, saves.clone(), 0)),
        renderer: Box::new(Painter::new(surface, &dir, &options, 0)),
        sessions: Box::new(Worlds { saves, records: Rc::new(RefCell::new(records)) }),
        audio: SoundManager::new(Box::new(Engine::new(true)), Seeds::from_time(), &options),
    };
    let config = Config {
        resources: None, username: "Bench".into(), size: SIZE, fullscreen: false, ignore_focus: true, dir: dir.clone(),
    };
    let time = Rc::new(Cell::new(0i64));
    let clock = time.clone();
    let now = move || Now { wall_ms: clock.get() / 1_000_000, mono_ns: clock.get() };
    let mut app = App::new(config, parts, Box::new(now));
    let port = app.driver.listen(0).expect("a control port");
    app.start(StartRequest::Local { name: "bench".into(), folder: "bench".into(), seed: 42 });
    let frame = |app: &mut App| {
        time.set(time.get() + STEP_NS);
        let (start, used) = (Instant::now(), cycles());
        app.frame();
        (start.elapsed().as_secs_f64() * 1e3, (cycles() - used) as f64 / 1e6)
    };

    let load = Instant::now();
    while !app.in_world() || app.is_loading() {
        assert!(load.elapsed() < LONGEST_LOAD, "the world did not load");
        frame(&mut app);
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("loading  {:.2}s", load.elapsed().as_secs_f64());

    let mut control = TcpStream::connect(("127.0.0.1", port)).expect("the control port");
    if !still {
        writeln!(control, "keys W+SPACE {}", seconds * 20).expect("a command");
    }
    // Keep the replies from piling up.
    let replies = BufReader::new(control.try_clone().expect("a second handle"));
    std::thread::spawn(move || replies.lines().map_while(Result::ok).for_each(|l| eprintln!("{l}")));

    let frames = seconds * FRAMES_PER_SECOND;
    let (mut ticking, mut quiet) = (Vec::new(), Vec::new());
    for _ in 0..frames {
        let ticks = app.ticks_run();
        let cost = frame(&mut app);
        if app.ticks_run() == ticks { quiet.push(cost) } else { ticking.push(cost) }
        // Workers get the time they would have between the frames of a real game.
        std::thread::sleep(Duration::from_nanos(STEP_NS as u64).saturating_sub(Duration::from_secs_f64(cost.0 / 1e3)));
    }
    show("no tick", &quiet);
    show("tick", &ticking);
    println!("{}", app.state_json());
    let _ = app.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
