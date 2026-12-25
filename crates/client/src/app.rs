//! The client itself: what happens in a frame and in a tick, and which screen or world is active.
//!
//! This module has no window and no sound card. A host (see `host.rs`) feeds it input, calls
//! [`App::frame`], and carries out the [`HostRequest`]s it returns. The order of work inside a tick
//! follows Beta, because input handling and world updates depend on it.

use crate::audio::{blocks::{self, Cue}, Seeds, SoundManager};
use crate::control::Driver;
use crate::digging::InSession;
use crate::input::{key, InputState, MouseLook, MoveKeys};
use crate::gui::model::ACHIEVEMENT_BASE;
use crate::gui::Pack;
use crate::options::{Bind, Effect, Options, OptionsFile, Setting};
use crate::plug::*;
use crate::screenshot;
use crate::stepped::{Stepped, Turn};
use crate::timer::{Now, Timer};
use melon_core::block;
use melon_core::digging::{Clicks, Digging};
use melon_core::java_random::JavaRandom;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::Duration;

/// Blocks clicking until the button is released, or until this many ticks pass.
const TICKS_PER_SECOND: f32 = 20.0;
/// Mouse events are thrown away when the last tick ended longer ago than this.
const STALE_MOUSE_MS: i64 = 200;
const PAUSE_WITHOUT_FOCUS_MS: i64 = 500;
const GRAPH_LENGTH: usize = 512;
/// The real client looks at a sixteenth of the chunk sections per frame to see which are in view.
const SETTLING_FRAMES: usize = 18;
/// Beta also writes changed statistics during play, this often.
const STATS_PERIOD: i32 = 100;

/// The replaceable parts of the client.
pub struct Parts {
    pub renderer: Box<dyn Renderer>,
    pub gui: Box<dyn Gui>,
    pub models: Box<dyn EntityModels>,
    pub sessions: Box<dyn SessionFactory>,
    pub audio: SoundManager,
}

pub struct Config {
    /// Holds options.txt, saves and screenshots.
    pub dir: PathBuf,
    /// Beta's resources folder with the sound files, if one was found.
    pub resources: Option<PathBuf>,
    pub username: String,
    pub size: (i32, i32),
    pub fullscreen: bool,
    /// Keep playing without window focus (control mode).
    pub ignore_focus: bool,
}

/// See [`App::show`].
pub enum Scripted {
    Chat(String),
    Record(String),
    Toast(usize),
    Screen(Option<Screen>),
    /// Leave the world for the title screen.
    Title,
    Event(WorldEvent),
}

/// What the window has to do after a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRequest {
    /// Capture the mouse and hide the pointer, or release it in the middle of the window.
    Grab(bool),
    Fullscreen(bool),
    /// Show a folder in the file manager.
    ShowFolder(PathBuf),
    Exit,
}

/// Times of the last 512 frames for the F3 graph.
struct FrameGraph {
    frames: Vec<i64>,
    ticks: Vec<i64>,
    next: usize,
    last_ns: Option<i64>,
}

/// Shown when a world could not be written.
pub const NOT_SAVED: &str = "The world could not be saved";

pub struct App {
    pub options: Options,
    options_file: OptionsFile,
    config: Config,
    parts: Parts,
    clock: Box<dyn FnMut() -> Now>,
    timer: Timer,
    pub input: InputState,
    look: MouseLook,
    move_keys: MoveKeys,
    session: Option<Box<dyn Session>>,
    loader: Option<(Box<dyn Loader>, Progress)>,
    /// The interface is being drawn.
    drawing: bool,
    /// Keys pressed while the world loads count in it.
    keeps_keys: bool,
    requests: Vec<HostRequest>,
    digging: Digging,
    pick: Option<Pick>,
    camera: CameraMode,
    hide_hud: bool,
    show_debug: bool,
    fullscreen: bool,
    /// The window has keyboard focus.
    active: bool,
    last_active_ms: i64,
    /// The mouse belongs to the game, not to a screen.
    captured: bool,
    paused: bool,
    ticks: i32,
    clicks: Clicks,
    last_tick_ms: i64,
    last_frame_ns: i64,
    last_progress_ms: i64,
    screenshot_key_held: bool,
    screenshots: Vec<PathBuf>,
    fps_text: String,
    frames_this_second: u32,
    second_started_ms: i64,
    graph: FrameGraph,
    packs: (Vec<Pack>, usize),
    /// Stands in for `Math.random`, which decides between the two door sounds.
    dice: JavaRandom,
    pub driver: Driver,
    /// Set when a script moves the time.
    pub stepped: Option<Stepped>,
    /// The game stopped at an error. Nothing is drawn any more.
    crashed: bool,
}

impl App {
    pub fn new(config: Config, parts: Parts, clock: Box<dyn FnMut() -> Now>) -> Self {
        let options_file = OptionsFile::new(&config.dir);
        let options = options_file.load();
        Self::with_options(config, parts, clock, options_file, options)
    }

    fn with_options(
        config: Config, parts: Parts, mut clock: Box<dyn FnMut() -> Now>, options_file: OptionsFile, options: Options,
    ) -> Self {
        let now = clock();
        block::set_fancy_leaves(false);
        let mut app = App {
            options,
            options_file,
            parts,
            timer: Timer::new(TICKS_PER_SECOND, now),
            clock,
            input: InputState::default(),
            look: MouseLook::default(),
            move_keys: MoveKeys::default(),
            session: None,
            loader: None,
            drawing: false,
            keeps_keys: false,
            requests: Vec::new(),
            digging: Digging::default(),
            pick: None,
            camera: CameraMode::default(),
            hide_hud: false,
            show_debug: false,
            fullscreen: config.fullscreen,
            active: true,
            last_active_ms: now.wall_ms,
            captured: false,
            paused: false,
            ticks: 0,
            clicks: Clicks::default(),
            last_tick_ms: now.wall_ms,
            last_frame_ns: now.mono_ns,
            last_progress_ms: 0,
            screenshot_key_held: false,
            screenshots: Vec::new(),
            fps_text: String::new(),
            frames_this_second: 0,
            second_started_ms: now.wall_ms,
            graph: FrameGraph { frames: vec![0; GRAPH_LENGTH], ticks: vec![0; GRAPH_LENGTH], next: 0, last_ns: None },
            packs: (Vec::new(), 0),
            dice: JavaRandom::new(now.mono_ns),
            driver: Driver::default(),
            stepped: None,
            crashed: false,
            config,
        };
        app.parts.audio.options_changed(&app.options);
        if app.options.sound != 0.0 || app.options.music != 0.0 {
            // Beta writes the file while it opens the sound card, so it exists from the first start.
            app.options_file.save(&app.options);
        }
        app.load_sounds();
        app.packs = app.parts.renderer.packs();
        app.open_screen(Some(Screen::MainMenu));
        app
    }

