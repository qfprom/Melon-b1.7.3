//! Our side of tools/test_client_tick_parity.py: drives `App::tick` with scripted input over parts that
//! write down the calls they get. Same script and output as tools/oracle/app/TickOracle.java.

#[path = "support/recorder.rs"]
mod recorder;

use melon_client::app::{App, Config, HostRequest, Parts};
use melon_client::audio::{Seeds, SoundManager};
use melon_client::entity_render::{Canvas, Surroundings};
use melon_client::figures::Figures;
use melon_client::gui::{lang, font::Font, EntityView, Lang, Resources};
use melon_client::input::{KeyEvent, MoveInput};
use melon_client::menus::Menus;
use melon_client::options::Options;
use melon_client::play::picked_item;
use melon_client::plug::*;
use melon_client::render::jar::Archive;
use melon_client::timer::Now;
use melon_core::entity::{new_player, Entity, PlayerData};
use melon_core::item::{Inventory, ItemStack};
use melon_core::world::World;
use recorder::{bits, Log, Recorder};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type Shared<T> = Rc<RefCell<T>>;

/// What the script controls in the world.
#[derive(Default)]
struct Script {
    remote: bool,
    pick: Option<Pick>,
    blocks: HashMap<(i32, i32, i32), u8>,
    use_result: bool,
    air_result: bool,
    consumed: i32,
    health: i32,
    asleep: bool,
}

struct Scripted {
    stage: Shared<Script>,
    log: Shared<Log>,
    world: World,
    /// The player in the world, who has the things in hand.
    me: i32,
    /// The slot in hand as the server knows it.
    told_slot: usize,
}

impl Scripted {
    fn add(&self, line: String) {
        self.log.borrow_mut().lines.push(line);
    }
    fn inventory(&mut self) -> &mut Inventory {
        &mut self.world.entity_mut(self.me).expect("player").player_mut().inventory
    }
}

impl Session for Scripted {
    fn is_remote(&self) -> bool {
        self.stage.borrow().remote
    }
    fn world(&self) -> &World {
        &self.world
    }
    fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    fn player(&self) -> PlayerView {
        let s = self.stage.borrow();
        PlayerView { health: s.health, sleeping: s.asleep, ..PlayerView::default() }
    }
    fn turn(&mut self, _: f32, _: f32) {}
    fn tick(&mut self, m: MoveInput, _: &Options, _: Show) {
        self.add(format!("tick {} {} {} {}", bits(m.strafe), bits(m.forward), m.jump, m.sneak));
    }
    fn drain_events(&mut self, _: &mut Vec<WorldEvent>) {}
    fn pick(&mut self, _: f32) -> Option<Pick> {
        self.stage.borrow().pick
    }
    fn held(&self) -> Option<(i32, i32)> {
        self.world.entity(self.me)?.player().held().map(|s| (s.id.into(), s.count.into()))
    }
    fn swing(&mut self) {
        self.add("swing".into());
    }
    fn attack(&mut self, entity: i32) {
        self.add(format!("attack {entity}"));
    }
    fn interact(&mut self, entity: i32) {
        self.add(format!("interact {entity}"));
    }
    fn use_on_block(&mut self, x: i32, y: i32, z: i32, face: i32) -> bool {
        self.add(format!("use {x} {y} {z} {face}"));
        let (used, consumed) = (self.stage.borrow().use_result, self.stage.borrow().consumed);
        let inventory = self.inventory();
        if let Some(mut held) = inventory.selected_stack() {
            held.count -= consumed as i8;
            inventory.set_selected(Some(held).filter(|s| s.count != 0));
        }
        used
    }
    fn use_item(&mut self) -> bool {
        self.add("air".into());
        self.stage.borrow().air_result
    }
    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.stage.borrow().blocks.get(&(x, y, z)).copied().unwrap_or(0)
    }
    fn dig_speed(&self, x: i32, y: i32, z: i32) -> f32 {
        // The oracle's player harvests nothing, so only the hardness counts.
        let hardness = melon_core::blocks::def(self.block_id(x, y, z)).hardness;
        if hardness < 0.0 { 0.0 } else { 1.0 / hardness / 100.0 }
    }
    fn report_slot(&mut self) {
        let slot = self.inventory().selected;
        if self.is_remote() && std::mem::replace(&mut self.told_slot, slot) != slot {
            self.add(format!("slot {slot}"));
        }
    }
    fn hit_block(&mut self, x: i32, y: i32, z: i32, face: i32) {
        self.add(format!("hit {x} {y} {z} {face}"));
    }
    fn click_block(&mut self, x: i32, y: i32, z: i32) {
        // Only the door has a click action among the blocks of the script.
        if self.block_id(x, y, z) == 64 {
            self.add(format!("click {x} {y} {z}"));
        }
    }
    fn break_block(&mut self, x: i32, y: i32, z: i32, face: i32, dug: bool) {
        if dug && self.is_remote() {
            self.add(format!("dug {x} {y} {z} {face}"));
        }
        self.add(format!("break {x} {y} {z}"));
        self.stage.borrow_mut().blocks.remove(&(x, y, z));
    }
    fn select_slot(&mut self, slot: i32) {
        self.inventory().selected = slot as usize;
    }
    fn scroll_slot(&mut self, amount: i32) {
        self.inventory().scroll(amount);
    }
    fn pick_block(&mut self, x: i32, y: i32, z: i32) {
        let item = picked_item(self.block_id(x, y, z));
        self.inventory().select_item(item);
    }
    fn drop_item(&mut self) {
        self.add("drop".into());
    }
    fn respawn(&mut self, _: Show) {}
    fn chat(&mut self, text: &str) {
        self.add(format!("chat {text}"));
    }
    fn player_entity(&self) -> Option<&Entity> {
        self.world.entity(self.me)
    }
    fn close(&mut self, _: Show) -> Result<(), Unsaved> {
        Ok(())
    }
}

