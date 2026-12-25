//! Our side of tools/test_live_parity.py: plays the scripts of tools/game_cases.py in the real client, through
//! [`App`], the interface and a single player session, with key and mouse events and a scripted clock. Only
//! the graphics card and the sound card are left out. Prints what crates/core/examples/game_probe.rs prints.

#[allow(dead_code)]
#[path = "../../core/examples/game_probe.rs"]
mod game_probe;

use game_probe::{seed_of_player, Probe};
use melon_client::app::{App, Config, HostRequest, Parts};
use melon_client::audio::{self, AudioBackend, Listener, Seeds, SoundManager};
use melon_client::entity_render::{world_blocks::WorldBlocks, Canvas, Surroundings};
use melon_client::figures::Figures;
use melon_client::gui::{font::Font, lang, EntityView, Lang, Resources};
use melon_client::input::KeyEvent;
use melon_client::menus::Menus;
use melon_client::options::Options;
use melon_client::painter::viewer;
use melon_client::play::source::{Climates, Source};
use melon_client::play::{local::Local, records::Records};
use melon_client::plug::*;
use melon_client::render::batch::{Blend, Vertex};
use melon_client::render::jar::Archive;
use melon_client::render::mat::Mat;
use melon_client::render::particles::Particles;
use melon_client::render::source::fluid_at_eyes;
use melon_client::render::tint::ColorMaps;
use melon_client::render::weather::Splashes;
use melon_client::timer::Now;
use melon_core::block;
use melon_core::game::{spawn_player, unsaved_terrain, Game};
use melon_core::java_random::JavaRandom;
use melon_core::world::World;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type SharedRecords = Rc<RefCell<Records>>;
const SIZE: (i32, i32) = (854, 480);
/// Frames are drawn at 40 per second, so every second one runs a tick.
const FRAME_MS: i64 = 25;

// --- stand-ins for drawing and sound ---

/// Halfway to the next tick, it writes down what the painter would get: the camera, and all that the real entity
/// drawing makes, in the words of tools/oracle/live/LiveEyes.java.
struct Onlooker {
    seen: Rc<RefCell<Option<Vec<String>>>>,
    climates: Climates,
    maps: ColorMaps,
    ticks: i32,
    splashes: Splashes,
}

/// Mean and mean distance from it, in units of 1e-5.
fn digest(line: &mut String, values: impl Iterator<Item = f32> + Clone) {
    let n = values.clone().count() as f64;
    let mean = values.clone().map(f64::from).sum::<f64>() / n;
    let spread = values.map(|v| (f64::from(v) - mean).abs()).sum::<f64>() / n;
    numbers(line, [mean, spread]);
}

fn numbers(line: &mut String, values: impl IntoIterator<Item = f64>) {
    for v in values {
        *line += &format!(" {}", (v * 1e5).round() as i64);
    }
}

impl Onlooker {
    fn layers(&self, stage: &str, mut canvas: Canvas, out: &mut Vec<String>) {
        let on = |b: bool, yes: &'static str, no: &'static str| if b { yes } else { no };
        let (layers, lines) = canvas.take_layers();
        for l in layers.iter().filter(|l| !l.batch.verts.is_empty()) {
            let b = &l.batch;
            let blend = match b.blend {
                Blend::None => "off",
                Blend::Alpha => "770,771",
                Blend::Additive => "770,1",
                Blend::AddColor => "1,1",
                _ => "other",
            };
            let depth = if !b.depth_test { "off" } else { on(l.depth_equal, "equal", "lequal") };
            let (write, alpha, cull) = (on(b.depth_write, "write", "nowrite"), on(l.alpha_test, "alpha", "noalpha"), on(l.cull, "cull", "nocull"));
            let mut line = format!("  view {stage} {}|{blend}|{depth}|{write}|{alpha}|{cull} {}", b.texture, b.verts.len());
            for k in 0..9 {
                let hidden = b.texture.contains("misc/shadow.png") && (5..8).contains(&k) || b.texture.is_empty() && (k == 3 || k == 4);
                let value = move |v: &Vertex| if hidden { 0.0 } else { [v.pos[0], v.pos[1], v.pos[2], v.uv[0], v.uv[1], v.color[0], v.color[1], v.color[2], v.color[3]][k] };
                digest(&mut line, b.verts.iter().map(value));
            }
            out.push(line);
        }
        for l in &lines {
            let mut line = format!("  view {stage} line {}", l.points.len());
            (0..3).for_each(|k| digest(&mut line, l.points.iter().map(|p| p[k])));
            numbers(&mut line, [0.0; 4]);
            (0..4).for_each(|k| digest(&mut line, std::iter::once(l.color[k])));
            out.push(line);
        }
    }

