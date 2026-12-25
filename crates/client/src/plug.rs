//! Seams between the client shell and the parts other modules provide: the renderer, the GUI, the
//! entity models, and the running game (single player or server).
//!
//! The shell owns time, input, options, audio and the order things happen in a tick. Everything
//! else is reached through the traits here, so each part can be replaced or stubbed alone.

use crate::entity_render::hand::MapView;
use crate::entity_render::tiles::BlockMesher;
use crate::entity_render::{Canvas, Surroundings};
use crate::gui::{EntityView, Layer, Pack, Window};
use crate::input::{MoveInput, ViewAngles};
use crate::options::{Effect, Options};
use melon_core::entity::{Entity, EntityKind};
use melon_core::item::ItemStack;
use melon_core::world::World;
use std::collections::HashMap;

pub use crate::gui::screens::Kind as ContainerKind;
pub use crate::render::jar::Image;
pub use crate::render::scene::Stage;

/// Window size and the GUI size derived from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledSize {
    pub window: (i32, i32),
    /// GUI units, rounded up. Screens lay themselves out with this.
    pub width: i32,
    pub height: i32,
    /// Exact GUI size, used for the projection.
    pub exact: (f64, f64),
    /// Window pixels per GUI unit.
    pub factor: i32,
}

impl ScaledSize {
    /// `gui_scale` 0 picks the largest factor that keeps at least 320x240 units.
    pub fn new(gui_scale: i32, width: i32, height: i32) -> Self {
        let limit = if gui_scale == 0 { 1000 } else { gui_scale };
        let mut factor = 1;
        while factor < limit && width / (factor + 1) >= 320 && height / (factor + 1) >= 240 {
            factor += 1;
        }
        let exact = (width as f64 / factor as f64, height as f64 / factor as f64);
        ScaledSize { window: (width, height), width: exact.0.ceil() as i32, height: exact.1.ceil() as i32, exact, factor }
    }

    /// Window pixel (from the top left) to GUI units, with Beta's rounding.
    pub fn to_gui(&self, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = (self.window.0.max(1), self.window.1.max(1));
        let from_bottom = h - 1 - y;
        (x * self.width / w, self.height - from_bottom * self.height / h - 1)
    }
}

// ---------------------------------------------------------------------------------------------
// The running game

/// What the crosshair points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Block { x: i32, y: i32, z: i32, face: i32 },
    Entity(i32),
}

/// The local player as the shell needs it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayerView {
    /// Eye position now and one tick ago.
    pub pos: [f64; 3],
    pub prev_pos: [f64; 3],
    /// Where the picture moves from. `prev_pos`, unless a server put the player elsewhere since the last tick.
    pub drawn_from: [f64; 3],
    pub angles: ViewAngles,
    pub health: i32,
    pub sleeping: bool,
    /// The head is inside an opaque block, which forces first person.
    pub in_wall: bool,
}

/// Things that happened in the world during a tick, for the shell to play or show.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldEvent {
    Sound { name: String, x: f64, y: f64, z: f64, volume: f32, pitch: f32 },
    /// A sound without a place, always at full volume.
    Interface { name: String, pitch: f32 },
    /// Start a record (`Some("13")`) or stop it (`None`).
    Record { name: Option<String>, x: i32, y: i32, z: i32 },
    /// Numbered world effect: 1000-1005 sounds, 2000 smoke, 2001 block break. The
    /// shell plays the sounds and turns 2000 into particles; the renderer only has to act on 2001.
    Effect { id: i32, x: i32, y: i32, z: i32, data: i32 },
    Particle { name: String, pos: [f64; 3], motion: [f64; 3] },
    /// A block changed; meshes that contain it are stale.
    BlockChanged { x: i32, y: i32, z: i32 },
    /// Everything in this box, corners included, has to be drawn again.
    AreaChanged { min: [i32; 3], max: [i32; 3] },
    /// The player is in another dimension now.
    WorldChanged,
    /// Another program has opened this world, so the game leaves it as it is.
    SaveConflict,
    /// The player got a new body, after death.
    NewPlayer,
    /// An item or arrow flies to the one who picked it up.
    PickedUp(PickedUp),
    /// The player is digging this face: throw chips off it.
    BlockHit { x: i32, y: i32, z: i32, face: i32 },
    /// The game asks for a screen: a container, a sign, and so on.
    Open(Screen),
    /// The server or the game closed the current screen.
    CloseScreen,
    Chat(String),
    /// A chat line given by its key in the language file.
    Translated(String),
    /// Goal number `0` was reached for the first time.
    Achievement(usize),
    /// The session is over, with a reason to show: text or a language key.
    Disconnected { reason: String, kicked: bool },
}

