//! Connects the interface to the shell: keeps its view of the game current and carries out its actions.

use crate::memory;
use crate::gui::screens::*;
use crate::gui::{self, graph, Resources, View};
use crate::options::{Effect, Options};
use crate::play::hands::shown;
use crate::plug::{self, *};
use melon_core::save as worlds;
use std::path::PathBuf;

const PUMPKIN: i16 = 86;
const HELMET: usize = 3;
const OPEN_INVENTORY: usize = 0;
/// Screens that show statistics, and the ones leading there.
const SHOWS_STATS: [&str; 3] = ["pause", "achievements", "stats"];
/// Screens that list the saved worlds, and the ones leading there.
/// Screens that lead to the list of worlds. The list itself must not change while it shows, because its rows are
/// known by their place.
const LEADS_TO_WORLDS: [&str; 4] = ["title", "create", "rename", "confirm"];

pub struct Menus {
    gui: gui::Gui,
    saves: PathBuf,
    /// The interface was made without the final size and options.
    is_ready: bool,
    /// The next frame is the first of the pause menu.
    new_pause: bool,
    // SWARM-STUB: only the picture scripts change this.
    /// What the debug screen says about memory.
    pub memory: fn() -> memory::Memory,
}

fn to_gui(o: &Options) -> gui::Options {
    gui::Options {
        music: o.music,
        sound: o.sound,
        sensitivity: o.sensitivity,
        invert_mouse: o.invert_mouse,
        render_distance: o.render_distance,
        view_bobbing: o.view_bobbing,
        anaglyph: o.anaglyph,
        advanced_opengl: o.advanced_opengl,
        framerate_limit: o.fps_limit,
        fancy_graphics: o.fancy_graphics,
        smooth_lighting: o.ambient_occlusion,
        difficulty: o.difficulty,
        gui_scale: o.gui_scale,
        last_server: o.last_server.clone(),
        keys: o.keys,
    }
}

fn from_gui(o: &gui::Options, texture_pack: &str) -> Options {
    Options {
        music: o.music,
        sound: o.sound,
        sensitivity: o.sensitivity,
        invert_mouse: o.invert_mouse,
        render_distance: o.render_distance,
        view_bobbing: o.view_bobbing,
        anaglyph: o.anaglyph,
        advanced_opengl: o.advanced_opengl,
        fps_limit: o.framerate_limit,
        fancy_graphics: o.fancy_graphics,
        ambient_occlusion: o.smooth_lighting,
        difficulty: o.difficulty,
        gui_scale: o.gui_scale,
        texture_pack: texture_pack.into(),
        last_server: o.last_server.clone(),
        keys: o.keys,
    }
}

/// What the overlay shows about the player.
fn player(session: &dyn Session) -> gui::Player {
    let v = session.player();
    let base = gui::Player { health: v.health, pos: v.pos, yaw: v.angles.yaw, ..gui::Player::default() };
    let Some(e) = session.player_entity() else { return base };
    let (p, world) = (e.player(), session.world());
    let inventory = &p.inventory;
    gui::Player {
        last_health: e.living.prev_health,
        hurt_time: e.hurt_resist,
        air: e.air,
        armor: inventory.armor_value(),
        in_water: e.eyes_in_water(world),
        score: p.score,
        sleep_timer: p.sleep_timer,
        hotbar: std::array::from_fn(|i| shown(inventory.slots[i]).map(|s| gui::Stack { pop: inventory.pop[i].into(), ..s })),
        selected: inventory.selected as i32,
        wears_pumpkin: inventory.armor[HELMET].is_some_and(|s| s.id == PUMPKIN),
        brightness: e.brightness(world),
        portal: p.portal.charge,
        last_portal: p.portal.prev_charge,
        ..base
    }
}

impl Menus {
    /// `now` starts the randomness of the title screen.
    pub fn new(res: Resources, saves: PathBuf, now: i64) -> Self {
        let view = View {
            logged_in: true,
            utc_offset: Some(crate::screenshot::utc_offset),
            region: gui::dates::system_region(),
            saves: Some(saves.clone()),
            ..View::default()
        };
        Self { gui: gui::Gui::new(res, view, 854, 480, now), saves, is_ready: false, new_pause: true, memory: memory::read }
    }