    fn look(&self, frame: &Frame, models: &mut dyn EntityModels, out: &mut Vec<String>) {
        let Some(w) = &frame.world else { return };
        let (options, partial, third) = (frame.options, w.partial, w.camera.third_person);
        let source = Source { world: w.session.world(), climates: &self.climates };
        let viewer = viewer(w.session);
        let eye = viewer.eye(partial);
        let mut add = |name: &str, values: &[f64]| {
            let mut line = format!("  view {name}");
            numbers(&mut line, values.iter().copied());
            out.push(line);
        };
        let flat = |m: [[f32; 4]; 4]| m.concat().into_iter().map(f64::from).collect::<Vec<_>>();
        add("eye", &eye);
        add("moved-eye", &viewer.moved_eye(partial));
        add("camera", &flat(viewer.view(Mat::identity(), &source, partial, self.ticks, options.view_bobbing, third)));
        add("fov", &[viewer.fov(partial, fluid_at_eyes(&source, viewer.pos)).into()]);
        add("hand", &flat(viewer.hand_view(Mat::identity(), partial, options.view_bobbing)));

        let mesh = melon_client::render::block_mesh::Options { fancy: options.fancy_graphics, smooth: options.ambient_occlusion, anaglyph: options.anaglyph };
        let blocks = WorldBlocks { world: &source, maps: &self.maps, options: mesh };
        let sight = Sight { camera: eye, sees: &|_| true, world: &source, blocks: &blocks };
        let first = !third && !viewer.sleeping;
        for (stage, name, is_shown) in [(Stage::Entities, "entities", true), (Stage::Hand, "hand", first), (Stage::Overlays, "overlays", first)] {
            if is_shown {
                let mut c = Canvas::new();
                models.draw(stage, w, options, &sight, &mut c);
                self.layers(name, c, out);
            }
        }
        for figure in frame.gui.iter().flat_map(|l| &l.layer.entities) {
            let mut c = Canvas::in_space(figure.matrix, figure.lights);
            models.figure(figure, w, options, &source, &mut c);
            self.layers("figure", c, out);
        }
    }
}

impl Renderer for Onlooker {
    fn resize(&mut self, _: u32, _: u32) {}
    fn world_changed(&mut self) {}
    fn block_changed(&mut self, _: i32, _: i32, _: i32) {}
    fn reload_chunks(&mut self) {}
    fn reload_textures(&mut self) {}
    fn tick(&mut self, session: Option<&dyn Session>, options: &Options, events: &mut Vec<WorldEvent>) {
        let Some(s) = session else { return };
        self.ticks += 1;
        self.climates.follow(s.world().seed);
        let source = Source { world: s.world(), climates: &self.climates };
        let mut drops = Particles::new(0);
        if let Some(sound) = self.splashes.tick(&source, viewer(s).pos, self.ticks, options.fancy_graphics, &mut drops) {
            let ([x, y, z], name) = (sound.pos, sound.name.into());
            events.push(WorldEvent::Sound { name, x, y, z, volume: sound.volume, pitch: sound.pitch });
        }
    }
    fn world_event(&mut self, _: &WorldEvent, _: &dyn Session) {}
    fn draw(&mut self, frame: &Frame, models: &mut dyn EntityModels) {
        if let Some(w) = &frame.world {
            self.climates.follow(w.session.world().seed);
        }
        if let Some(out) = &mut *self.seen.borrow_mut() {
            self.look(frame, models, out);
        }
    }
    fn read_pixels(&mut self) -> Option<Image> {
        None
    }
    fn take_chunk_updates(&mut self) -> u32 {
        0
    }
}