/// An entity that somebody picked up, as it was at that moment.
#[derive(Debug, Clone, PartialEq)]
pub struct PickedUp {
    pub id: i32,
    pub by: i32,
    pub kind: EntityKind,
    pub at: [f64; 3],
    pub motion: [f64; 3],
    pub turn: [f32; 2],
}

/// A running world, single player or remote. All coordinates and angles use Beta's conventions.
pub trait Session: std::any::Any {
    fn is_remote(&self) -> bool;
    fn world(&self) -> &World;
    fn world_mut(&mut self) -> &mut World;
    fn player(&self) -> PlayerView;
    /// Mouse look, already scaled by the sensitivity.
    fn turn(&mut self, yaw: f32, pitch: f32);

    /// One world tick. `paused` never reaches here in single player.
    /// `show` is for loading screens, when the player changes dimension.
    fn tick(&mut self, input: MoveInput, options: &Options, show: Show);
    /// Move everything that happened since the last call into `out`.
    fn drain_events(&mut self, out: &mut Vec<WorldEvent>);

    /// What the crosshair is on. Land that the look goes through is made if it is not there yet.
    fn pick(&mut self, partial: f32) -> Option<Pick>;
    /// Id and count of the held item.
    fn held(&self) -> Option<(i32, i32)>;
    fn swing(&mut self);
    fn attack(&mut self, entity: i32);
    fn interact(&mut self, entity: i32);
    /// Use the held item on a block face. True when something happened.
    fn use_on_block(&mut self, x: i32, y: i32, z: i32, face: i32) -> bool;
    /// Use the held item in the air. True when something happened.
    fn use_item(&mut self) -> bool;

    // Digging. The shell keeps the progress; the session applies the results.
    fn block_id(&self, x: i32, y: i32, z: i32) -> u8;
    /// Damage dealt to this block per tick; 1 or more breaks it at once.
    fn dig_speed(&self, x: i32, y: i32, z: i32) -> f32;
    /// A server has to know which slot is in the hand. Called at the start of each tick and while digging goes on.
    fn report_slot(&mut self) {}
    /// The player starts to hit a block: put out fire on that face, or tell the server.
    fn hit_block(&mut self, x: i32, y: i32, z: i32, face: i32);
    /// Run the block's own click action (doors, note blocks, buttons).
    fn click_block(&mut self, x: i32, y: i32, z: i32);
    /// Remove the block and harvest it. `dug` is false when the first hit already broke it, which
    /// a server is not told about.
    fn break_block(&mut self, x: i32, y: i32, z: i32, face: i32, dug: bool);

    /// Hotbar slot 0-8.
    fn select_slot(&mut self, slot: i32);
    /// Wheel movement; positive selects the slot to the left.
    fn scroll_slot(&mut self, amount: i32);
    /// Select the slot holding the block under the crosshair.
    fn pick_block(&mut self, x: i32, y: i32, z: i32);
    fn drop_item(&mut self);
    fn respawn(&mut self, show: Show);
    /// Chat text or a `/command`.
    fn chat(&mut self, text: &str);
    /// Save the world, or tell the server the player left.
    fn close(&mut self, show: Show) -> Result<(), Unsaved>;
    /// The pause menu asks this in every frame, with `first` in the one it opens in. Saves a little of the world.
    /// False while there is more to save.
    fn save_step(&mut self, _first: bool) -> bool {
        true
    }
    /// Load all land that can be seen, at once.
    fn load_all(&mut self, _options: &Options) {}
    /// Add to a statistic, as if the player had earned it.
    fn count(&mut self, _stat: i32, _amount: i32) {}

    // What only the real sessions have. A scripted one can do without.