    fn name(&self) -> &'static str {
        self.gui.screen().map_or("", |s| s.name())
    }

    fn list_worlds(&mut self) {
        let list = worlds::list_worlds(&self.saves).unwrap_or_default();
        let show = |w: worlds::WorldSummary| gui::World {
            folder: w.folder,
            name: w.name,
            level_name: w.level_name,
            last_played: w.last_played,
            size: w.size_on_disk,
            convert: w.needs_conversion,
        };
        self.gui.view.worlds = list.into_iter().map(show).collect();
        // The order the list screen expects.
        self.gui.view.worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.folder.cmp(&b.folder)));
    }

    /// Take over what changed in the game since the last call.
    fn sync(&mut self, ctx: &mut GuiContext) {
        let joining = ctx.loading.and_then(|p| p.joining.as_ref());
        let shows_stats = SHOWS_STATS.contains(&self.name());
        let view = &mut self.gui.view;
        view.options = to_gui(ctx.options);
        view.third_person = ctx.camera.third_person;
        // Leaving a screen while a world loads must not lead to the title.
        view.in_world = ctx.session.is_some() || ctx.loading.is_some() && joining.is_none();
        view.connection = match joining {
            Some(Joining::LoggingIn(message)) => Some(message.clone()),
            _ => None,
        };
        if view.packs != ctx.packs.0 {
            view.packs = ctx.packs.0.to_vec();
        }
        view.pack = ctx.packs.1;
        match ctx.session.as_deref() {
            Some(s) => {
                view.remote = s.is_remote();
                view.player = player(s);
                view.window = s.window();
                view.sign = s.sign_text();
                if shows_stats {
                    view.stats = s.stats();
                }
            }
            None => {
                view.remote = false;
                view.sign = None;
                view.player = gui::Player::default();
            }
        }
        self.gui.set_time(ctx.now);
        self.gui.set_shift(ctx.shift);
        if !std::mem::replace(&mut self.is_ready, true) {
            self.gui.resize(ctx.size.window.0, ctx.size.window.1);
        }
        if joining == Some(&Joining::Downloading) && self.name() == "connecting" {
            self.gui.open(DownloadingTerrain::default());
        }
    }

    /// One call into the interface, and what comes of it.
    fn run<R>(&mut self, ctx: &mut GuiContext, call: impl FnOnce(&mut gui::Gui) -> R) -> R {
        self.sync(ctx);
        let from = self.name();
        let result = call(&mut self.gui);
        let options = from_gui(&self.gui.view.options, &ctx.options.texture_pack);
        if options != *ctx.options {
            ctx.actions.push(GuiAction::SetOptions(Box::new(options)));
        }
        for action in self.gui.take_actions() {
            self.carry_out(action, from, ctx);
        }
        result
    }

    fn carry_out(&mut self, action: gui::Action, from: &str, ctx: &mut GuiContext) {
        use gui::Action as A;
        let mut out = |a: GuiAction| ctx.actions.push(a);
        match action {
            A::Opened(_) => out(GuiAction::Opened),
            A::Closed => out(GuiAction::Closed),
            A::Sound(_) => out(GuiAction::Click),
            A::SaveOptions => out(GuiAction::SaveOptions),
            A::VolumeChanged => out(GuiAction::Apply(Effect::Sound)),
            A::RebuildChunks => out(GuiAction::Apply(Effect::ReloadChunks)),
            A::ReloadTextures => out(GuiAction::Apply(Effect::ReloadTextures)),
            A::PlayWorld { folder, title, seed } => out(GuiAction::Start(StartRequest::Local { folder, name: title, seed })),
            A::DeleteWorld { folder } => {
                if let Err(e) = worlds::delete_world(&self.saves, &folder) {
                    eprintln!("world {folder} not deleted: {e}");
                }
                self.list_worlds();
            }
            A::RenameWorld { folder, title } => {
                if let Err(e) = worlds::rename_world(&self.saves, &folder, &title) {
                    eprintln!("world {folder} not renamed: {e}");
                }
                self.list_worlds();
            }
            A::RefreshPacks => out(GuiAction::RefreshPacks),
            A::SelectPack(index) => out(GuiAction::SelectPack(index)),
            A::OpenPackFolder => out(GuiAction::OpenPackFolder),
            A::Connect { host, port } => out(match u16::try_from(port) {
                Ok(port) => GuiAction::Start(StartRequest::Remote { host, port }),
                Err(_) => {
                    let reason = format!("java.lang.IllegalArgumentException: port out of range:{port}");
                    GuiAction::Open(plug::Screen::Disconnected { title: "connect.failed".into(), reason })
                }
            }),
            // The session looks after its connection itself.
            A::NetTick | A::KeepAlive | A::Disconnect => {}
            A::CancelConnect => out(GuiAction::CancelLoading),
            A::Respawn => out(GuiAction::Respawn),
            A::Chat(text) => out(GuiAction::Chat(text)),
            A::Quit => out(GuiAction::Quit),
            A::LeaveContainer => {
                if let Some(s) = ctx.session.as_deref_mut() {
                    s.leave_window();
                }
                self.gui.close();
                for action in self.gui.take_actions() {
                    self.carry_out(action, from, ctx);
                }
            }
            A::LeaveWorld => {
                if let Some(s) = ctx.session.as_deref_mut().filter(|_| from == "pause") {
                    s.left_by_menu();
                }
                ctx.actions.push(GuiAction::LeaveWorld);
            }
            A::LeaveBed | A::ClickSlot { .. } | A::CloseWindow | A::OpenedInventory | A::SignTyped(_) | A::SignDone(_) | A::SendSign(_) => {
                let Some(s) = ctx.session.as_deref_mut() else { return };
                match action {
                    A::LeaveBed => s.leave_bed(),
                    A::ClickSlot { slot, button, shift } => s.click_window(slot, button, shift),
                    A::CloseWindow => s.close_window(),
                    A::OpenedInventory => s.opened_inventory(),
                    A::SignTyped(lines) => s.type_sign(lines),
                    // With a server the text goes out when the screen closes, however that happens.
                    A::SignDone(lines) if !s.is_remote() => s.finish_sign(lines),
                    A::SendSign(lines) => s.finish_sign(lines),
                    _ => {}
                }
                self.gui.view.window = s.window();
            }
        }
    }
}