/// The real entity drawing, with a count of how often the hand was made to dip.
struct Watching {
    figures: Figures,
    dips: Rc<Cell<u32>>,
}

impl EntityModels for Watching {
    fn before_hand(&mut self, session: &mut dyn Session) {
        self.figures.before_hand(session);
    }
    fn draw(&mut self, stage: Stage, world: &WorldFrame, options: &Options, sight: &Sight, out: &mut Canvas) {
        self.figures.draw(stage, world, options, sight, out);
    }
    fn picked_up(&mut self, item: &PickedUp, at: [f64; 3], world: &WorldFrame, options: &Options, sight: &Sight, out: &mut Canvas) {
        self.figures.picked_up(item, at, world, options, sight, out);
    }
    fn figure(&mut self, figure: &EntityView, world: &WorldFrame, options: &Options, light: &dyn Surroundings, out: &mut Canvas) {
        self.figures.figure(figure, world, options, light, out);
    }
    fn take_textures(&mut self) -> Vec<(String, Image)> {
        self.figures.take_textures()
    }
    fn hand(&mut self, action: HandAction) {
        self.dips.set(self.dips.get() + 1);
        self.figures.hand(action);
    }
    fn tick(&mut self, session: &dyn Session) {
        self.figures.tick(session);
    }
    fn drawn(&self) -> usize {
        self.figures.drawn()
    }
}

/// Every sound name in the jar. The step sounds of a block have the name of its material.
const SOUNDS: &str = "ambient.cave.cave ambient.weather.rain ambient.weather.thunder fire.fire fire.ignite liquid.water
    mob.chicken mob.chickenhurt mob.chickenplop mob.cow mob.cowhurt mob.creeper mob.creeperdeath mob.ghast.charge
    mob.ghast.death mob.ghast.fireball mob.ghast.moan mob.ghast.scream mob.pig mob.pigdeath mob.sheep mob.skeleton
    mob.skeletonhurt mob.slime mob.slimeattack mob.spider mob.spiderdeath mob.wolf.bark mob.wolf.death mob.wolf.growl
    mob.wolf.hurt mob.wolf.panting mob.wolf.shake mob.wolf.whine mob.zombie mob.zombiedeath mob.zombiehurt
    mob.zombiepig.zpig mob.zombiepig.zpigangry mob.zombiepig.zpigdeath mob.zombiepig.zpighurt note.bassattack note.bd
    note.harp note.hat note.snare portal.portal portal.travel portal.trigger random.bow random.click random.door_close
    random.door_open random.drr random.explode random.fizz random.fuse random.glass random.hurt random.pop random.splash
    step.cloth step.grass step.gravel step.sand step.stone step.wood tile.piston.in tile.piston.out";

/// Writes down the sounds that reach the sound card, in the words of the oracle.
struct Ears(Rc<RefCell<Vec<String>>>);

impl Ears {
    fn add(&self, value: f32) {
        if let Some(line) = self.0.borrow_mut().last_mut() {
            *line += &format!(" {:x}", value.to_bits());
        }
    }
}