struct Factory(Shared<Script>, Shared<Log>);
struct Ready(Option<Box<dyn Session>>);

impl SessionFactory for Factory {
    fn start(&mut self, _: &StartRequest, _: &str) -> Box<dyn Loader> {
        let mut world = World::new();
        let mut player = new_player("Tester");
        player.player_mut().local = true;
        world.spawn_entity(player);
        let me = world.entities.first().expect("the player").id;
        Box::new(Ready(Some(Box::new(Scripted { stage: self.0.clone(), log: self.1.clone(), world, me, told_slot: 0 }))))
    }
}
impl Loader for Ready {
    fn poll(&mut self) -> LoadStep {
        LoadStep::Ready(self.0.take().expect("polled once"))
    }
}

struct Watcher(Shared<Log>);

impl Renderer for Watcher {
    fn resize(&mut self, _: u32, _: u32) {}
    fn world_changed(&mut self) {}
    fn block_changed(&mut self, _: i32, _: i32, _: i32) {}
    fn reload_chunks(&mut self) {}
    fn reload_textures(&mut self) {}
    fn tick(&mut self, _: Option<&dyn Session>, _: &Options, _: &mut Vec<WorldEvent>) {
        self.0.borrow_mut().lines.push("renderer".into());
    }
    fn world_event(&mut self, event: &WorldEvent, _: &dyn Session) {
        if let WorldEvent::BlockHit { x, y, z, face } = event {
            self.0.borrow_mut().lines.push(format!("chips {x} {y} {z} {face}"));
        }
    }
    fn draw(&mut self, _: &Frame, _: &mut dyn EntityModels) {}
    fn read_pixels(&mut self) -> Option<Image> {
        None
    }
    fn take_chunk_updates(&mut self) -> u32 {
        0
    }
}

/// The real hand, and a note of what made it dip.
struct Hand(Shared<Log>, Shared<Figures>);