    // ------------------------------------------------------------------ state for the host

    pub fn size(&self) -> ScaledSize {
        ScaledSize::new(self.options.gui_scale, self.config.size.0, self.config.size.1)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.size = ((width as i32).max(1), (height as i32).max(1));
        self.parts.renderer.resize(width.max(1), height.max(1));
        self.with_gui(|gui, ctx| gui.resize(ctx));
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active || self.config.ignore_focus;
        if !active {
            self.input.release_all();
        }
    }

    /// The mouse is captured, so raw motion should be reported.
    pub fn is_captured(&self) -> bool {
        self.captured
    }

    pub fn allows_key_repeat(&self) -> bool {
        self.parts.gui.screen().is_some_and(|s| s.key_repeat)
    }

    pub fn take_requests(&mut self) -> Vec<HostRequest> {
        std::mem::take(&mut self.requests)
    }

    pub fn session(&mut self) -> Option<&mut (dyn Session + 'static)> {
        self.session.as_deref_mut()
    }

    pub fn ticks_run(&self) -> i32 {
        self.ticks
    }

    /// Damage to the block being dug, after the last tick and after the one before.
    pub fn dig_progress(&self) -> (f32, f32) {
        (self.digging.progress, self.digging.prev_progress)
    }

    /// Name of the open screen, or nothing in the game.
    pub fn screen_name(&self) -> String {
        self.parts.gui.screen().map_or(String::new(), |s| s.name)
    }

    /// A world is loaded and shown.
    pub fn in_world(&self) -> bool {
        self.session.is_some() && self.loader.is_none()
    }

    pub fn is_loading(&self) -> bool {
        self.loader.is_some()
    }

    pub fn quit(&mut self) {
        self.requests.push(HostRequest::Exit);
    }

    /// Save a picture of the next drawn frame to `path`.
    pub fn request_screenshot(&mut self, path: PathBuf) {
        self.screenshots.push(path);
    }

    pub fn start(&mut self, request: StartRequest) {
        if let Err(e) = self.leave_world() {
            eprintln!("{NOT_SAVED}: {e:?}");
        }
        let loader = self.parts.sessions.start(&request, &self.config.username);
        let joining = matches!(request, StartRequest::Remote { .. }).then_some(Joining::Connecting);
        self.loader = Some((loader, Progress { percent: -1, joining: joining.clone(), ..Default::default() }));
        // Only a double click in the list of worlds starts one from there, see `drop_keys`.
        self.keeps_keys = self.drawing;
        let screen = self.parts.gui.screen().map(|s| s.name);
        if joining.is_none() {
            self.with_gui(|gui, ctx| gui.open(None, ctx));
        } else if screen.as_deref() != Some("connecting") {
            self.open_screen(Some(Screen::Connecting));
        }
    }

    /// A server is being joined, which has screens of its own.
    fn is_joining(&self) -> bool {
        self.loader.as_ref().is_some_and(|(_, p)| p.joining.is_some())
    }

    /// Everything key presses can switch, in the order the tick harness prints it.
    pub fn tick_state(&self, slot: i32) -> String {
        let screen = self.parts.gui.screen().map_or("none".into(), |s| s.name);
        format!(
            "state {screen} {} {} {} {} {} {slot} {} {}",
            self.captured, self.hide_hud, self.show_debug, self.camera.third_person, self.camera.cinematic,
            self.options.render_distance, self.paused
        )
    }

    /// One JSON line describing the client, for scripts.
    pub fn state_json(&self) -> String {
        use crate::control::json_string;
        let mut out = String::from("{");
        let screen = self.parts.gui.screen().map_or("null".into(), |s| json_string(&s.name));
        out += &format!("\"screen\":{screen},\"ticks\":{},\"paused\":{},", self.ticks, self.paused);
        let world = self.session.as_ref().map(|s| (s.world().time, s.world().entities.len())).unwrap_or_default();
        out += &format!("\"time\":{},\"entities\":{},", world.0, world.1);
        out += &format!("\"captured\":{},\"fps\":{},", self.captured, json_string(&self.fps_text));
        out += &format!("\"third_person\":{},\"hide_hud\":{},", self.camera.third_person, self.hide_hud);
        out += &format!("\"size\":[{},{}],", self.config.size.0, self.config.size.1);
        match &self.loader {
            Some((_, p)) => {
                out += &format!("\"loading\":{{\"title\":{},\"stage\":{},\"percent\":{}}},", json_string(&p.title), json_string(&p.stage), p.percent)
            }
            None => out += "\"loading\":null,",
        }
        match &self.session {
            Some(s) => {
                let p = s.player();
                out += &format!("\"remote\":{},\"pos\":[{},{},{}],", s.is_remote(), p.pos[0], p.pos[1], p.pos[2]);
                out += &format!("\"yaw\":{},\"pitch\":{},\"health\":{},", p.angles.yaw, p.angles.pitch, p.health);
                match self.pick {
                    Some(Pick::Block { x, y, z, face }) => {
                        out += &format!("\"pick\":{{\"block\":[{x},{y},{z}],\"face\":{face},\"id\":{}}}}}", s.block_id(x, y, z))
                    }
                    Some(Pick::Entity(id)) => out += &format!("\"pick\":{{\"entity\":{id}}}}}"),
                    None => out += "\"pick\":null}",
                }
            }
            None => out += "\"remote\":null}",
        }
        out
    }

    // ------------------------------------------------------------------ frame