impl AudioBackend for Ears {
    fn start(&mut self) {}
    fn create(&mut self, s: &audio::Source) {
        let name = s.entry.file.trim_end_matches(".ogg").replace('/', ".");
        // Which of the two door sounds it is, chance decides.
        let name = if name.starts_with("random.door_") { "random.door".into() } else { name };
        let kind = if s.streaming { "record " } else if s.range.is_none() { "interface " } else { "" };
        self.0.borrow_mut().push(format!("{kind}{name}"));
        if s.range.is_some() {
            s.pos.iter().for_each(|v| self.add(*v));
        }
        if let Some(range) = s.range.filter(|_| !s.streaming) {
            self.add(range);
        }
    }
    fn set_pitch(&mut self, _: &str, pitch: f32) {
        self.add(pitch);
    }
    fn set_volume(&mut self, name: &str, volume: f32) {
        if name.starts_with("sound_") {
            self.add(volume);
        }
    }
    fn play(&mut self, _: &str) {}
    fn stop(&mut self, _: &str) {}
    fn is_playing(&mut self, _: &str) -> bool {
        false
    }
    fn set_listener(&mut self, _: Listener) {}
}

/// The real interface. It gives a player who respawns the generator that the script wants, notices the hint about
/// the inventory, and counts how often the pause menu is drawn, because each time saves a few chunks.
struct Watched {
    menus: Menus,
    player_seed: Rc<Cell<i64>>,
    player: i32,
    hinted: Rc<Cell<bool>>,
    pauses: Rc<Cell<u32>>,
}

impl Watched {
    fn look(&mut self, ctx: &mut GuiContext) {
        let Some(session) = ctx.session.as_deref_mut() else { return };
        let Some(id) = session.player_entity().map(|e| e.id) else { return };
        if std::mem::replace(&mut self.player, id) != id {
            if let Some(e) = session.world_mut().entity_mut(id) {
                e.rand = JavaRandom::new(self.player_seed.get());
            }
        }
    }
}

impl Gui for Watched {
    fn open(&mut self, screen: Option<Screen>, ctx: &mut GuiContext) {
        self.look(ctx);
        self.menus.open(screen, ctx);
    }
    fn screen(&self) -> Option<ScreenInfo> {
        self.menus.screen()
    }
    fn resize(&mut self, ctx: &mut GuiContext) {
        self.menus.resize(ctx);
    }
    fn read_input(&mut self, begins: bool) {
        self.menus.read_input(begins);
    }
    fn key(&mut self, ch: char, code: i32, ctx: &mut GuiContext) {
        self.menus.key(ch, code, ctx);
    }
    fn mouse_down(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext) {
        self.menus.mouse_down(x, y, button, ctx);
    }
    fn mouse_up(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext) {
        self.look(ctx);
        self.menus.mouse_up(x, y, button, ctx);
    }
    fn tick_hud(&mut self, ctx: &mut GuiContext) {
        self.menus.tick_hud(ctx);
    }
    fn tick_screen(&mut self, ctx: &mut GuiContext) {
        self.menus.tick_screen(ctx);
    }
    fn chat_line(&mut self, text: &str) {
        self.menus.chat_line(text);
    }
    fn chat_translated(&mut self, key: &str) {
        self.menus.chat_translated(key);
    }
    fn record_title(&mut self, title: &str) {
        self.menus.record_title(title);
    }
    fn achievement(&mut self, index: usize, now: i64) {
        self.menus.achievement(index, now);
    }
    fn inventory_hint(&mut self, now: i64) {
        self.hinted.set(true);
        self.menus.inventory_hint(now);
    }
    fn draw(&mut self, frame: &GuiFrame, ctx: &mut GuiContext, out: &mut Vec<GuiLayer>) {
        if self.menus.screen().is_some_and(|s| s.name == "Pause") {
            self.pauses.set(self.pauses.get() + 1);
        }
        self.menus.draw(frame, ctx, out);
    }
}

// --- the session ---

/// Hands over a game that is made already.
struct Starter {
    game: Rc<RefCell<Option<Game>>>,
    records: SharedRecords,
}

impl SessionFactory for Starter {
    fn start(&mut self, _: &StartRequest, username: &str) -> Box<dyn Loader> {
        let game = self.game.borrow_mut().take().expect("one game for each case");
        let mut local = Local::new(game, username, self.records.clone());
        local.load_radius = Some(0);
        Box::new(Ready(Some(Box::new(local))))
    }

