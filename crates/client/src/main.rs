//! Command line of the client.

use melon_client::app::{App, Config, Parts};
use melon_client::audio::{engine::Engine, Seeds, SoundManager};
use melon_client::figures::Figures;
use melon_client::gui::Resources;
use melon_client::crash;
use melon_client::host::{self, Deadline, End};
use melon_client::memory::Memory;
use melon_client::menus::Menus;
use melon_client::options::OptionsFile;
use melon_client::painter::{show_splash, Painter};
use melon_client::play::{records::Records, Worlds};
use melon_client::plug::StartRequest;
use melon_client::render::{jar, Renderer};
use melon_client::stepped::Stepped;
use melon_client::timer::Now;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const USAGE: &str = "melon-client [username] [options]
  --username NAME      player name (default Player and a number)
  --connect HOST[:PORT] join a server at once
  --world FOLDER       open a single player world at once
  --seed N             seed when --world creates a world
  --dir DIR            options, saves and screenshots (default %APPDATA%/.melon)
  --resources DIR      Beta resources folder with the sounds
  --no-audio           never open the sound card
  --size WxH           window size (default 854x480)
  --fullscreen
  --control PORT       listen for commands on 127.0.0.1; 0 picks a port
  --offscreen          run without a window
  --deadline SECONDS   stop after this time (default 120 with --control or --offscreen)
  --stepped SEED       time moves only by control commands, and randomness is fixed
  --smoke TICKS        run the game without graphics and print where the player ends up";

const SCRIPTED_DEADLINE: u64 = 120;
const DEFAULT_PORT: u16 = 25565;

#[derive(Default)]
struct Args {
    username: Option<String>,
    start: Option<StartRequest>,
    seed: i64,
    dir: Option<PathBuf>,
    resources: Option<PathBuf>,
    no_audio: bool,
    size: Option<(i32, i32)>,
    fullscreen: bool,
    control: Option<u16>,
    offscreen: bool,
    deadline: Option<u64>,
    smoke: Option<u64>,
    stepped: Option<i64>,
}

impl Args {
    fn is_scripted(&self) -> bool {
        self.control.is_some() || self.offscreen || self.smoke.is_some() || self.deadline.is_some()
    }
}

fn main() {
    crash::watch();
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("melon-client: {e}");
            std::process::exit(1);
        }
    };
    // A script cannot close a message box.
    let is_scripted = args.is_scripted();
    let code = crash::guard(|| run(args)).and_then(|r| r).unwrap_or_else(|e| {
        if is_scripted {
            eprintln!("melon-client: {e}");
        } else {
            crash::show(&e);
        }
        1
    });
    std::process::exit(code);
}

fn parse_args(mut words: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args::default();
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--username" => args.username = Some(value()?),
            "--connect" => args.start = Some(parse_server(&value()?)?),
            "--world" => {
                let folder = value()?;
                args.start = Some(StartRequest::Local { name: folder.clone(), folder, seed: 0 });
            }
            "--seed" => args.seed = number(&value()?)?,
            "--dir" => args.dir = Some(value()?.into()),
            "--resources" => args.resources = Some(value()?.into()),
            "--no-audio" => args.no_audio = true,
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').ok_or("--size needs WIDTHxHEIGHT")?;
                args.size = Some((number(w)?, number(h)?));
            }
            "--fullscreen" => args.fullscreen = true,
            "--control" => args.control = Some(number(&value()?)?),
            "--offscreen" => args.offscreen = true,
            "--deadline" => args.deadline = Some(number(&value()?)?),
            "--smoke" => args.smoke = Some(number(&value()?)?),
            "--stepped" => args.stepped = Some(number(&value()?)?),
            "--help" => return Err(USAGE.into()),
            _ if word.starts_with("--") => return Err(format!("unknown option {word}\n{USAGE}")),
            _ if args.username.is_none() => args.username = Some(word),
            _ => return Err(format!("unexpected argument {word}")),
        }
    }
    if let Some(StartRequest::Local { seed, .. }) = &mut args.start {
        *seed = args.seed;
    }
    Ok(args)
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("not a valid number: {text}"))
}

fn parse_server(text: &str) -> Result<StartRequest, String> {
    let (host, port) = text.split_once(':').unwrap_or((text, ""));
    let port = if port.is_empty() { DEFAULT_PORT } else { number(port)? };
    Ok(StartRequest::Remote { host: host.into(), port })
}

