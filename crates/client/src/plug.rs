//! Seams between the client shell and the parts other modules provide: the renderer, the GUI, the
//! entity models, and the running game (single player or server).
//!
//! The shell owns time, input, options, audio and the order things happen in a tick. Everything
//! else is reached through the traits here, so each part can be replaced or stubbed alone.

use crate::input::{MoveInput, ViewAngles};
use crate::options::{Options, Setting};
use melon_core::world::World;
use std::fmt;

// SWARM-STUB: the shared drawing types belong to client/src/render/batch.rs. When that file lands,
// replace these two definitions with `pub use crate::render::batch::{Batch, Vertex};`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Triangles that share one texture and one render state.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    /// Path of the texture inside the jar, such as `gui/gui.png`. Empty means untextured.
    pub texture: String,
    pub verts: Vec<Vertex>,
    pub blend: bool,
    pub depth_test: bool,
    pub depth_write: bool,
    /// Column-major, applied to `pos` before the camera (world) or the GUI projection.
    pub transform: [[f32; 4]; 4],
}

pub const IDENTITY: [[f32; 4]; 4] =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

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
    /// Start a record (`Some("13")`) or stop it (`None`).
    Record { name: Option<String>, x: i32, y: i32, z: i32 },
    /// Numbered world effect: 1000-1005 sounds, 2000 smoke, 2001 block break.
    Effect { id: i32, x: i32, y: i32, z: i32, data: i32 },
    Particle { name: String, pos: [f64; 3], motion: [f64; 3] },
    /// A block changed; meshes that contain it are stale.
    BlockChanged { x: i32, y: i32, z: i32 },
    /// The player is digging this face: throw chips off it.
    BlockHit { x: i32, y: i32, z: i32, face: i32 },
    /// The game asks for a screen: a container, a sign, and so on.
    Open(Screen),
    /// The server or the game closed the current screen.
    CloseScreen,
    Chat(String),
    /// The session is over, with a reason to show.
    Disconnected(String),
}

/// A running world, single player or remote. All coordinates and angles use Beta's conventions.
pub trait Session {
    fn is_remote(&self) -> bool;
    fn world(&self) -> &World;
    fn world_mut(&mut self) -> &mut World;
    fn player(&self) -> PlayerView;
    /// Mouse look, already scaled by the sensitivity.
    fn turn(&mut self, yaw: f32, pitch: f32);

    /// One world tick. `paused` never reaches here in single player.
    fn tick(&mut self, input: MoveInput, options: &Options);
    /// Move everything that happened since the last call into `out`.
    fn drain_events(&mut self, out: &mut Vec<WorldEvent>);

    fn pick(&self, partial: f32) -> Option<Pick>;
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
    fn respawn(&mut self);
    /// Chat text or a `/command`.
    fn chat(&mut self, text: &str);
    /// Save the world, or tell the server the player left.
    fn close(&mut self);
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
    /// The session ended or could not start.
    Disconnected { title: String, reason: String },
    /// The block at this position opened its screen (chest, furnace, workbench, dispenser, sign).
    Block { x: i32, y: i32, z: i32 },
    /// A container opened by the server.
    Window { id: i32, kind: i32, title: String, slots: i32 },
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
    Open(Screen),
    Start(StartRequest),
    /// Save and leave the world, then show the main menu.
    LeaveWorld,
    Respawn,
    /// The button click sound.
    Click,
    SetSlider(Setting, f32),
    Cycle(Setting, i32),
    SetKey(usize, i32),
    SetLastServer(String),
    SetTexturePack(String),
    SaveOptions,
    Chat(String),
    Quit,
}

/// Handed to every GUI call.
pub struct GuiContext<'a> {
    pub size: ScaledSize,
    pub options: &'a Options,
    pub session: Option<&'a mut (dyn Session + 'static)>,
    pub username: &'a str,
    pub actions: &'a mut Vec<GuiAction>,
}

/// Per-frame data for drawing the HUD and the open screen.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiFrame<'a> {
    pub partial: f32,
    /// Pointer in GUI units.
    pub mouse: (i32, i32),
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
    /// `60 fps, 3 chunk updates`
    pub fps: &'a str,
    /// Frame times and tick times in nanoseconds, oldest first, 512 entries.
    pub frame_times: &'a [i64],
    pub tick_times: &'a [i64],
}

pub trait Gui {
    /// Replace the open screen. `None` closes it.
    fn open(&mut self, screen: Option<Screen>, ctx: &mut GuiContext);
    fn screen(&self) -> Option<ScreenInfo>;
    /// The GUI size changed; lay the open screen out again.
    fn resize(&mut self, ctx: &mut GuiContext);
    fn key(&mut self, ch: char, code: i32, ctx: &mut GuiContext);
    fn mouse_down(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext);
    /// Button released, or the pointer moved (`button` is -1).
    fn mouse_up(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext);
    /// Runs every tick, also without a world: chat fading, splash text and so on.
    fn tick_hud(&mut self, ctx: &mut GuiContext);
    fn tick_screen(&mut self, ctx: &mut GuiContext);
    /// Add a line to the chat log.
    fn chat_line(&mut self, text: &str);
    /// Short text above the hotbar. `rainbow` is used for record titles.
    fn overlay(&mut self, text: &str, rainbow: bool);
    fn draw(&mut self, frame: &GuiFrame, ctx: &mut GuiContext, out: &mut Vec<Batch>);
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
}

/// One frame to draw. The world is drawn first, then `entities` with the world camera, then `gui`
/// with an orthographic projection of `size.exact` units.
pub struct Frame<'a> {
    pub size: ScaledSize,
    pub options: &'a Options,
    pub world: Option<WorldFrame<'a>>,
    pub entities: &'a [Batch],
    pub gui: &'a [Batch],
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Top row first, 4 bytes per pixel.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Image({}x{})", self.width, self.height)
    }
}

pub trait Renderer {
    fn resize(&mut self, width: u32, height: u32);
    /// A world was entered or left; drop everything cached from the old one.
    fn world_changed(&mut self);
    fn block_changed(&mut self, x: i32, y: i32, z: i32);
    /// Rebuild all chunk meshes (graphics settings, fog distance).
    fn reload_chunks(&mut self);
    fn reload_textures(&mut self);
    /// Runs every unpaused tick: animated textures, light flicker, rain, particles. Effects that
    /// need the shell, such as the rain sound, go to `out`.
    fn tick(&mut self, session: Option<&dyn Session>, options: &Options, out: &mut Vec<WorldEvent>);
    fn world_event(&mut self, event: &WorldEvent, session: &dyn Session);
    fn draw(&mut self, frame: &Frame);
    /// Pixels of the last drawn frame.
    fn read_pixels(&mut self) -> Option<Image>;
    /// Chunk meshes built since the last call, for the F3 text.
    fn take_chunk_updates(&mut self) -> u32;
}

pub trait EntityModels {
    /// Add every visible entity, tile entity and the held item to `out`.
    fn draw(&mut self, world: &WorldFrame, options: &Options, out: &mut Vec<Batch>);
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