    /// The local player's entity.
    fn player_entity(&self) -> Option<&Entity> {
        None
    }
    /// Contents of the open container, or of the player's own window.
    fn window(&self) -> Window {
        Window::default()
    }
    /// A click in that window. `slot` is -999 outside of it.
    fn click_window(&mut self, _slot: i32, _button: i32, _shift: bool) {}
    /// The window's screen is gone: put the cursor stack and the crafting grid away.
    /// The player closes the window himself. The screen goes after this, and `close_window` follows.
    fn leave_window(&mut self) {}
    /// The screen of the window is gone, for whatever reason.
    fn close_window(&mut self) {}
    /// The player opened the inventory screen.
    fn opened_inventory(&mut self) {}
    /// What the sign says that asked for a text.
    fn sign_text(&self) -> Option<[String; 4]> {
        None
    }
    /// The text so far of the sign that asked for it.
    fn type_sign(&mut self, _lines: [String; 4]) {}
    /// The sign that asked for a text is finished.
    fn finish_sign(&mut self, _lines: [String; 4]) {}
    fn leave_bed(&mut self) {}
    /// The player leaves through the pause menu, which counts as a game left.
    fn left_by_menu(&mut self) {}
    /// Statistics and achievements by number.
    fn stats(&self) -> HashMap<i32, i32> {
        HashMap::new()
    }
    /// Before the map in hand is drawn. Beta's client gives a map without data a number of its own.
    fn number_map(&mut self, _stack: &mut ItemStack, _slot: usize) {}
    /// What a held map shows, and its pixels.
    fn map(&self, _stack: &ItemStack) -> Option<(MapView, &[u8])> {
        None
    }
}

/// How a world is started.
#[derive(Debug, Clone, PartialEq)]
pub enum StartRequest {
    Local { folder: String, name: String, seed: i64 },
    Remote { host: String, port: u16 },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Progress {
    pub title: String,
    pub stage: String,
    /// 0 to 100, or -1 when unknown.
    pub percent: i32,
    /// Joining a server: the GUI shows its own screens, which can cancel.
    pub joining: Option<Joining>,
}

/// Puts a loading screen up at once, for work that keeps the game waiting.
pub type Show<'a> = &'a mut dyn FnMut(Wait);

/// Why a world was not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsaved {
    /// Another program has it open.
    Conflict,
    Failed(String),
}

pub enum Wait<'a> {
    /// The player is about to leave this world. `events` are the last ones that he hears of it, at `ears`.
    Leaving { events: Vec<WorldEvent>, ears: [f64; 3] },
    Screen(&'a Progress),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Joining {
    /// No answer from the host yet.
    Connecting,
    /// The connection is open; the server's word about logging in.
    LoggingIn(String),
    /// Waiting for the player's place in the world.
    Downloading,
}

pub enum LoadStep {
    Working(Progress),
    Ready(Box<dyn Session>),
    Failed { title: String, reason: String },
}

/// A world being loaded. Polled once per frame and must not block.
pub trait Loader {
    fn poll(&mut self) -> LoadStep;
}

pub trait SessionFactory {
    fn start(&mut self, request: &StartRequest, username: &str) -> Box<dyn Loader>;
    /// Write the statistics if they changed.
    fn save_stats(&mut self) {}
}

// ---------------------------------------------------------------------------------------------
// GUI

/// Screens the shell or the game can ask for. The GUI may open others by itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    MainMenu,
    Pause,
    GameOver,
    /// Shown while sleeping on a server.
    Sleeping,
    Inventory,
    Chat,
    /// Two programs have the same world open.
    SaveConflict,
    /// The session ended or could not start.
    Disconnected { title: String, reason: String },
    Container { kind: ContainerKind, title: String },
    Sign { lines: [String; 4], wall: bool, meta: i32 },
    /// Joining a server, at the start.
    Connecting,
    /// Waiting for the server to send another dimension.
    Downloading,
}

/// Facts about the open screen that change how the shell behaves.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub name: String,
    /// Single player stops while this screen is open.
    pub pauses_game: bool,
    /// Movement keys and hotbar keys still work (the inventory).
    pub passes_input: bool,
    /// Held keys repeat (text entry).
    pub key_repeat: bool,
}

/// What a screen wants done. Applied by the shell after the GUI call returns.
#[derive(Debug, Clone, PartialEq)]
pub enum GuiAction {
    /// Close the screen and return to the game, or to the main menu when there is none.
    Close,
    /// Close and take the mouse again, even if closing led to the game over screen first. The pause
    /// menu and every screen without its own Escape handling do this.
    Resume,
    Open(Screen),
    Start(StartRequest),
    /// Save and leave the world, then show the main menu.
    LeaveWorld,
    Respawn,
    /// The button click sound.
    Click,
    /// A screen is in front that the GUI opened by itself: free the mouse.
    Opened,
    /// The GUI closed its last screen: take the mouse.
    Closed,
    /// Take over all settings. The effect of the change comes as an action of its own.
    SetOptions(Box<Options>),
    Apply(Effect),
    SaveOptions,
    RefreshPacks,
    SelectPack(usize),
    OpenPackFolder,
    /// Stop loading or joining, and go back to the title screen.
    CancelLoading,
    Chat(String),
    Quit,
}