impl plug::Gui for Menus {
    fn open(&mut self, screen: Option<plug::Screen>, ctx: &mut GuiContext) {
        if screen == Some(plug::Screen::MainMenu) {
            self.list_worlds();
        }
        self.run(ctx, |gui| match screen {
            None if gui.screen().is_none() => {}
            None => gui.close(),
            Some(plug::Screen::MainMenu) => gui.open_title(),
            Some(plug::Screen::Pause) => gui.open(Pause::default()),
            Some(plug::Screen::SaveConflict) => gui.open(Conflict::default()),
            Some(plug::Screen::GameOver) => gui.open(Death::default()),
            Some(plug::Screen::Sleeping) => gui.open(Sleep::default()),
            Some(plug::Screen::Inventory) => gui.open(Container::new(ContainerKind::Inventory, "")),
            Some(plug::Screen::Chat) => gui.open(Chat::default()),
            Some(plug::Screen::Disconnected { title, reason }) => gui.open(Disconnected::because(&title, &reason)),
            Some(plug::Screen::Container { kind, title }) => gui.open(Container::new(kind, &title)),
            Some(plug::Screen::Sign { lines, wall, meta }) => gui.open(EditSign::new(lines, wall, meta)),
            Some(plug::Screen::Connecting) => gui.open(Connecting::default()),
            Some(plug::Screen::Downloading) => gui.open(DownloadingTerrain::default()),
        });
    }