    /// Advance time, run the ticks that are due, and draw.
    pub fn frame(&mut self) {
        if self.stepped.is_some() {
            return self.stepped_frame();
        }
        let now = (self.clock)();
        self.run_driver();
        self.poll_loader();
        if self.paused && self.session.is_some() {
            // The picture stays still while paused, but menu ticks go on.
            let partial = self.timer.partial;
            self.timer.advance(now);
            self.timer.partial = partial;
        } else {
            self.timer.advance(now);
        }

        self.tick_and_draw(self.timer.ticks, self.timer.partial);
        self.check_screenshot_key();
        self.take_screenshots();

        self.update_paused();
        self.count_frame();
        self.pace();
    }

    fn tick_and_draw(&mut self, ticks: i32, partial: f32) {
        let tick_start = (self.clock)().mono_ns;
        if self.loader.is_none() || self.is_joining() {
            for _ in 0..ticks {
                self.tick();
            }
        }
        // How far light spreads in a tick depends on the frame rate in Beta. For scripts it always finishes.
        if let (Some(_), Some(s)) = (&self.stepped, &mut self.session) {
            while s.world_mut().update_lighting() {}
        }
        let tick_time = (self.clock)().mono_ns - tick_start;

        let player = self.session.as_ref().map(|s| s.player());
        self.parts.audio.update_listener(player.as_ref(), partial);
        if player.is_some_and(|p| p.in_wall) {
            self.camera.third_person = false;
        }

        self.check_focus();
        self.apply_mouse_look();
        // The graph already shows the frame it is drawn in.
        if self.show_debug {
            self.graph.push((self.clock)().mono_ns, tick_time);
        } else {
            self.graph.last_ns = Some((self.clock)().mono_ns);
        }
        self.draw(partial);
        self.driver.frame_done();

        if !self.active && self.fullscreen {
            self.toggle_fullscreen();
        }
    }

    // ------------------------------------------------------------------ stepped time

    // SWARM-STUB: this section is glue of the picture scripts (tools/visual_parity.py).

    /// Carry out commands, then the next frame that one of them asked for.
    fn stepped_frame(&mut self) {
        self.run_driver();
        self.poll_loader();
        let Some(turn) = self.stepped.as_mut().and_then(|s| s.turns.pop_front()) else { return };
        for _ in 0..turn.ticks {
            if let Some(s) = &mut self.stepped {
                s.advance();
                if let Some(session) = &mut self.session {
                    s.reseed_world(session.world_mut());
                }
            }
        }
        self.still_frame(turn.ticks, turn.partial);
    }

    /// The same land around the player in both games, so that distant mobs live and vanish alike.
    pub fn load_land(&mut self, radius: i32) -> Result<(), String> {
        let (Some(stepped), Some(s)) = (&self.stepped, &mut self.session) else { return Err("no world".into()) };
        let [x, _, z] = s.player().pos.map(|c| c.floor() as i32 >> 4);
        let world = s.world_mut();
        for cx in x - radius..=x + radius {
            for cz in z - radius..=z + radius {
                world.load_chunk(cx, cz);
            }
        }
        while world.update_lighting() {}
        stepped.enter(world);
        Ok(())
    }

    /// Another player, as a server would report him, for pictures without a server.
    pub fn add_stranger(&mut self, name: &str, [x, y, z]: [f64; 3], yaw: f32, item: i32) -> Result<(), String> {
        let (Some(stepped), Some(s)) = (&self.stepped, &mut self.session) else { return Err("no world".into()) };
        let mut e = melon_core::entity::new_player(name);
        (e.y_offset, e.step_height, e.no_clip, e.living.puppet) = (0.0, 0.0, true, true);
        e.place_exactly(x, y, z, yaw, 0.0);
        if item != 0 {
            let inventory = &mut e.player_mut().inventory;
            inventory.slots[inventory.selected] = Some(melon_core::item::ItemStack::new(item as i16, 1, 0));
        }
        s.world_mut().spawn_entity(e);
        stepped.enter(s.world_mut());
        Ok(())
    }

    /// The real client draws an unknown number of frames while chunks load. A script counts them.
    fn still_frame(&mut self, ticks: i32, partial: f32) {
        self.fps_text = "60 fps, 0 chunk updates".into();
        self.parts.renderer.finish_chunks();
        self.tick_and_draw(ticks, partial);
        self.update_paused();
    }

    /// Queue `frames` frames with `ticks` ticks before each.
    pub fn step(&mut self, frames: i32, ticks: i32, partial: Option<f32>) {
        if let Some(s) = &mut self.stepped {
            s.partial = partial.unwrap_or(s.partial);
            s.turns.extend((0..frames).map(|_| Turn { ticks, partial: s.partial }));
        }
    }

    pub fn has_turns(&self) -> bool {
        self.stepped.as_ref().is_some_and(|s| !s.turns.is_empty())
    }

    /// Bring the picture to rest without moving the world: load all land in sight, let the view adapt
    /// to the light for `ticks` ticks, and draw some frames.
    pub fn settle(&mut self, ticks: i32) {
        if let Some(s) = &mut self.session {
            s.load_all(&self.options);
        }
        for _ in 0..ticks {
            let mut events = Vec::new();
            self.parts.renderer.tick(self.session.as_deref(), &self.options, &mut events);
            if let Some(s) = &self.session {
                self.parts.models.tick(s.as_ref());
            }
        }
        let partial = self.stepped.as_ref().map_or(1.0, |s| s.partial);
        for _ in 0..SETTLING_FRAMES {
            self.still_frame(0, partial);
        }
    }

    /// The last frame, without drawing another.
    pub fn save_picture(&mut self, path: &std::path::Path) -> Result<(), String> {
        let image = self.parts.renderer.read_pixels().ok_or("no picture")?;
        screenshot::write_png(path, &image).map_err(|e| e.to_string())
    }