    fn save_stats(&mut self) {
        self.records.borrow_mut().save();
    }
}

struct Ready(Option<Box<dyn Session>>);

impl Loader for Ready {
    fn poll(&mut self) -> LoadStep {
        LoadStep::Ready(self.0.take().expect("polled once"))
    }
}

/// The interface's texts and font, without a renderer.
fn resources() -> Resources {
    let jar = Archive::open_default().expect("the Beta jar");
    let read = |path: &str| jar.read(path).unwrap_or_default();
    let text = |path: &str| String::from_utf8_lossy(&read(path)).into_owned();
    let files = ["lang/en_US.lang", "lang/stats_US.lang"].map(read);
    Resources {
        font: Rc::new(Font::new(&jar.image("font/default.png").expect("font"), lang::allowed_chars(&text("font.txt")))),
        lang: Lang::parse(files.iter().map(Vec::as_slice)),
        splashes: lang::splashes(&text("title/splashes.txt")),
    }
}

struct Live {
    app: App,
    probe: Probe,
    records: SharedRecords,
    heard: Rc<RefCell<Vec<String>>>,
    seen: Rc<RefCell<Option<Vec<String>>>>,
    dips: Rc<Cell<u32>>,
    hinted: Rc<Cell<bool>>,
    pauses: Rc<Cell<u32>>,
    now: Rc<Cell<Now>>,
}

impl Live {
    /// Start the client and enter the world of a `case` line, or of a `home` line: there the folder has the world, the
    /// options and the statistics of the last run.
    fn start(line: &str, words: &[&str], dir: &std::path::Path) -> Self {
        let mut probe = Probe::new();
        probe.quiet = true;
        probe.run(words, line);
        let game = Rc::new(RefCell::new(probe.game.take()));
        let jar = Archive::open_default().expect("the Beta jar");
        let home = (words[0] == "home").then(|| std::path::PathBuf::from(std::env::var_os("MELON_SAVES").expect("MELON_SAVES")));
        let records = home.as_ref().map_or_else(Records::in_memory, |home| {
            Records::open(home, "Player", &String::from_utf8_lossy(&jar.read("achievement/map.txt").expect("the list of statistics")))
        });
        let records = Rc::new(RefCell::new(records));
        let dir = home.as_deref().unwrap_or(dir);
        let options = Options::default();
        let seeds = Seeds { manager: 0, sounds: 0, records: 0, music: 0 };
        let player_seed = Rc::new(Cell::new(seed_of_player(probe.seed)));
        let player = game.borrow().as_ref().map_or(0, |g| g.player_id);
        let username = game.borrow().as_ref().and_then(|g| g.player()).map_or("Player".into(), |e| e.player().name.clone());
        let heard = Rc::new(RefCell::new(Vec::new()));
        let mut audio = SoundManager::new(Box::new(Ears(heard.clone())), seeds, &options);
        for name in SOUNDS.split_whitespace() {
            let file = format!("newsound/{}.ogg", name.replace('.', "/"));
            audio.add_resource(&file, file.as_ref());
        }
        for name in ["13", "cat"] {
            audio.add_resource(&format!("streaming/{name}.ogg"), name.as_ref());
        }
        let image = |name: &str| jar.image(name).expect("a picture in the jar");
        let maps = ColorMaps::new(&image("misc/grasscolor.png"), &image("misc/foliagecolor.png"));
        let seen = Rc::new(RefCell::new(None));
        let dips = Rc::new(Cell::new(0));
        let hinted = Rc::new(Cell::new(false));
        let pauses = Rc::new(Cell::new(0));
        let resources = resources();
        let parts = Parts {
            models: Box::new(Watching { figures: Figures::new(resources.font.clone()), dips: dips.clone() }),
            renderer: Box::new(Onlooker { seen: seen.clone(), climates: Climates::new(0), maps, ticks: 0, splashes: Splashes::default() }),
            gui: Box::new(Watched { menus: Menus::new(resources, dir.join("saves"), 1_000_000), player_seed, player, hinted: hinted.clone(), pauses: pauses.clone() }),
            sessions: Box::new(Starter { game, records: records.clone() }),
            audio,
        };
        let config = Config { dir: dir.into(), resources: None, username, size: SIZE, fullscreen: false, ignore_focus: true };
        let now = Rc::new(Cell::new(Now { wall_ms: 1_000_000, mono_ns: 0 }));
        let clock = now.clone();
        let mut app = App::new(config, parts, Box::new(move || clock.get()));
        app.start(StartRequest::Local { folder: String::new(), name: String::new(), seed: 0 });
        app.frame();
        // Trades places with the session's game while the script looks at or changes that one.
        probe.game = Some(Game::from_world(World::new(), unsaved_terrain(), spawn_player));
        heard.borrow_mut().clear();
        hinted.set(false);
        Self { app, probe, records, heard, seen, dips, hinted, pauses, now }
    }