/// Handed to every GUI call.
pub struct GuiContext<'a> {
    pub size: ScaledSize,
    pub options: &'a Options,
    pub session: Option<&'a mut (dyn Session + 'static)>,
    pub username: &'a str,
    /// Texture packs and the one in use.
    pub packs: (&'a [Pack], usize),
    pub loading: Option<&'a Progress>,
    /// A shift key is down.
    pub shift: bool,
    /// Wall clock in milliseconds.
    pub now: i64,
    pub camera: CameraMode,
    pub actions: &'a mut Vec<GuiAction>,
}

/// Per-frame data for drawing the HUD and the open screen.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiFrame<'a> {
    pub partial: f32,
    /// Pointer in GUI units.
    pub mouse: (i32, i32),
    /// The left button is down now. Presses come with the ticks, but lists look at the button as they draw.
    pub pressed: bool,
    /// F1 hides the HUD. An open screen is still drawn.
    pub hide_hud: bool,
    pub in_world: bool,
    pub debug: Option<DebugInfo<'a>>,
    /// Damage to the block being dug, 0 to 1, interpolated.
    pub dig_progress: f32,
    /// Set while a world loads; the screen shows only this.
    pub loading: Option<&'a Progress>,
}

/// F3 overlay data owned by the shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugInfo<'a> {
    /// Four lines about chunks, entities and particles.
    pub lines: &'a [String; 4],
    /// `60 fps, 3 chunk updates`
    pub fps: &'a str,
    /// Rings of frame times and tick times in nanoseconds, and where the next one goes.
    pub frame_times: &'a [i64],
    pub tick_times: &'a [i64],
    pub next: usize,
}

/// What the projection of a layer covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// The visible GUI pixels.
    Visible,
    /// The GUI size rounded up to whole pixels.
    Whole,
    /// Pixels of the window.
    Window,
}

/// One layer of the interface. Depth starts fresh for each.
pub struct GuiLayer {
    pub layer: Layer,
    pub span: Span,
}

pub trait Gui {
    /// Replace the open screen. `None` closes it.
    fn open(&mut self, screen: Option<Screen>, ctx: &mut GuiContext);
    fn screen(&self) -> Option<ScreenInfo>;
    /// The GUI size changed; lay the open screen out again.
    fn resize(&mut self, ctx: &mut GuiContext);
    /// Around the input of a tick: the screen that is open at the start gets all of it, also what comes after it closed.
    fn read_input(&mut self, begins: bool);
    fn key(&mut self, ch: char, code: i32, ctx: &mut GuiContext);
    fn mouse_down(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext);
    /// Button released, or the pointer moved (`button` is -1).
    fn mouse_up(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext);
    /// Runs every tick, also without a world: chat fading, splash text and so on.
    fn tick_hud(&mut self, ctx: &mut GuiContext);
    fn tick_screen(&mut self, ctx: &mut GuiContext);
    /// Add a line to the chat log.
    fn chat_line(&mut self, text: &str);
    /// The same with a key of the language file.
    fn chat_translated(&mut self, key: &str);
    /// Title of the record that starts, above the hotbar.
    fn record_title(&mut self, title: &str);
    /// Announce an achievement by its number.
    fn achievement(&mut self, index: usize, now: i64);
    /// Tell how to reach the first achievement. Called every tick until it is.
    fn inventory_hint(&mut self, _now: i64) {}
    fn draw(&mut self, frame: &GuiFrame, ctx: &mut GuiContext, out: &mut Vec<GuiLayer>);
}

// ---------------------------------------------------------------------------------------------
// Drawing

/// Which way the camera looks at the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CameraMode {
    /// F5. Beta has one third person view, from behind.
    pub third_person: bool,
    /// F8. Only the mouse is smoothed; the renderer may ignore it.
    pub cinematic: bool,
}

pub struct WorldFrame<'a> {
    pub session: &'a dyn Session,
    pub player: PlayerView,
    pub camera: CameraMode,
    pub partial: f32,
    pub paused: bool,
    /// Block under the crosshair, for the outline.
    pub pick: Option<Pick>,
    pub dig_progress: f32,
    pub hide_hud: bool,
    /// F3 is on, which also puts numbers over the mobs.
    pub show_debug: bool,
}

/// One frame to draw: the world, then the interface.
pub struct Frame<'a> {
    pub size: ScaledSize,
    pub options: &'a Options,
    pub world: Option<WorldFrame<'a>>,
    pub gui: &'a [GuiLayer],
}