    /// Script a thing that a game would rarely show by itself.
    pub fn show(&mut self, event: Scripted) {
        let now = (self.clock)().wall_ms;
        match event {
            Scripted::Chat(text) => self.parts.gui.chat_line(&text),
            Scripted::Record(title) => self.parts.gui.record_title(&title),
            Scripted::Toast(index) => self.parts.gui.achievement(index, now),
            Scripted::Screen(screen) => self.open_screen(screen),
            Scripted::Title => {
                if self.leave_world().is_err() {
                    eprintln!("{NOT_SAVED}");
                }
                self.open_screen(Some(Screen::MainMenu));
            }
            Scripted::Event(event) => {
                if let Some(s) = self.session.as_deref() {
                    self.parts.renderer.world_event(&event, s);
                }
            }
        }
    }

    /// Carry out commands from the control port.
    fn run_driver(&mut self) {
        let mut driver = std::mem::take(&mut self.driver);
        driver.run(self);
        self.driver = driver;
    }

    /// Single player stops while a screen that pauses the game is open. So do water, lava and fire behind the title.
    pub fn update_paused(&mut self) {
        self.paused = self.session.as_ref().is_none_or(|s| !s.is_remote())
            && self.parts.gui.screen().is_some_and(|s| s.pauses_game);
    }

    /// Open the pause menu when the window has been without focus for a while.
    pub fn check_focus(&mut self) {
        let now = (self.clock)().wall_ms;
        if self.active {
            self.last_active_ms = now;
        } else if now - self.last_active_ms > PAUSE_WITHOUT_FOCUS_MS && self.loader.is_none() {
            self.open_pause_menu();
        }
    }

    fn apply_mouse_look(&mut self) {
        if !self.captured {
            return;
        }
        let (dx, dy) = self.input.take_motion();
        let (yaw, pitch) = self.look.rotation(dx, dy, &self.options, self.camera.cinematic);
        if let Some(s) = &mut self.session {
            s.turn(yaw, pitch);
        }
    }

    fn draw(&mut self, partial: f32) {
        let size = self.size();
        let pointer = self.input.pointer;
        let dig_progress = self.digging.shown(partial);
        let hide_hud = self.hide_hud;
        let mut layers = Vec::new();

        if let Some(s) = self.session.as_deref_mut().filter(|_| self.loader.is_none()) {
            self.pick = s.pick(partial);
        }

        let (frames, ticks) = if self.show_debug { (self.graph.frames.clone(), self.graph.ticks.clone()) } else { Default::default() };
        let fps = self.fps_text.clone();
        let lines = self.debug_lines();
        let next = self.graph.next;
        let debug = self.show_debug.then_some(DebugInfo { lines: &lines, fps: &fps, frame_times: &frames, tick_times: &ticks, next });
        let loading = self.loader.as_ref().map(|(_, p)| p.clone());
        let frame = GuiFrame {
            partial, mouse: size.to_gui(pointer.0, pointer.1), pressed: self.input.is_button_down(0), hide_hud, in_world: self.session.is_some(),
            debug, dig_progress, loading: loading.as_ref(),
        };
        self.drawing = true;
        self.with_gui(|gui, ctx| gui.draw(&frame, ctx, &mut layers));
        self.drawing = false;

        if !self.camera.third_person && !hide_hud {
            if let Some(s) = self.session.as_deref_mut().filter(|s| !s.player().sleeping) {
                self.parts.models.before_hand(s);
            }
        }
        let world = self.session.as_deref().filter(|_| self.loader.is_none()).map(|s| WorldFrame {
            session: s, player: s.player(), camera: self.camera, partial, paused: self.paused,
            pick: self.pick, dig_progress, hide_hud, show_debug: self.show_debug,
        });
        self.parts.renderer.draw(&Frame { size, options: &self.options, world, gui: &layers }, self.parts.models.as_mut());
        let land = self.parts.renderer.take_first_land();
        if let Some(w) = self.session.as_mut().map(|s| s.world_mut()).filter(|w| !w.remote) {
            for (cx, cz) in land {
                for x in cx - 1..=cx + 1 {
                    for z in cz - 1..=cz + 1 {
                        w.load_chunk(x, z);
                    }
                }
            }
        }
    }

    /// Work that may keep the game waiting. What it reports goes on a loading screen at once.
    fn with_waiting<R>(&mut self, call: impl FnOnce(&mut dyn Session, &Options, Show) -> R) -> Option<R> {
        let mut session = self.session.take()?;
        let options = self.options.clone();
        // The session must survive a panic, because the world is saved after it.
        let result = catch_unwind(AssertUnwindSafe(|| call(session.as_mut(), &options, &mut |wait| self.during_wait(wait))));
        self.session = Some(session);
        Some(result.unwrap_or_else(|panic| resume_unwind(panic)))
    }

    /// The record stops and the last sounds start before the first loading screen shows.
    fn during_wait(&mut self, wait: Wait) {
        if self.crashed {
            return;
        }
        let (events, ears) = match wait {
            Wait::Screen(progress) => return self.show_progress(progress),
            Wait::Leaving { events, ears } => (events, ears),
        };
        for event in events {
            match event {
                WorldEvent::Sound { name, x, y, z, volume, pitch } => {
                    self.parts.audio.play_in_world(&name, [x, y, z], volume, pitch, ears)
                }
                WorldEvent::Interface { name, pitch } => self.parts.audio.play_interface(&name, 1.0, pitch),
                WorldEvent::Translated(key) => self.parts.gui.chat_translated(&key),
                WorldEvent::Chat(text) => self.parts.gui.chat_line(&text),
                _ => {}
            }
        }
        self.parts.audio.play_record(None, [0.0; 3], 0.0);
    }

    /// A new stage shows at once, its progress only so often.
    fn show_progress(&mut self, progress: &Progress) {
        const PERIOD_MS: i64 = 20;
        let now = (self.clock)().wall_ms;
        let is_new = progress.percent < 0;
        if !is_new && now - self.last_progress_ms < PERIOD_MS {
            return;
        }
        self.last_progress_ms = if is_new { 0 } else { now };
        let mut layers = Vec::new();
        let frame = GuiFrame {
            partial: 1.0, mouse: (0, 0), pressed: false, hide_hud: false, in_world: false, debug: None, dig_progress: 0.0,
            loading: Some(progress),
        };
        self.with_gui(|gui, ctx| gui.draw(&frame, ctx, &mut layers));
        let size = self.size();
        self.parts.renderer.draw(&Frame { size, options: &self.options, world: None, gui: &layers }, self.parts.models.as_mut());
    }