    /// Let the script work on the game that the client plays.
    fn with_game<R>(&mut self, call: impl FnOnce(&mut Probe) -> R) -> R {
        let (progress, prev_progress) = self.app.dig_progress();
        let session: &mut dyn Any = self.app.session().expect("a world");
        let game = session.downcast_mut::<Local>().expect("single player").game_mut();
        std::mem::swap(game, self.probe.game.as_mut().unwrap());
        let ours = self.probe.game.as_mut().unwrap();
        self.records.borrow_mut().swap(&mut ours.stats);
        if let Some(e) = ours.player_mut() {
            e.player_mut().hand_dips = self.dips.get();
            let digging = &mut e.player_mut().digging;
            (digging.progress, digging.prev_progress) = (progress, prev_progress);
        }
        let result = call(&mut self.probe);
        let ours = self.probe.game.as_mut().unwrap();
        self.records.borrow_mut().swap(&mut ours.stats);
        std::mem::swap(game, ours);
        result
    }

    fn wait(&mut self, ms: i64) {
        let t = self.now.get();
        self.now.set(Now { wall_ms: t.wall_ms + ms, mono_ns: t.mono_ns + ms * 1_000_000 });
        self.app.frame();
        for request in self.app.take_requests() {
            // Letting go of the pointer puts it in the middle of the window.
            if let HostRequest::Grab(false) = request {
                self.app.input.move_pointer(SIZE.0 / 2, SIZE.1 / 2 - 1);
                // The figure in the inventory looks at where the pointer was a frame ago.
                self.app.frame();
            }
        }
    }

    fn pulse(&mut self) {
        self.probe.count += 1;
        let (seed, count, before) = (self.probe.seed, self.probe.count, self.app.ticks_run());
        self.with_game(|p| game_probe::reset(&mut p.game.as_mut().unwrap().world, seed, count, p.hands));
        while self.app.ticks_run() == before {
            self.wait(FRAME_MS);
        }
        assert_eq!(self.app.ticks_run(), before + 1, "two ticks in one frame");
    }

    /// The tick in which the button "Save and quit to title" is clicked.
    fn leave(&mut self) {
        self.pulse();
        assert!(self.app.session().is_none(), "still in the world");
        println!("left");
    }

    fn tick(&mut self) {
        self.pulse();
        self.with_game(|p| p.dump_tick());
        if self.hinted.take() {
            println!("  hint");
        }
        for line in self.heard.borrow_mut().drain(..) {
            println!("  sound {line}");
        }
        *self.seen.borrow_mut() = Some(Vec::new());
        self.wait(FRAME_MS);
        for line in self.seen.borrow_mut().take().into_iter().flatten() {
            println!("{line}");
        }
        if let n @ 1.. = self.pauses.take() {
            println!("  pause menu drawn {n}");
        }
    }

