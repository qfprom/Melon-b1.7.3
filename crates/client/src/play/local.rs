//! Single player: a [`Session`] on the core's [`Game`].

use super::events::convert;
use super::hands::{self, Hands};
use super::records::{self, SharedRecords};
use crate::entity_render::hand::{MapMarker, MapView};
use crate::gui::Window;
use crate::input::MoveInput;
use crate::options::Options;
use crate::plug::*;
use melon_core::entity::{player, using, Entity};
use melon_core::events::Event;
use melon_core::game::{Game, Stage};
use melon_core::item::{ItemStack, MapData, MapMarker as Marker};
use melon_core::save;
use melon_core::stats;
use melon_core::unwind::finally;
use melon_core::world::World;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};

const SIMULATING: &str = "Simulating world for a bit";
/// Chunks loaded before play starts, in each direction.
const START_RADIUS: i32 = 8;

const NETHER: i32 = -1;
const LEAVING: &str = "Leaving the Nether";
const RESPAWNING: &str = "Respawning";

/// Puts the core's stages on the loading screen. The second title takes over when the land of the first is ready
/// and another wait begins. `last` is where the events of a world go that the player leaves, `ears` where he is.
fn on_screen<'a>(titles: [&'a str; 2], last: &'a LastEvents, ears: [f64; 3], show: Show<'a>) -> impl FnMut(Stage, Option<f32>) + 'a {
    let mut ready = false;
    let mut title = titles[0];
    move |stage, done| {
        if std::mem::replace(&mut ready, stage == Stage::Simulating) {
            title = titles[1];
        }
        if stage == Stage::SavingChunks {
            let events = last.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default();
            show(Wait::Leaving { events: events.into_iter().filter_map(convert).collect(), ears });
        }
        let text = match stage {
            Stage::SavingChunks => "Saving chunks",
            Stage::BuildingTerrain => "Building terrain",
            Stage::Simulating => SIMULATING,
        };
        let percent = done.map_or(-1, |d| (d * 100.0).round() as i32);
        show(Wait::Screen(&Progress { title: title.into(), stage: text.into(), percent, joining: None }));
    }
}

/// Events of a world that is being left.
type LastEvents = Arc<Mutex<Vec<Event>>>;

pub struct Local {
    game: Game,
    last: LastEvents,
    hands: Hands,
    dimension: i32,
    closed: bool,
    /// Chunks to load around the player, when it is not up to the options. Harnesses switch loading off.
    pub load_radius: Option<i32>,
}

impl Local {
    pub fn new(mut game: Game, username: &str, records: SharedRecords) -> Self {
        if let Some(e) = game.player_mut() {
            e.player_mut().name = username.into();
        }
        let mut hands = Hands::new(records);
        for (stat, amount) in std::mem::take(&mut game.stats).unsent {
            hands.count(stat, amount);
        }
        game.steered = true;
        let last = LastEvents::default();
        let keep = last.clone();
        game.on_leave = Some(Box::new(move |events| {
            if let Ok(mut last) = keep.lock() {
                last.extend(events);
            }
        }));
        // Loading news is of no use before the first frame.
        game.world.events.clear();
        let dimension = game.world.dimension;
        Self { game, last, hands, dimension, closed: false, load_radius: None }
    }

    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    fn id(&self) -> i32 {
        self.game.player_id
    }

    fn ears(&self) -> [f64; 3] {
        self.e().map_or([0.0; 3], |e| [e.x, e.y, e.z])
    }

    /// The player, also for the time between his death and his next life.
    fn e(&self) -> Option<&Entity> {
        self.game.player()
    }

    /// Pass on what the player's last action did.
    fn follow(&mut self) {
        let id = self.id();
        self.hands.follow(&mut self.game.world, id);
    }

    fn check_dimension(&mut self) {
        if self.game.world.dimension != self.dimension {
            self.dimension = self.game.world.dimension;
            self.hands.out.push(WorldEvent::WorldChanged);
        }
    }
}