    /// The four lines about the world on the debug screen.
    fn debug_lines(&self) -> [String; 4] {
        let Some(s) = self.session.as_deref().filter(|_| self.show_debug) else { return Default::default() };
        let [chunks, particles] = self.parts.renderer.debug_lines();
        let (all, drawn) = (s.world().entities.len(), self.parts.models.drawn());
        let loaded = s.world().chunks.len();
        [
            chunks,
            format!("E: {drawn}/{all}. B: 0, I: {}", all as i64 - drawn as i64),
            format!("{particles}. T: All: {all}"),
            // Chunks too far away are dropped at once, so none ever wait for it.
            if s.is_remote() { format!("MultiplayerChunkCache: {loaded}") } else { format!("ServerChunkCache: {loaded} Drop: 0") },
        ]
    }

    /// Sleep so that the frame rate setting is respected. Beta only sleeps in the power saver mode.
    fn pace(&mut self) {
        let mut wait_ms = 0;
        if self.options.fps_limit == 2 {
            let due = self.last_frame_ns + 1_000_000_000 / 40;
            wait_ms = (due - (self.clock)().mono_ns) / 1_000_000;
            if self.session.is_none() && wait_ms < 0 {
                wait_ms += 10;
            }
        }
        if !self.active {
            wait_ms = wait_ms.max(10);
        }
        if wait_ms > 0 && wait_ms < 500 {
            std::thread::sleep(Duration::from_millis(wait_ms as u64));
        }
        self.last_frame_ns = (self.clock)().mono_ns;
    }

    fn count_frame(&mut self) {
        self.frames_this_second += 1;
        while (self.clock)().wall_ms >= self.second_started_ms + 1000 {
            let updates = self.parts.renderer.take_chunk_updates();
            self.fps_text = format!("{} fps, {updates} chunk updates", self.frames_this_second);
            self.second_started_ms += 1000;
            self.frames_this_second = 0;
        }
    }

    // ------------------------------------------------------------------ worlds

    fn poll_loader(&mut self) {
        let Some((loader, progress)) = &mut self.loader else { return };
        match loader.poll() {
            LoadStep::Working(p) => *progress = p,
            LoadStep::Ready(session) => {
                self.loader = None;
                self.enter_world(session);
            }
            LoadStep::Failed { title, reason } => {
                self.loader = None;
                self.open_screen(Some(Screen::Disconnected { title, reason }));
            }
        }
    }

    fn enter_world(&mut self, session: Box<dyn Session>) {
        self.parts.audio.play_record(None, [0.0; 3], 0.0);
        self.session = Some(session);
        if let (Some(stepped), Some(s)) = (&self.stepped, &mut self.session) {
            stepped.enter(s.world_mut());
        }
        // Digging lasts as long as the visit to the world, through deaths and portals.
        self.digging = Digging::default();
        self.new_player();
        self.show_world();
        self.open_screen(None);
        // The title paused the game.
        self.update_paused();
        // Clicks made while loading are stale.
        self.last_tick_ms = 0;
        if !self.keeps_keys {
            self.drop_keys();
        }
    }

    /// Beta loads a world while the screen before it is still reading its input, so that screen gets all keys pressed
    /// in the meantime. It is closed and only answers to F11. The screens of a server take the keys as well. A double
    /// click in the list is noticed while drawing, when nobody reads keys, so there they wait for the world.
    fn drop_keys(&mut self) {
        while let Some(e) = self.input.next_key() {
            if e.down && e.code == key::F11 {
                self.toggle_fullscreen();
            }
        }
    }

    /// Hand a world to the renderer. Leaves follow the graphics option only from here on, so what was generated
    /// before treats them as the previous world did.
    fn show_world(&mut self) {
        self.parts.sessions.save_stats();
        block::set_fancy_leaves(self.options.fancy_graphics);
        self.parts.renderer.world_changed();
    }

    /// State that belongs to the player entity and starts over with a new one.
    fn new_player(&mut self) {
        self.move_keys.reset();
        self.pick = None;
    }

    fn leave_world(&mut self) -> Result<(), Unsaved> {
        self.loader = None;
        let Some(result) = self.with_waiting(|s, _, show| s.close(show)) else { return Ok(()) };
        self.session = None;
        self.parts.audio.play_record(None, [0.0; 3], 0.0);
        self.parts.renderer.world_changed();
        self.new_player();
        result
    }

    /// Save everything. Called by the host when the client ends.
    pub fn shutdown(&mut self) -> Result<(), Unsaved> {
        self.leave_world()
    }

    /// Save what can be saved after an error, without drawing.
    pub fn crash(&mut self) -> Result<(), Unsaved> {
        self.crashed = true;
        self.shutdown()
    }

    // ------------------------------------------------------------------ screens and focus

    fn with_gui<R>(&mut self, call: impl FnOnce(&mut dyn Gui, &mut GuiContext) -> R) -> R {
        let mut actions = Vec::new();
        let mut ctx = GuiContext {
            size: self.size(),
            options: &self.options,
            session: self.session.as_deref_mut(),
            username: &self.config.username,
            packs: (&self.packs.0, self.packs.1),
            loading: self.loader.as_ref().map(|(_, p)| p),
            shift: self.input.is_key_down(key::LSHIFT) || self.input.is_key_down(key::RSHIFT),
            now: (self.clock)().wall_ms,
            camera: self.camera,
            actions: &mut actions,
        };
        let result = call(self.parts.gui.as_mut(), &mut ctx);
        for action in actions {
            self.apply(action);
        }
        result
    }

    /// Switch to a screen, or back to the game with `None`. Without a world that means the main
    /// menu, and with a dead player the game over screen.
    pub fn open_screen(&mut self, screen: Option<Screen>) {
        let screen = screen.or_else(|| match &self.session {
            None => Some(Screen::MainMenu),
            Some(s) if s.player().health <= 0 => Some(Screen::GameOver),
            Some(_) => None,
        });
        let opened = screen.is_some();
        self.with_gui(|gui, ctx| gui.open(screen, ctx));
        if opened {
            self.release_mouse();
        } else {
            self.capture_mouse();
        }
    }

