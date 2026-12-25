//! Plain data the host gives the GUI, and the actions it gets back.

use super::options::Options;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: i32,
    pub count: i32,
    pub damage: i32,
    /// Ticks left of the pickup squash in the hotbar.
    pub pop: i32,
}

impl Stack {
    pub fn new(id: i32, count: i32, damage: i32) -> Self {
        Self { id, count, damage, pop: 0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub folder: String,
    /// Empty shows as "World N".
    pub name: String,
    /// The name stored in the world, which can be missing. The list then shows the folder.
    pub level_name: String,
    pub last_played: i64,
    pub size: i64,
    /// Whether the save is in the old format.
    pub convert: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub name: String,
    pub lines: [String; 2],
    /// Texture name of its icon.
    pub icon: String,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub health: i32,
    /// Health before the last hit, shown while hearts flash.
    pub last_health: i32,
    /// Ticks of invulnerability left after a hit.
    pub hurt_time: i32,
    pub air: i32,
    pub armor: i32,
    pub in_water: bool,
    /// Whether hearts, armour and air show.
    pub survival: bool,
    pub score: i32,
    pub sleep_timer: i32,
    pub hotbar: [Option<Stack>; 9],
    pub selected: i32,
    pub wears_pumpkin: bool,
    /// Light at the player's position, 0..1.
    pub brightness: f32,
    /// Portal overlay strength now and one tick ago.
    pub portal: f32,
    pub last_portal: f32,
    pub pos: [f64; 3],
    pub yaw: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            health: 20,
            last_health: 20,
            hurt_time: 0,
            air: 300,
            armor: 0,
            in_water: false,
            survival: true,
            score: 0,
            sleep_timer: 0,
            hotbar: [None; 9],
            selected: 0,
            wears_pumpkin: false,
            brightness: 1.0,
            portal: 0.0,
            last_portal: 0.0,
            pos: [0.0; 3],
            yaw: 0.0,
        }
    }
}

/// The open container window.
#[derive(Clone, Debug, Default)]
pub struct Window {
    /// Contents in Beta's slot order for the window type.
    pub slots: Vec<Option<Stack>>,
    /// Stack held by the mouse.
    pub cursor: Option<Stack>,
    /// Furnace: burn ticks left, burn ticks of the current fuel, cook ticks done.
    pub burn: i32,
    pub burn_max: i32,
    pub cook: i32,
}

/// F3 text that is not derived from the player.
#[derive(Clone, Debug, Default)]
pub struct Debug {
    pub fps: String,
    pub lines: [String; 4],
    pub max_memory: i64,
    pub total_memory: i64,
    pub free_memory: i64,
}

/// Everything the GUI reads. The host keeps it current; the GUI writes only options and its own selections.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub options: Options,
    pub in_world: bool,
    /// Connected to a server.
    pub remote: bool,
    /// Without a session, multiplayer is greyed out.
    pub logged_in: bool,
    /// Applet mode has no quit button.
    pub applet: bool,
    /// Shows the unlicensed copy notice.
    pub unlicensed: bool,
    pub third_person: bool,
    pub show_debug: bool,
    pub hide_gui: bool,
    pub player: Player,
    pub window: Window,
    pub worlds: Vec<World>,
    /// Where they are. Without it, new worlds get a name that is not in `worlds`, for tests of the screens alone.
    pub saves: Option<std::path::PathBuf>,
    pub packs: Vec<Pack>,
    pub pack: usize,
    /// Values by statistic ID, achievements included.
    pub stats: HashMap<i32, i32>,
    /// A world save is still running.
    pub saving: bool,
    /// Server's login message; `None` until the connection is open.
    pub connection: Option<String>,
    pub debug: Debug,
    /// Local time minus UTC at a moment, both in milliseconds. `None` shows UTC.
    pub utc_offset: Option<fn(i64) -> i64>,
    /// Whose dates to show, such as `en_US`, see [`super::dates`].
    pub region: String,
    pub clipboard: String,
    /// What the sign says that is being written. The server can change it meanwhile. `None` leaves it to the screen.
    pub sign: Option<[String; 4]>,
}

/// First achievement's statistic ID.
pub const ACHIEVEMENT_BASE: i32 = 5_242_880;

impl View {
    pub fn local(&self, utc: i64) -> i64 {
        utc + self.utc_offset.map_or(0, |offset| offset(utc))
    }

    pub fn stat(&self, id: Option<i32>) -> i32 {
        id.and_then(|i| self.stats.get(&i)).copied().unwrap_or(0)
    }
    pub fn has_achievement(&self, index: i32) -> bool {
        self.stats.contains_key(&(ACHIEVEMENT_BASE + index))
    }
}

/// What the host has to do, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A screen opened, by [`super::Screen::name`]. Free the mouse and drop held movement keys.
    Opened(&'static str),
    /// No screen is left. Grab the mouse.
    Closed,
    Sound(&'static str),
    SaveOptions,
    /// Music or sound volume moved.
    VolumeChanged,
    /// A graphics option changed: rebuild all chunks.
    RebuildChunks,
    /// Texture pack or anaglyph changed.
    ReloadTextures,
    /// Load a world, creating it when the folder is new.
    PlayWorld { folder: String, title: String, seed: i64 },
    DeleteWorld { folder: String },
    RenameWorld { folder: String, title: String },
    RefreshPacks,
    SelectPack(usize),
    OpenPackFolder,
    /// The port is what was typed, so it can be out of range.
    Connect { host: String, port: i32 },
    /// Pump the connection while a waiting screen is open.
    NetTick,
    KeepAlive,
    CancelConnect,
    /// Tell the server the player is leaving. [`Action::LeaveWorld`] follows.
    Disconnect,
    /// Save and unload the world.
    LeaveWorld,
    Respawn,
    Chat(String),
    LeaveBed,
    /// A click in the open window. `slot` is -999 outside of it.
    ClickSlot { slot: i32, button: i32, shift: bool },
    /// The player asks to close the window.
    LeaveContainer,
    /// The container screen is gone: return the cursor stack and crafting grid.
    CloseWindow,
    OpenedInventory,
    /// A key changed the text of the sign, which shows at once.
    SignTyped([String; 4]),
    SignDone([String; 4]),
    /// Send the sign text to the server.
    SendSign([String; 4]),
    Quit,
}