pub fn map_view(number: i16, map: &MapData) -> (MapView, &[u8]) {
    let marker = |m: &Marker| MapMarker { icon: m.kind as u8, x: m.x, z: m.z, turn: m.turn };
    (MapView { name: format!("map_{number}"), markers: map.markers.iter().map(marker).collect() }, &map.pixels)
}

impl Session for Local {
    fn is_remote(&self) -> bool {
        false
    }
    fn world(&self) -> &World {
        &self.game.world
    }
    fn world_mut(&mut self) -> &mut World {
        &mut self.game.world
    }
    fn player(&self) -> PlayerView {
        self.e().map_or_else(PlayerView::default, |e| hands::view(&self.game.world, e))
    }
    fn turn(&mut self, yaw: f32, pitch: f32) {
        if let Some(e) = self.game.player_mut() {
            e.turn(yaw, pitch);
        }
    }

    fn tick(&mut self, input: MoveInput, options: &Options, show: Show) {
        self.game.world.difficulty = options.difficulty as u8;
        self.game.load_radius = self.load_radius.unwrap_or_else(|| super::load_radius(options));
        if let Some(e) = self.game.player_mut() {
            e.player_mut().controls = hands::controls(input);
        }
        let swap = |local: &mut Self| local.hands.records.borrow_mut().swap(&mut local.game.stats);
        swap(self);
        let title = if self.dimension == NETHER { LEAVING } else { "Entering the Nether" };
        let (last, ears) = (self.last.clone(), self.ears());
        finally(self, |local| local.game.tick_watched(&mut on_screen([title; 2], &last, ears, show)), swap);
        let unlocked = std::mem::take(&mut self.game.unlocked);
        self.hands.out.extend(unlocked.iter().map(|a| WorldEvent::Achievement(records::number(a))));
        if hands::in_portal(&self.game.world, self.id()) {
            self.hands.out.push(WorldEvent::CloseScreen);
        }
        self.check_dimension();
        self.follow();
    }

    fn drain_events(&mut self, out: &mut Vec<WorldEvent>) {
        let events = self.game.world.drain_events();
        if events.contains(&Event::SaveConflict) {
            // The world belongs to somebody else now.
            self.closed = true;
            self.hands.records.borrow_mut().save();
        }
        for event in &events {
            if let Event::ChunkLoaded { cx, cz } = *event { self.game.world.want_chunk_tile_entities(cx, cz); }
        }
        out.extend(events.into_iter().filter_map(convert));
        out.append(&mut self.hands.out);
    }