    fn capture_mouse(&mut self) {
        if !self.active || self.captured {
            return;
        }
        self.captured = true;
        self.input.clear_motion();
        self.requests.push(HostRequest::Grab(true));
        self.open_screen(None);
        self.clicks.pause();
    }

    fn release_mouse(&mut self) {
        if !self.captured {
            return;
        }
        self.move_keys.reset();
        self.captured = false;
        self.requests.push(HostRequest::Grab(false));
    }

    fn open_pause_menu(&mut self) {
        if self.parts.gui.screen().is_none() {
            self.open_screen(Some(Screen::Pause));
        }
    }

    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        self.requests.push(HostRequest::Fullscreen(self.fullscreen));
    }

    fn apply(&mut self, action: GuiAction) {
        match action {
            GuiAction::Close => self.open_screen(None),
            GuiAction::Resume => {
                self.open_screen(None);
                self.capture_mouse();
            }
            GuiAction::Open(screen) => self.open_screen(Some(screen)),
            GuiAction::Start(request) => self.start(request),
            GuiAction::LeaveWorld | GuiAction::CancelLoading => {
                match self.leave_world() {
                    Ok(()) => {}
                    Err(Unsaved::Conflict) => self.open_screen(Some(Screen::SaveConflict)),
                    // Beta only prints this. Losing a world without a word is too much of a surprise.
                    Err(Unsaved::Failed(reason)) => self.open_screen(Some(Screen::Disconnected { title: NOT_SAVED.into(), reason })),
                }
            }
            GuiAction::Respawn => {
                if self.with_waiting(|s, _, show| s.respawn(show)).is_some() {
                    self.new_player();
                }
            }
            GuiAction::Opened => {
                self.parts.sessions.save_stats();
                self.release_mouse();
            }
            // While a world loads there is no game to go back to yet.
            GuiAction::Closed => {
                self.parts.sessions.save_stats();
                if self.loader.is_none() {
                    self.capture_mouse();
                }
            }
            GuiAction::Click => self.parts.audio.play_interface("random.click", 1.0, 1.0),
            GuiAction::SetOptions(options) => self.options = *options,
            GuiAction::Apply(effect) => self.apply_effect(effect),
            GuiAction::RefreshPacks => {
                self.parts.renderer.refresh_packs();
                self.packs = self.parts.renderer.packs();
            }
            GuiAction::SelectPack(index) => {
                if let Some(name) = self.parts.renderer.select_pack(index) {
                    self.options.texture_pack = name;
                    self.options_file.save(&self.options);
                }
                self.packs = self.parts.renderer.packs();
            }
            GuiAction::OpenPackFolder => {
                if let Some(folder) = self.parts.renderer.pack_folder() {
                    self.requests.push(HostRequest::ShowFolder(folder));
                }
            }
            GuiAction::SaveOptions => self.options_file.save(&self.options),
            GuiAction::Chat(text) => {
                if let Some(s) = &mut self.session {
                    s.chat(&text);
                }
            }
            GuiAction::Quit => self.requests.push(HostRequest::Exit),
        }
    }

    fn cycle_setting(&mut self, setting: Setting, delta: i32) {
        let effect = self.options.cycle(setting, delta);
        self.apply_effect(effect);
        self.options_file.save(&self.options);
    }

    fn apply_effect(&mut self, effect: Effect) {
        match effect {
            Effect::None => {}
            Effect::Sound => self.parts.audio.options_changed(&self.options),
            Effect::ReloadChunks => {
                block::set_fancy_leaves(self.options.fancy_graphics);
                self.parts.renderer.reload_chunks();
            }
            Effect::ReloadTextures => self.parts.renderer.reload_textures(),
        }
    }

    // ------------------------------------------------------------------ tick

    /// One client tick. `frame` calls this as often as the timer asks for.
    pub fn tick(&mut self) {
        self.ticks += 1;
        self.clicks.next_tick();
        if self.stepped.is_none() {
            self.run_driver();
        }
        if self.ticks % STATS_PERIOD == 0 {
            self.parts.sessions.save_stats();
        }
        self.with_gui(|gui, ctx| gui.tick_hud(ctx));
        if let Some(s) = &mut self.session {
            self.pick = s.pick(1.0);
            if !self.paused {
                // Before the input of this tick, so a server hears of a new slot in the next one.
                s.report_slot();
                self.digging.settle();
                self.parts.audio.tick_music();
            }
        }
        self.update_automatic_screens();

        if self.parts.gui.screen().is_some() {
            self.clicks.pause();
            self.screen_input();
            if self.parts.gui.screen().is_some() {
                self.with_gui(|gui, ctx| gui.tick_screen(ctx));
            }
        }
        if self.session.is_some() && self.parts.gui.screen().is_none_or(|s| s.passes_input) {
            self.game_input();
        }
        self.tick_world();
        self.last_tick_ms = (self.clock)().wall_ms;
    }

    /// Screens that open and close because of the player's state.
    fn update_automatic_screens(&mut self) {
        let Some(s) = &self.session else { return };
        let (player, remote) = (s.player(), s.is_remote());
        match self.parts.gui.screen() {
            None if player.health <= 0 => self.open_screen(None),
            None if player.sleeping && remote => self.open_screen(Some(Screen::Sleeping)),
            Some(info) if info.name == "Sleeping" && !player.sleeping => self.open_screen(None),
            _ => {}
        }
    }

    fn screen_input(&mut self) {
        self.parts.gui.read_input(true);
        // Once a world loads, what is left of the input is stale, see `drop_keys`.
        let is_stale = |app: &Self| app.loader.as_ref().is_some_and(|(_, p)| p.joining.is_none());
        while let Some(e) = self.input.next_mouse() {
            if is_stale(self) {
                continue;
            }
            let (x, y) = self.size().to_gui(e.x, e.y);
            self.with_gui(|gui, ctx| {
                if e.down {
                    gui.mouse_down(x, y, e.button, ctx);
                } else {
                    gui.mouse_up(x, y, e.button, ctx);
                }
            });
        }
        while let Some(e) = self.input.next_key() {
            if !e.down {
                continue;
            }
            if e.code == key::F11 {
                self.toggle_fullscreen();
            } else if !is_stale(self) {
                self.with_gui(|gui, ctx| gui.key(e.ch, e.code, ctx));
            }
        }
        self.parts.gui.read_input(false);
    }

    fn game_input(&mut self) {
        while let Some(e) = self.input.next_mouse() {
            if (self.clock)().wall_ms - self.last_tick_ms > STALE_MOUSE_MS {
                continue;
            }
            if e.wheel != 0 {
                if let Some(s) = &mut self.session {
                    s.scroll_slot(e.wheel);
                }
            }
            if self.parts.gui.screen().is_some() {
                let (x, y) = self.size().to_gui(e.x, e.y);
                self.with_gui(|gui, ctx| if e.down { gui.mouse_down(x, y, e.button, ctx) } else { gui.mouse_up(x, y, e.button, ctx) });
            } else if !self.captured && e.down {
                self.capture_mouse();
            } else if e.down {
                match e.button {
                    0 | 1 => {
                        self.click(e.button);
                        self.clicks.press();
                    }
                    2 => self.pick_block(),
                    _ => {}
                }
            }
        }
        self.clicks.tick();

        while let Some(e) = self.input.next_key() {
            self.move_keys.key_event(e.code, e.down, &self.options);
            if e.down {
                self.game_key(e.ch, e.code);
            }
        }

        let in_game = self.parts.gui.screen().is_none();
        for button in 0..2 {
            if in_game && self.captured && self.input.is_button_down(button) && self.clicks.repeats() {
                self.click(button as i32);
            }
        }
        let digging = self.parts.gui.screen().is_none() && self.captured && self.input.is_button_down(0);
        self.dig(digging);
    }

    fn game_key(&mut self, ch: char, code: i32) {
        if code == key::F11 {
            self.toggle_fullscreen();
            return;
        }
        if self.parts.gui.screen().is_some() {
            self.with_gui(|gui, ctx| gui.key(ch, code, ctx));
        } else {
            if code == key::ESCAPE {
                self.open_pause_menu();
            }
            if code == key::S && self.input.is_key_down(key::F3) {
                self.reload_sounds();
            }
            match code {
                key::F1 => self.hide_hud = !self.hide_hud,
                key::F3 => self.show_debug = !self.show_debug,
                key::F5 => self.camera.third_person = !self.camera.third_person,
                key::F8 => self.camera.cinematic = !self.camera.cinematic,
                _ => {}
            }
            if code == self.options.key(Bind::Inventory) {
                self.open_screen(Some(Screen::Inventory));
            }
            if code == self.options.key(Bind::Drop) {
                if let Some(s) = &mut self.session {
                    s.drop_item();
                }
            }
            // Beta has no chat in single player.
            let remote = self.session.as_ref().is_some_and(|s| s.is_remote());
            if remote && code == self.options.key(Bind::Chat) {
                self.open_screen(Some(Screen::Chat));
            }
        }
        if (key::DIGIT_1..key::DIGIT_1 + 9).contains(&code) {
            if let Some(s) = &mut self.session {
                s.select_slot(code - key::DIGIT_1);
            }
        }
        if code == self.options.key(Bind::Fog) {
            let shift = self.input.is_key_down(key::LSHIFT) || self.input.is_key_down(key::RSHIFT);
            self.cycle_setting(Setting::RenderDistance, if shift { -1 } else { 1 });
        }
    }

    /// Left (0) or right (1) click with the crosshair.
    fn click(&mut self, button: i32) {
        if button == 0 && !self.clicks.can_hit() {
            return;
        }
        let Some(s) = self.session.as_deref_mut() else { return };
        if button == 0 {
            s.swing();
        }
        match (self.pick, button) {
            (None, 0) => self.clicks.missed(),
            (Some(Pick::Entity(id)), 0) => s.attack(id),
            (Some(Pick::Entity(id)), _) => s.interact(id),
            (Some(Pick::Block { x, y, z, face }), 0) => self.digging.start(&mut InSession { session: s, play: &mut |_| {} }, (x, y, z), face),
            (Some(Pick::Block { x, y, z, face }), _) => {
                let before = s.held();
                let used = s.use_on_block(x, y, z, face);
                if used {
                    s.swing();
                }
                let Some((_, count)) = before else { return self.play_events() };
                if s.held().is_some_and(|(_, now)| now != count) {
                    self.parts.models.hand(HandAction::Placed);
                }
                if used {
                    return self.play_events();
                }
            }
            (None, _) => {}
        }
        if button == 1 && s.held().is_some() && s.use_item() {
            self.parts.models.hand(HandAction::Used);
        }
        self.play_events();
    }

    fn pick_block(&mut self) {
        let Some(s) = &mut self.session else { return };
        match self.pick {
            Some(Pick::Block { x, y, z, .. }) => s.pick_block(x, y, z),
            // Beta looks at the block of the hit without asking what was hit, and for an entity that is this one.
            Some(Pick::Entity(_)) => s.pick_block(0, 0, 0),
            None => {}
        }
    }

    /// Runs every tick; `held` tells whether the left button is down in the game.
    fn dig(&mut self, held: bool) {
        if !held {
            self.clicks.release();
        }
        if !self.clicks.can_hit() {
            return;
        }
        let Some(s) = self.session.as_deref_mut() else { return };
        match self.pick {
            Some(Pick::Block { x, y, z, face }) if held => {
                let audio = &mut self.parts.audio;
                let play = &mut |cue: Cue| audio.play_at(cue.name, cue.pos.map(|v| v as f32), cue.volume, cue.pitch);
                self.digging.hold(&mut InSession { session: s, play }, (x, y, z), face);
                self.parts.renderer.world_event(&WorldEvent::BlockHit { x, y, z, face }, s);
                self.play_events();
            }
            _ => self.digging.stop(s.is_remote()),
        }
    }

    fn tick_world(&mut self) {
        if self.paused {
            if let Some(s) = &mut self.session {
                melon_core::game::catch_up_light(s.world_mut());
            }
            return self.play_events();
        }
        let mut events = Vec::new();
        self.parts.renderer.tick(self.session.as_deref(), &self.options, &mut events);
        self.handle_events(events);
        if let Some(s) = &self.session {
            self.parts.models.tick(s.as_ref());
        }
        let input = self.move_keys.sample();
        let turns = |s: &dyn Session| s.player_entity().map_or((0, 0), |e| (e.id, e.ticks_existed));
        let before = self.session.as_deref().map(turns);
        self.with_waiting(|s, options, show| s.tick(input, options, show));
        if let Some(s) = self.session.as_deref() {
            // It is the player who asks for the hint in his turn. The dead have none, nor has he without land around him.
            let had_turn = s.player_entity().is_some_and(|e| e.ticks_existed > 0) && before != Some(turns(s));
            if had_turn && !s.stats().contains_key(&ACHIEVEMENT_BASE) {
                let now = (self.clock)().wall_ms;
                self.parts.gui.inventory_hint(now);
            }
        }
        self.play_events();
        if let Some(s) = self.session.as_deref() {
            let mut events = Vec::new();
            self.parts.renderer.tick_particles(s, &self.options, &mut events);
            self.handle_events(events);
        }
    }

    // ------------------------------------------------------------------ events from the world

    fn play_events(&mut self) {
        let mut events = Vec::new();
        if let Some(s) = &mut self.session {
            s.drain_events(&mut events);
        }
        self.handle_events(events);
    }

    fn handle_events(&mut self, events: Vec<WorldEvent>) {
        for event in events {
            let Some(s) = self.session.as_deref_mut() else { return };
            let ears = s.player().pos;
            match event {
                WorldEvent::Sound { name, x, y, z, volume, pitch } => {
                    self.parts.audio.play_in_world(&name, [x, y, z], volume, pitch, ears)
                }
                WorldEvent::Record { name, x, y, z } => self.play_record(name.as_deref(), x, y, z),
                WorldEvent::Effect { id: 1005, x, y, z, data } => self.play_record(blocks::record_name(data), x, y, z),
                WorldEvent::Effect { id: 2000, x, y, z, data } => {
                    for (pos, motion) in blocks::dispenser_smoke(x, y, z, data, &mut s.world_mut().rand) {
                        self.parts.renderer.world_event(&WorldEvent::Particle { name: "smoke".into(), pos, motion }, s);
                    }
                }
                WorldEvent::Effect { id, x, y, z, data } => {
                    let coin = self.dice.next_f64();
                    self.parts.audio.play_effect(id, [x, y, z], data, &mut s.world_mut().rand, coin, ears);
                    self.parts.renderer.world_event(&event, s);
                }
                WorldEvent::BlockChanged { x, y, z } => self.parts.renderer.block_changed(x, y, z),
                WorldEvent::AreaChanged { min, max } => self.parts.renderer.area_changed(min, max),
                WorldEvent::Interface { name, pitch } => self.parts.audio.play_interface(&name, 1.0, pitch),
                WorldEvent::WorldChanged => {
                    self.parts.audio.play_record(None, [0.0; 3], 0.0);
                    self.show_world();
                    self.new_player();
                }
                WorldEvent::NewPlayer => self.new_player(),
                WorldEvent::Achievement(index) => {
                    let now = (self.clock)().wall_ms;
                    self.parts.gui.achievement(index, now);
                }
                WorldEvent::Translated(key) => self.parts.gui.chat_translated(&key),
                WorldEvent::Particle { .. } | WorldEvent::BlockHit { .. } | WorldEvent::PickedUp(_) => self.parts.renderer.world_event(&event, s),
                WorldEvent::Open(screen) => self.open_screen(Some(screen)),
                WorldEvent::CloseScreen if self.parts.gui.screen().is_some() => self.open_screen(None),
                WorldEvent::CloseScreen => {}
                WorldEvent::Chat(text) => self.parts.gui.chat_line(&text),
                WorldEvent::SaveConflict => {
                    // It is not saved here any more, so nothing can go wrong with that.
                    let _ = self.leave_world();
                    self.open_screen(Some(Screen::SaveConflict));
                }
                WorldEvent::Disconnected { reason, kicked } => {
                    // A server keeps its world itself.
                    let _ = self.leave_world();
                    let title = if kicked { "disconnect.disconnected" } else { "disconnect.lost" };
                    self.open_screen(Some(Screen::Disconnected { title: title.into(), reason }));
                }
            }
        }
    }

    fn play_record(&mut self, name: Option<&str>, x: i32, y: i32, z: i32) {
        if let Some(name) = name {
            self.parts.gui.record_title(&format!("C418 - {name}"));
        }
        self.parts.audio.play_record(name, [x as f32, y as f32, z as f32], 1.0);
    }

    // ------------------------------------------------------------------ sounds and screenshots

    fn load_sounds(&mut self) {
        if let Some(dir) = &self.config.resources {
            self.parts.audio.add_resources(dir);
        }
    }

    fn reload_sounds(&mut self) {
        self.parts.audio.reset(Seeds::from_time());
        self.load_sounds();
    }

    fn check_screenshot_key(&mut self) {
        let down = self.input.is_key_down(key::F2);
        if down && !self.screenshot_key_held {
            let message = match self.parts.renderer.read_pixels() {
                Some(image) => screenshot::save_numbered(&self.config.dir, &image),
                None => "Failed to save: no picture".into(),
            };
            self.parts.gui.chat_line(&message);
        }
        self.screenshot_key_held = down;
    }

    fn take_screenshots(&mut self) {
        for path in std::mem::take(&mut self.screenshots) {
            let result = match self.parts.renderer.read_pixels() {
                Some(image) => screenshot::write_png(&path, &image).map_err(|e| e.to_string()),
                None => Err("no picture".into()),
            };
            self.driver.screenshot_done(result);
        }
    }
}

impl FrameGraph {
    fn push(&mut self, now_ns: i64, tick_time: i64) {
        let last = self.last_ns.replace(now_ns).unwrap_or(now_ns);
        self.frames[self.next] = now_ns - last;
        self.ticks[self.next] = tick_time;
        self.next = (self.next + 1) % GRAPH_LENGTH;
    }
}