fn run(args: Args) -> Result<i32, String> {
    if let Some(ticks) = args.smoke {
        smoke(ticks);
        return Ok(0);
    }
    if args.stepped.is_some() && !(args.offscreen && args.control.is_some()) {
        return Err("--stepped needs --offscreen and --control".into());
    }
    let scripted = args.control.is_some() || args.offscreen;
    jar::check()?;
    let limit = args.deadline.or(scripted.then_some(SCRIPTED_DEADLINE));
    let deadline = Deadline::start(limit.map(Duration::from_secs));

    let stepped = args.stepped.map(Stepped::new);
    let clock = || -> Box<dyn FnMut() -> Now> { stepped.as_ref().map_or(Box::new(Now::read), |s| Box::new(s.clock())) };

    let dir = args.dir.or_else(default_dir).ok_or("no home folder found, use --dir")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let options = OptionsFile::new(&dir).load();
    let size = args.size.unwrap_or((854, 480));
    let config = Config {
        resources: args.resources.or_else(find_resources),
        username: args.username.unwrap_or_else(made_up_name),
        size,
        fullscreen: args.fullscreen,
        ignore_focus: scripted,
        dir: dir.clone(),
    };
    let username = config.username.clone();
    let parts = |mut surface: Renderer, size: (i32, i32)| -> Result<Parts, String> {
        show_splash(&mut surface, &dir, &options, size);
        let audio = SoundManager::new(Box::new(Engine::new(args.no_audio)), Seeds::from_time(), &options);
        let mut resources = Resources::load(&surface).ok_or("The font of Minecraft Beta 1.7.3 could not be read.")?;
        Rc::make_mut(&mut resources.font).set_anaglyph(options.anaglyph);
        let guid_map = surface.resource("achievement/map.txt").unwrap_or_default();
        let records = Records::open(&dir, &username, &String::from_utf8_lossy(&guid_map));
        let saves = dir.join("saves");
        let mut painter = Painter::new(surface, &dir, &options, args.stepped.unwrap_or(Now::read().mono_ns));
        painter.fixed_seed = args.stepped;
        let font = resources.font.clone();
        let mut menus = Menus::new(resources, saves.clone(), clock()().wall_ms);
        if args.stepped.is_some() {
            menus.memory = || Memory { max: 1, total: 0, free: 0 };
        }
        Ok(Parts {
            models: Box::new(Figures::new(font)),
            gui: Box::new(menus),
            renderer: Box::new(painter),
            sessions: Box::new(Worlds { saves, records: Rc::new(RefCell::new(records)) }),
            audio,
        })
    };
    let prepare = |app: &mut App| -> Result<(), String> {
        if let Some(port) = args.control {
            let port = app.driver.listen(port).map_err(|e| format!("control port: {e}"))?;
            println!("CONTROL {port}");
        }
        if let Some(request) = args.start {
            app.start(request);
        }
        Ok(())
    };

    let end = if args.offscreen {
        let surface = Renderer::new_offscreen(size.0 as u32, size.1 as u32);
        let mut app = App::new(config, parts(surface, size)?, clock());
        app.stepped = stepped;
        prepare(&mut app)?;
        host::run_offscreen(&mut app, deadline)
    } else {
        let (events, window) = host::create_window(size, args.fullscreen)?;
        let surface = Renderer::new_windowed(window.clone())?;
        let inner = window.inner_size();
        let mut app = App::new(config, parts(surface, (inner.width as i32, inner.height as i32))?, Box::new(Now::read));
        prepare(&mut app)?;
        host::run_window(&mut app, events, window, deadline)?
    };
    match end {
        End::Quit => Ok(0),
        End::Deadline => {
            eprintln!("melon-client: stopped by the deadline");
            Ok(host::DEADLINE_EXIT_CODE)
        }
        End::Failed(e) => Err(e),
    }
}

/// Beta's name for a player who gives none.
fn made_up_name() -> String {
    let name = format!("Player{}", Now::read().wall_ms % 1000);
    #[cfg(feature = "extras")]
    let name = melon_client::extras::keep_name(name);
    name
}

/// Melon keeps its own folder, so the real game's options and worlds stay as they are.
fn default_dir() -> Option<PathBuf> {
    match std::env::var_os("APPDATA") {
        Some(base) => Some(PathBuf::from(base).join(".melon")),
        None => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".melon")),
    }
}

/// The resources folder of an installed Beta: `MELON_BETA_RESOURCES`, the official launcher's
/// folder, or a Prism Launcher instance.
fn find_resources() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MELON_BETA_RESOURCES") {
        return Some(dir.into());
    }
    let base = PathBuf::from(std::env::var_os("APPDATA")?);
    let has_sounds = |dir: &PathBuf| dir.join("newsound").is_dir() || dir.join("sound").is_dir();
    let mut candidates = vec![base.join(".minecraft/resources")];
    for instance in std::fs::read_dir(base.join("PrismLauncher/instances")).into_iter().flatten().flatten() {
        candidates.push(instance.path().join("minecraft/resources"));
        candidates.push(instance.path().join(".minecraft/resources"));
    }
    candidates.into_iter().find(has_sounds)
}

fn smoke(ticks: u64) {
    let mut game = melon_core::game::Game::new(1);
    for i in 0..ticks {
        if let Some(player) = game.player_mut() {
            let controls = &mut player.player_mut().controls;
            (controls.forward, controls.jump) = (true, i % 40 == 0);
        }
        game.tick();
    }
    let (x, y, z) = game.player().map_or((0.0, 0.0, 0.0), |p| (p.x, p.y, p.z));
    println!("SMOKE ticks={} x={x:.3} y={y:.3} z={z:.3} chunks_loaded={}", game.ticks, game.world.chunks.len());
}