impl EntityModels for Hand {
    fn draw(&mut self, _: Stage, _: &WorldFrame, _: &Options, _: &Sight, _: &mut Canvas) {}
    fn picked_up(&mut self, _: &PickedUp, _: [f64; 3], _: &WorldFrame, _: &Options, _: &Sight, _: &mut Canvas) {}
    fn figure(&mut self, _: &EntityView, _: &WorldFrame, _: &Options, _: &dyn Surroundings, _: &mut Canvas) {}
    fn take_textures(&mut self) -> Vec<(String, Image)> {
        Vec::new()
    }
    fn hand(&mut self, action: HandAction) {
        let word = if action == HandAction::Used { "used" } else { "placed" };
        self.0.borrow_mut().lines.push(word.into());
        self.1.borrow_mut().hand(action);
    }
    fn tick(&mut self, session: &dyn Session) {
        self.1.borrow_mut().tick(session);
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

struct Game {
    app: App,
    stage: Shared<Script>,
    log: Shared<Log>,
    figures: Shared<Figures>,
    now: Rc<Cell<Now>>,
    /// Requests from the time of loading, for the next line.
    kept: Vec<HostRequest>,
}

fn start(remote: bool, dir: &Path, sounds: &Path) -> Game {
    let mut game = launch(remote, dir, sounds);
    game.app.start(StartRequest::Local { folder: String::new(), name: String::new(), seed: 0 });
    enter(game)
}

/// The game at its title screen.
fn launch(remote: bool, dir: &Path, sounds: &Path) -> Game {
    let _ = std::fs::remove_file(dir.join("options.txt"));
    let stage = Rc::new(RefCell::new(Script { remote, health: 20, ..Script::default() }));
    let log = Shared::<Log>::default();
    let now = Rc::new(Cell::new(Now { wall_ms: 1_000_000, mono_ns: 1_000_000_000 }));
    let seeds = Seeds { manager: 0, sounds: 0, records: 0, music: 0 };
    let mut audio = SoundManager::new(Box::new(Recorder(log.clone())), seeds, &Options::default());
    audio.add_resources(sounds);
    let figures = Rc::new(RefCell::new(Figures::new(resources().font)));
    let parts = Parts {
        renderer: Box::new(Watcher(log.clone())),
        gui: Box::new(Menus::new(resources(), dir.join("saves"), 0)),
        models: Box::new(Hand(log.clone(), figures.clone())),
        sessions: Box::new(Factory(stage.clone(), log.clone())),
        audio,
    };
    let config = Config {
        dir: dir.into(),
        resources: Some(sounds.into()),
        username: "Tester".into(),
        size: (854, 480),
        fullscreen: false,
        ignore_focus: false,
    };
    let clock = now.clone();
    let app = App::new(config, parts, Box::new(move || clock.get()));
    Game { app, stage, log, figures, now, kept: Vec::new() }
}

/// Lets a world that has been chosen load.
fn enter(mut game: Game) -> Game {
    game.app.frame();
    game.app.take_requests();
    game.log.borrow_mut().lines.clear();
    // The first frame has run some ticks already, which raised the hand.
    *game.figures.borrow_mut() = Figures::new(resources().font);
    game
}

/// Starts a world from the screens, or joins a server, and presses keys while it loads.
fn load(how: &str, keys: &[i32], dir: &Path, sounds: &Path) -> Game {
    let mut game = launch(how == "joined", dir, sounds);
    let app = &mut game.app;
    // The first frame runs ticks that nothing here should see.
    app.frame();
    let click = |app: &mut App, x: i32, y: i32| {
        app.input.move_pointer(x, y);
        app.input.push_button(0, true);
    };
    if how == "joined" {
        app.start(StartRequest::Remote { host: "nowhere".into(), port: 0 });
        app.tick();
    } else {
        // Singleplayer, then the only world of the list, which stands in the middle.
        click(app, 426, 236);
        app.tick();
        app.input.push_button(0, false);
        app.tick();
        assert_eq!(app.screen_name(), "worlds");
        app.frame();
        click(app, 426, 212);
        app.frame();
        app.input.push_button(0, false);
        app.frame();
        if how == "button" {
            // Play Selected World
            click(app, 268, 396);
            app.tick();
        } else {
            click(app, 426, 212);
            app.frame();
        }
        app.input.push_button(0, false);
    }
    assert!(app.is_loading(), "{how} starts nothing");
    for key in keys.chunks(2) {
        app.input.push_key(KeyEvent { code: key[0], down: key[1] == 1, ch: '\0' }, false);
    }
    app.frame();
    let fullscreen: Vec<_> = app.take_requests().into_iter().filter(|r| matches!(r, HostRequest::Fullscreen(_))).collect();
    game.kept = fullscreen;
    game.log.borrow_mut().lines.clear();
    *game.figures.borrow_mut() = Figures::new(resources().font);
    game
}

fn wait(now: &Cell<Now>, ms: i64) {
    let t = now.get();
    now.set(Now { wall_ms: t.wall_ms + ms, mono_ns: t.mono_ns + ms * 1_000_000 });
}

fn player(app: &mut App) -> &mut PlayerData {
    let world = app.session().expect("a world").world_mut();
    world.entities.first_mut().expect("the player").player_mut()
}

fn main() {
    let dir = std::env::temp_dir().join(format!("melon-tick-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp folder");
    let script = std::io::read_to_string(std::io::stdin()).expect("script");
    let mut lines = script.lines();
    let sounds = PathBuf::from(lines.next().and_then(|l| l.strip_prefix("sounds ")).expect("the sound folder"));
    let (storage, mut level, _) = melon_core::save::open_world(&dir.join("saves"), "World", "World", 1).expect("a world");
    storage.save_level(&mut level, None).expect("a level file");
    drop(storage);
    let mut game = start(false, &dir, &sounds);
    for line in lines {
        let mut words = line.split(' ');
        let word = words.next().unwrap_or("");
        if word == "load" {
            let how = words.next().expect("a way to load");
            let keys: Vec<i32> = words.map(|w| w.parse().expect("number")).collect();
            game = load(how, &keys, &dir, &sounds);
            continue;
        }
        let v: Vec<i32> = words.map(|w| w.parse().expect("number")).collect();
        let Game { app, stage, log, figures, now, kept } = &mut game;
        match word {
            "start" => game = start(v[0] == 1, &dir, &sounds),
            "button" => app.input.push_button(v[0], v[1] == 1),
            "wheel" => app.input.push_wheel(v[0]),
            "key" => app.input.push_key(KeyEvent { code: v[0], down: v[1] == 1, ch: '\0' }, false),
            "pick" => {
                stage.borrow_mut().pick = match v[..] {
                    [] => None,
                    [id] => Some(Pick::Entity(id)),
                    _ => Some(Pick::Block { x: v[0], y: v[1], z: v[2], face: v[3] }),
                }
            }
            "block" => drop(stage.borrow_mut().blocks.insert((v[0], v[1], v[2]), v[3] as u8)),
            "item" => {
                let stack = ItemStack::new(v[2] as i16, v[1] as i8, v[3] as i16);
                player(app).inventory.slots[v[0] as usize] = Some(stack).filter(|s| s.count > 0);
            }
            // Nothing is used in a game that stands still.
            "wear" => {
                app.update_paused();
                if !app.state_json().contains("\"paused\":true") {
                    player(app).use_held(|s, _| if s.id > 255 { s.damage += v[0] as i16 });
                }
            }
            "result" => {
                let mut s = stage.borrow_mut();
                (s.use_result, s.air_result, s.consumed) = (v[0] == 1, v[1] == 1, v[2]);
            }
            "player" => {
                let mut s = stage.borrow_mut();
                (s.health, s.asleep) = (v[0], v[1] == 1);
            }
            "active" => app.set_active(v[0] == 1),
            "unfocused" => {
                // The window was active until now, then lost focus for this long.
                app.set_active(true);
                app.check_focus();
                app.set_active(false);
                let before = now.get();
                wait(now, v[0] as i64);
                app.check_focus();
                now.set(before);
                app.set_active(true);
            }
            "gap" => wait(now, v[0] as i64),
            _ => {
                app.update_paused();
                app.tick();
                let requests: Vec<_> = kept.drain(..).chain(app.take_requests()).collect();
                let slot = player(app).inventory.selected as i32;
                let state = app.tick_state(slot);
                let mut lines = std::mem::take(&mut log.borrow_mut().lines);
                let (held, height) = figures.borrow().in_hand();
                let held = held.map_or("-".into(), |s| format!("{}:{}", s.id, s.damage));
                lines.push(format!("hand {held} {} {}", bits(height.0), bits(height.1)));
                lines.extend(requests.iter().map(|r| match r {
                    HostRequest::Grab(on) => format!("grab {on}"),
                    HostRequest::Fullscreen(_) => "fullscreen".into(),
                    HostRequest::ShowFolder(_) => "folder".into(),
                    HostRequest::Exit => "exit".into(),
                }));
                lines.push(state);
                println!("{{\"log\":{lines:?}}}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