    /// Window pixel over the middle of a slot or button of the open screen, if it has that one.
    fn point(&mut self, what: &str, number: i32) -> Option<(i32, i32)> {
        let size = self.app.size();
        let (w, h) = (size.width, size.height);
        let (x, y) = match (what, number) {
            ("slot", 0..) => {
                let place = self.with_game(|p| p.game.as_ref().unwrap().player().and_then(|e| e.player().window.as_ref().map(|w| w.at)));
                let kind = match place? {
                    block::Screen::Inventory => ContainerKind::Inventory,
                    block::Screen::Workbench(_) => ContainerKind::Workbench,
                    block::Screen::Furnace(_) => ContainerKind::Furnace,
                    block::Screen::Dispenser(_) => ContainerKind::Dispenser,
                    block::Screen::Chest(_) | block::Screen::Cart(_) => ContainerKind::Chest(3),
                    block::Screen::LargeChest(..) => ContainerKind::Chest(6),
                };
                let height = if let ContainerKind::Chest(rows) = kind { 114 + rows * 18 } else { 166 };
                let slot = *kind.slots().get(number as usize)?;
                ((w - 176) / 2 + slot.0 + 8, (h - height) / 2 + slot.1 + 8)
            }
            ("button", _) => {
                let name = self.app.screen_name();
                let y = match (name.as_str(), number) {
                    ("GameOver", 1) => 72,
                    ("GameOver", 2) => 96,
                    ("Pause", 4) => 8,
                    ("Pause", 5 | 6) => 32,
                    ("Pause", 0) => 80,
                    ("Pause", 1) => 104,
                    ("sign", 0) => 120,
                    ("options", 200) => h / 6 + 168 - h / 4,
                    _ => panic!("no button {number} on {name}"),
                };
                (w / 2 - 100 + 10 + if number == 6 { 102 } else { 0 }, h / 4 + y + 10)
            }
            _ => (1, 1),
        };
        Some(((x * SIZE.0 + SIZE.0 / 2) / w, SIZE.1 - 1 - ((h - 1 - y) * SIZE.1 + SIZE.1 / 2) / h))
    }

    fn run(&mut self, line: &str, words: &[&str]) {
        let n = |i: usize| words[i].parse::<i32>().expect("a number");
        let no_screen = self.app.screen_name().is_empty();
        let input = &mut self.app.input;
        match words[0] {
            "tick" => (0..n(1)).for_each(|_| self.tick()),
            "leave" => self.leave(),
            "mouse" => input.push_button(n(1), n(2) == 1),
            "wheel" => input.push_wheel(n(1)),
            "key" => input.push_key(KeyEvent { code: n(1), down: n(2) == 1, ch: words.get(3).and_then(|w| w.chars().next()).unwrap_or('\0') }, false),
            "escape" => {
                if !no_screen {
                    for down in [true, false] {
                        input.push_key(KeyEvent { code: 1, down, ch: '\0' }, false);
                    }
                }
            }
            "point" if no_screen => {}
            "if-over" => {
                if self.app.screen_name() == "GameOver" {
                    self.run(line, &words[1..]);
                }
            }
            "point" => {
                if let Some((x, y)) = self.point(words[1], n(2)) {
                    self.app.input.move_pointer(x, y);
                }
            }
            "turn" => {
                input.add_motion(n(1).into(), n(2).into());
                self.wait(0);
            }
            "difficulty" => self.app.options.difficulty = n(1),
            _ => self.with_game(|p| p.run(words, line)),
        }
    }
}

fn main() {
    let dir = std::env::temp_dir().join(format!("melon-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp folder");
    let mut live: Option<Live> = None;
    for line in std::io::read_to_string(std::io::stdin()).expect("script").lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.first() {
            None => {}
            Some(&("case" | "home")) => {
                let mut started = Live::start(line, &words, &dir);
                started.with_game(|p| p.dump(true));
                live = Some(started);
            }
            Some(_) => live.as_mut().expect("case comes first").run(line, &words),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