    fn pick(&mut self, partial: f32) -> Option<Pick> {
        let id = self.id();
        hands::pick(&mut self.game.world, id, partial)
    }
    fn held(&self) -> Option<(i32, i32)> {
        self.e()?.player().held().map(|s| (s.id.into(), s.count.into()))
    }
    fn swing(&mut self) {
        let id = self.id();
        hands::swing(&mut self.game.world, id);
    }
    fn attack(&mut self, entity: i32) {
        let id = self.id();
        self.game.world.with_entity(id, |e, w| player::attack(e, w, entity));
    }
    fn interact(&mut self, entity: i32) {
        let id = self.id();
        self.game.world.with_entity(id, |e, w| player::interact(e, w, entity));
        self.follow();
    }
    fn use_on_block(&mut self, x: i32, y: i32, z: i32, face: i32) -> bool {
        let id = self.id();
        let used = using::use_block(&mut self.game.world, id, (x, y, z), face as u8);
        self.follow();
        used
    }
    fn use_item(&mut self) -> bool {
        let id = self.id();
        let used = using::use_item(&mut self.game.world, id);
        self.follow();
        used
    }

    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.game.world.block_id(x, y, z)
    }
    fn dig_speed(&self, block: u8) -> f32 {
        hands::dig_speed(&self.game.world, self.id(), block)
    }
    fn hit_block(&mut self, x: i32, y: i32, z: i32, face: i32) {
        hands::put_out_fire(&mut self.game.world, (x, y, z), face);
    }
    fn click_block(&mut self, x: i32, y: i32, z: i32) {
        let id = self.id();
        hands::click_block(&mut self.game.world, id, (x, y, z));
    }
    fn break_block(&mut self, x: i32, y: i32, z: i32, _face: i32, _dug: bool) {
        let id = self.id();
        self.game.world.with_entity(id, |e, w| player::break_block(e, w, (x, y, z)));
    }

    fn select_slot(&mut self, slot: i32) {
        if let Some(e) = self.game.player_mut() {
            e.player_mut().inventory.selected = slot as usize;
        }
    }
    fn scroll_slot(&mut self, amount: i32) {
        if let Some(e) = self.game.player_mut() {
            e.player_mut().inventory.scroll(amount);
        }
    }
    fn pick_block(&mut self, x: i32, y: i32, z: i32) {
        // The block may be far away, and looking at it loads its chunk.
        self.game.world.load_chunk(x >> 4, z >> 4);
        let id = self.block_id(x, y, z);
        if let Some(e) = self.game.player_mut() {
            e.player_mut().inventory.select_item(super::picked_item(id));
        }
    }
    fn drop_item(&mut self) {
        let id = self.id();
        self.game.world.with_entity(id, player::throw_held_item);
    }

    fn respawn(&mut self, show: Show) {
        // Nobody respawns in the Nether, so that takes a journey first.
        let first = if self.dimension == NETHER { LEAVING } else { RESPAWNING };
        let (last, ears) = (self.last.clone(), self.ears());
        self.game.respawn_watched(&mut on_screen([first, RESPAWNING], &last, ears, show));
        self.check_dimension();
    }
    fn chat(&mut self, _text: &str) {}

    /// What an open window holds outside the inventory is lost, as in Beta.
    fn close(&mut self, show: Show) -> Result<(), Unsaved> {
        if std::mem::replace(&mut self.closed, true) {
            return Ok(());
        }
        let (last, ears) = (self.last.clone(), self.ears());
        self.game.world.events.clear();
        let is_saved = self.game.save_watched(&mut on_screen([""; 2], &last, ears, show));
        self.hands.records.borrow_mut().save();
        let events = self.game.world.drain_events();
        if events.contains(&Event::SaveConflict) {
            return Err(Unsaved::Conflict);
        }
        let error = events.into_iter().find_map(|e| if let Event::SaveFailed { error } = e { Some(error) } else { None });
        match error {
            None if is_saved => Ok(()),
            error => Err(Unsaved::Failed(error.unwrap_or_default())),
        }
    }
    fn save_step(&mut self, first: bool) -> bool {
        self.game.save_step(first)
    }

    fn load_all(&mut self, options: &Options) {
        self.game.load_around_player(super::load_radius(options).max(melon_core::game::MIN_LOAD_RADIUS), |_| {});
    }
    fn count(&mut self, stat: i32, amount: i32) {
        // Without the announcement that comes with a real one.
        self.hands.records.borrow_mut().add(stat, amount);
    }

    fn player_entity(&self) -> Option<&Entity> {
        self.e()
    }
    fn window(&self) -> Window {
        hands::show_window(&self.game.world, self.id())
    }
    fn click_window(&mut self, slot: i32, button: i32, shift: bool) {
        let id = self.id();
        self.game.world.with_entity(id, |e, w| using::click_window(w, e, slot, button as u8, shift));
        self.follow();
    }
    fn close_window(&mut self) {
        let id = self.id();
        self.hands.close_window(&mut self.game.world, id);
    }
    fn opened_inventory(&mut self) {
        let id = self.id();
        self.hands.open_inventory(&mut self.game.world, id);
    }
    fn sign_text(&self) -> Option<[String; 4]> {
        self.hands.sign_text()
    }
    fn type_sign(&mut self, lines: [String; 4]) {
        self.hands.type_sign(&mut self.game.world, lines);
    }
    fn finish_sign(&mut self, lines: [String; 4]) {
        self.type_sign(lines);
        let Some(at) = self.hands.finish_sign() else { return };
        if let Some(chunk) = self.game.world.chunks.get_mut(&(at.0 >> 4, at.2 >> 4)) {
            chunk.modified = true;
        }
    }
    fn number_map(&mut self, stack: &mut ItemStack, slot: usize) {
        let before = *stack;
        self.game.world.number_map(stack);
        if stack.damage == before.damage {
            return;
        }
        if let Some(e) = self.game.player_mut() {
            // The stack of the inventory is the one that is drawn, unless it was replaced a moment ago.
            if let Some(own) = e.player_mut().inventory.slots[slot].as_mut().filter(|s| **s == before) {
                own.damage = stack.damage;
            }
        }
    }
    fn map(&self, stack: &ItemStack) -> Option<(MapView, &[u8])> {
        self.game.world.maps.maps.get(&stack.damage).map(|m| map_view(stack.damage, m))
    }
    fn left_by_menu(&mut self) {
        self.hands.count(stats::LEAVE_GAME, 1);
    }
    fn stats(&self) -> std::collections::HashMap<i32, i32> {
        self.hands.records.borrow().all()
    }
}