pub trait Renderer {
    /// From now on, draw no frame before every chunk mesh is there.
    fn finish_chunks(&mut self) {}
    fn resize(&mut self, width: u32, height: u32);
    /// A world was entered or left; drop everything cached from the old one.
    fn world_changed(&mut self);
    fn block_changed(&mut self, x: i32, y: i32, z: i32);
    /// Everything in this box changed, corners included.
    fn area_changed(&mut self, _min: [i32; 3], _max: [i32; 3]) {}
    /// Rebuild all chunk meshes (graphics settings, fog distance).
    fn reload_chunks(&mut self);
    fn reload_textures(&mut self);
    /// Runs every unpaused tick: animated textures, light flicker, rain, particles. Effects that
    /// need the shell, such as the rain sound, go to `out`.
    fn tick(&mut self, session: Option<&dyn Session>, options: &Options, out: &mut Vec<WorldEvent>);
    fn world_event(&mut self, event: &WorldEvent, session: &dyn Session);
    /// The second half of a tick, after everything else moved: particles.
    fn tick_particles(&mut self, _session: &dyn Session, _options: &Options, _out: &mut Vec<WorldEvent>) {}
    /// Draw a frame. `models` adds entities, the hand, the overlays and the figure in the inventory.
    fn draw(&mut self, frame: &Frame, models: &mut dyn EntityModels);
    /// Pixels of the last drawn frame.
    fn read_pixels(&mut self) -> Option<Image>;
    /// Chunk meshes built since the last call, for the F3 text.
    fn take_chunk_updates(&mut self) -> u32;
    /// Chunks that the first picture of a world loads in Beta, each with the eight around it.
    fn take_first_land(&mut self) -> Vec<(i32, i32)> {
        Vec::new()
    }

    /// "C: ..." about chunks and "P: ..." about particles, for the debug screen.
    fn debug_lines(&self) -> [String; 2] {
        Default::default()
    }

    /// Texture packs on disk and the one in use.
    fn packs(&self) -> (Vec<Pack>, usize) {
        Default::default()
    }
    fn refresh_packs(&mut self) {}
    /// Use a pack. Returns its name for the options file.
    fn select_pack(&mut self, _index: usize) -> Option<String> {
        None
    }
    fn pack_folder(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// Where the camera is and what it can see.
pub struct Sight<'a> {
    pub camera: [f64; 3],
    /// Whether any part of a box in the world may be in view.
    pub sees: &'a dyn Fn([f64; 6]) -> bool,
    pub world: &'a dyn Surroundings,
    /// Draws blocks on the move.
    pub blocks: &'a dyn BlockMesher,
}

pub trait EntityModels {
    /// The hand is about to be drawn.
    fn before_hand(&mut self, _session: &mut dyn Session) {}
    /// Add what belongs to this stage.
    fn draw(&mut self, stage: Stage, world: &WorldFrame, options: &Options, sight: &Sight, out: &mut Canvas);
    /// An item on its way to whoever picked it up.
    fn picked_up(&mut self, item: &PickedUp, at: [f64; 3], world: &WorldFrame, options: &Options, sight: &Sight, out: &mut Canvas);
    /// The local player inside a screen. The canvas already stands where the feet belong.
    fn figure(&mut self, figure: &EntityView, frame: &WorldFrame, options: &Options, world: &dyn Surroundings, out: &mut Canvas);
    /// How many entities the last frame showed, for the debug screen.
    fn drawn(&self) -> usize {
        0
    }
    /// Lit normals have unit length from now on, see [`Canvas::normalize`]. It changes the icons of blocks, too.
    fn normalizes(&self) -> bool {
        false
    }
    /// Textures made since the last call, such as the held map.
    fn take_textures(&mut self) -> Vec<(String, Image)>;
    /// The arm swings, or an item was used or replaced.
    fn hand(&mut self, action: HandAction);
    fn tick(&mut self, session: &dyn Session);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandAction {
    /// An item was used in the air.
    Used,
    /// An item was used on a block and its count changed.
    Placed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_scales_by_two() {
        let s = ScaledSize::new(0, 854, 480);
        assert_eq!((s.factor, s.width, s.height), (2, 427, 240));
        assert_eq!(ScaledSize::new(1, 854, 480).factor, 1);
    }

    #[test]
    fn pointer_maps_to_the_whole_gui() {
        let s = ScaledSize::new(0, 854, 480);
        assert_eq!(s.to_gui(0, 0), (0, 0));
        assert_eq!(s.to_gui(853, 479), (426, 239));
    }
}
