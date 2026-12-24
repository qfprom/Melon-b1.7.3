//! Things the simulation tells the outside (renderer, sound, network) about.
//!
//! The core never plays a sound or draws a particle. It pushes an [`Event`] onto `World::events`
//! and whoever owns the world drains the list once per tick with `World::drain_events`.

/// One thing that happened during a tick, in the order it happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Positioned sound effect, by Beta sound name ("random.explode").
    Sound { name: &'static str, x: f64, y: f64, z: f64, volume: f32, pitch: f32 },
    /// A record starts at the jukebox (`Some("13")`) or stops (`None`).
    Record { name: Option<&'static str>, x: i32, y: i32, z: i32 },
    /// One particle, by Beta particle name ("smoke"), with its velocity.
    Particle { name: &'static str, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64 },
    /// Combined sound and particle effect with a numeric code (packet 61): 1000..=2004.
    /// `except` is the entity that caused it and already played it locally. In single player 1003, 1004 and
    /// 2000 come as [`Event::Sound`] and [`Event::Particle`] instead: see `world::effects`.
    Aux { except: Option<i32>, kind: i32, x: i32, y: i32, z: i32, data: i32 },
    /// The block or metadata at one position changed and must be redrawn or sent.
    BlockChanged { x: i32, y: i32, z: i32 },
    /// Everything in this inclusive box must be redrawn (light changes, chunk data).
    AreaDirty { x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32 },
    /// The global sky darkening changed, so every sky-lit mesh is stale.
    SkyDarkeningChanged,
    /// Note block or piston action (packet 54).
    BlockAction { x: i32, y: i32, z: i32, a: i32, b: i32 },
    /// Entity entered or left the world.
    EntityAdded { id: i32 },
    EntityRemoved { id: i32 },
    /// Entity status byte (packet 38): 2 hurt, 3 died, 6/7 taming, 8 shake.
    EntityStatus { id: i32, status: i8 },
    /// Arm swing and similar (packet 18).
    EntityAnimation { id: i32, animation: i8 },
    /// Something blew up. Its sound and smoke are events of their own.
    Exploded(crate::explosion::Explosion),
    /// Entity `by` picked `count` things up (packet 22). A client shows the thing, which may have left the
    /// world by now, flying from here to it.
    PickedUp { id: i32, by: i32, count: i32, kind: Box<crate::entity::EntityKind>, at: [f64; 3], motion: [f64; 3], turn: [f32; 2] },
    /// Lightning struck here; the bolt is in `World::bolts`.
    Lightning { id: i32, x: f64, y: f64, z: f64 },
    /// Rain started (`true`) or stopped.
    RainChanged { raining: bool },
    TileEntityChanged { x: i32, y: i32, z: i32 },
    /// Something could not be written to the save. At most one per round of saving; whatever it was is tried
    /// again in the next.
    SaveFailed { error: String },
    /// Another program has opened this world, so nothing is saved from here on. Beta leaves the world without
    /// saving and shows "Level save conflict".
    SaveConflict,
    ChunkLoaded { cx: i32, cz: i32 },
    ChunkUnloaded { cx: i32, cz: i32 },
    /// Chat line for the local player or for everyone on a server.
    Chat { text: String },
}