// --- loading ---

enum News {
    Progress(Progress),
    Ready(Box<Game>),
    Failed(String),
}

/// Opens or creates a world on another thread.
pub struct LocalLoader {
    news: Receiver<News>,
    progress: Progress,
    username: String,
    records: SharedRecords,
}

impl LocalLoader {
    pub fn start(saves: PathBuf, folder: String, name: String, seed: i64, username: &str, records: SharedRecords) -> Self {
        let (tell, news) = channel();
        let world_dir = saves.join(&folder);
        let is_new = !world_dir.join("level.dat").exists();
        std::thread::spawn(move || {
            let result = load(&saves, &folder, &name, seed, is_new, &tell);
            let _ = tell.send(match result {
                Ok(game) => News::Ready(Box::new(game)),
                Err(e) => News::Failed(e.to_string()),
            });
        });
        Self { news, progress: Progress { percent: -1, ..Progress::default() }, username: username.into(), records }
    }
}

fn load(saves: &std::path::Path, folder: &str, name: &str, seed: i64, is_new: bool, tell: &Sender<News>) -> melon_core::Result<Game> {
    let say = |title: &str, stage: &str, percent: i32| {
        let _ = tell.send(News::Progress(Progress { title: title.into(), stage: stage.into(), percent, joining: None }));
    };
    if !is_new && save::is_old_format(saves, folder) {
        let title = "Converting World to Scaevolus' McRegion";
        say(title, "This may take a while :)", 0);
        save::convert_world(saves, folder, |percent| say(title, "This may take a while :)", percent))?;
    }
    let title = if is_new { "Generating level" } else { "Loading level" };
    say(title, "Building terrain", 0);
    let mut game = Game::open_watched(saves, folder, name, seed, &mut |done| say(title, "Building terrain", (done * 100.0) as i32))?;
    // The land that is ready lies around the spawn point, and the player may be elsewhere.
    game.load_around_player(START_RADIUS, |_| {});
    say(title, SIMULATING, -1);
    Ok(game)
}

impl Loader for LocalLoader {
    fn poll(&mut self) -> LoadStep {
        loop {
            match self.news.try_recv() {
                Ok(News::Progress(p)) => self.progress = p,
                Ok(News::Ready(game)) => {
                    return LoadStep::Ready(Box::new(Local::new(*game, &self.username, self.records.clone())));
                }
                Ok(News::Failed(reason)) => return LoadStep::Failed { title: "Failed to load the world".into(), reason },
                Err(TryRecvError::Empty) => return LoadStep::Working(self.progress.clone()),
                Err(TryRecvError::Disconnected) => {
                    return LoadStep::Failed { title: "Failed to load the world".into(), reason: "The world thread stopped".into() };
                }
            }
        }
    }
}