    fn screen(&self) -> Option<ScreenInfo> {
        let screen = self.gui.screen()?;
        let name = screen.name();
        let shown_name = match name {
            "title" => "MainMenu",
            "pause" => "Pause",
            "death" => "GameOver",
            "sleep" => "Sleeping",
            "inventory" => "Inventory",
            "chat" => "Chat",
            other => other,
        };
        Some(ScreenInfo {
            name: shown_name.into(),
            pauses_game: screen.pauses_game(),
            passes_input: name == "inventory",
            key_repeat: screen.key_repeat(),
        })
    }

    fn resize(&mut self, ctx: &mut GuiContext) {
        let (w, h) = ctx.size.window;
        self.new_pause = true;
        if self.name() == "worlds" {
            self.list_worlds();
        }
        self.run(ctx, |gui| gui.resize(w, h));
    }

    fn read_input(&mut self, begins: bool) {
        self.gui.read_input(begins);
    }

    fn key(&mut self, ch: char, code: i32, ctx: &mut GuiContext) {
        self.run(ctx, |gui| gui.key(ch, code));
    }

    fn mouse_down(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext) {
        if LEADS_TO_WORLDS.contains(&self.name()) {
            self.list_worlds();
        }
        self.run(ctx, |gui| {
            gui.set_mouse_down(button, true);
            gui.press(x, y, button);
        });
    }

    fn mouse_up(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext) {
        self.run(ctx, |gui| {
            gui.set_mouse_down(button, false);
            gui.release(x, y, button);
        });
    }

    fn tick_hud(&mut self, ctx: &mut GuiContext) {
        self.sync(ctx);
        self.gui.hud.tick();
    }

    fn tick_screen(&mut self, ctx: &mut GuiContext) {
        self.run(ctx, gui::Gui::tick_screen);
    }

    fn chat_line(&mut self, text: &str) {
        self.gui.hud.add_chat(&self.gui.res, text);
    }

    fn chat_translated(&mut self, key: &str) {
        self.gui.hud.add_translated(&self.gui.res, key);
    }

    fn record_title(&mut self, title: &str) {
        self.gui.hud.show_record(title);
    }

    fn achievement(&mut self, index: usize, now: i64) {
        self.gui.toast.show(index, now);
    }

    fn inventory_hint(&mut self, now: i64) {
        self.gui.toast.show_hint(OPEN_INVENTORY, now);
    }

    fn draw(&mut self, frame: &GuiFrame, ctx: &mut GuiContext, out: &mut Vec<GuiLayer>) {
        if let Some(p) = frame.loading.filter(|p| p.joining.is_none()) {
            self.sync(ctx);
            out.push(GuiLayer { layer: self.gui.loading_layer(&p.title, &p.stage, p.percent), span: Span::Visible });
            return;
        }
        let is_paused = self.name() == "pause";
        if is_paused {
            self.gui.view.saving = ctx.session.as_deref_mut().is_some_and(|s| !s.save_step(self.new_pause));
        }
        self.new_pause = !is_paused;
        let ((mx, my), height) = (frame.mouse, ctx.size.window.1);
        let memory = self.memory;
        let layers = self.run(ctx, |gui| {
            gui.set_mouse_down(0, frame.pressed);
            gui.view.hide_gui = frame.hide_hud;
            gui.view.show_debug = frame.debug.is_some();
            if let Some(d) = &frame.debug {
                let debug = &mut gui.view.debug;
                (debug.fps, debug.lines) = (d.fps.into(), d.lines.clone());
                let memory = memory();
                (debug.max_memory, debug.total_memory, debug.free_memory) = (memory.max, memory.total, memory.free);
            }
            let has_hud = frame.in_world && (!frame.hide_hud || gui.screen().is_some());
            let hud = has_hud.then(|| gui.hud_layer(frame.partial));
            let screen = gui.screen_layer(mx, my, frame.partial);
            let graph = frame.debug.map(|d| graph::draw(d.frame_times, d.tick_times, d.next, height));
            [(hud, Span::Visible), (screen, Span::Visible), (graph, Span::Window), (gui.toast_layer(), Span::Whole)]
        });
        out.extend(layers.into_iter().filter_map(|(layer, span)| Some(GuiLayer { layer: layer?, span })));
    }
}
