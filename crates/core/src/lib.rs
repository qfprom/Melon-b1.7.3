use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub mod binio;
pub mod nbt;
pub mod packets;
pub mod world;
pub mod region;
pub mod java_random;
pub mod noise;
pub mod math_helper;
pub mod worldgen;
pub mod caves;
pub mod populate;
pub mod gen_level;
pub mod big_tree;
pub mod game;
pub mod physics;
pub mod blocks;
pub mod items;
pub mod save;
pub mod crafting;
pub mod furnace;
pub mod tools;
pub mod lighting;
pub mod weather;
pub mod dimension;
pub mod events;
pub mod block;
pub mod disk;
pub mod entity;
pub mod explosion;
pub mod tile_entity;
pub mod item;
pub mod input;
pub mod digging;
pub mod container;
pub mod stats;
// SWARM-STUB: added by the client integrator, for saving after a crash.
pub mod unwind;
pub mod net;

/// Project identity constants.
pub const PROJECT_NAME: &str = "Melon b1.7.3";
pub const TARGET_VERSION: &str = "Minecraft Java Edition Beta 1.7.3";

/// Placeholder tick rate used by Beta-era Minecraft logic (20 ticks/second).
pub const TICKS_PER_SECOND: u32 = 20;
pub const NANOS_PER_TICK: u64 = 1_000_000_000u64 / TICKS_PER_SECOND as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionInfo {
    pub name: &'static str,
    pub target: &'static str,
}

pub fn version_info() -> VersionInfo {
    VersionInfo {
        name: PROJECT_NAME,
        target: TARGET_VERSION,
    }
}

#[derive(Debug)]
pub enum MelonError {
    Io(io::Error),
    Parse(String),
    Config(String),
    Message(String),
    /// Another program opened the world, or its lock cannot be read. Nothing may be written any more.
    SessionLost(String),
}

impl fmt::Display for MelonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MelonError::Io(e) => write!(f, "io error: {e}"),
            MelonError::Parse(e) => write!(f, "parse error: {e}"),
            MelonError::Config(e) => write!(f, "config error: {e}"),
            MelonError::Message(e) | MelonError::SessionLost(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for MelonError {}

impl From<io::Error> for MelonError {
    fn from(value: io::Error) -> Self {
        MelonError::Io(value)
    }
}

pub type Result<T> = std::result::Result<T, MelonError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
        }
    }
}

pub fn log(level: LogLevel, target: &str, message: &str) {
    eprintln!("[{}] [{}] {}", level.as_str(), target, message);
}

#[macro_export]
macro_rules! log_info {
    ($target:expr, $($arg:tt)*) => {
        $crate::log($crate::LogLevel::Info, $target, &format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($target:expr, $($arg:tt)*) => {
        $crate::log($crate::LogLevel::Warn, $target, &format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_error {
    ($target:expr, $($arg:tt)*) => {
        $crate::log($crate::LogLevel::Error, $target, &format!($($arg)*))
    };
}

/// Minimal server properties (M1 bootstrap). This is not yet Beta parity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub server_ip: String,
    pub server_port: u16,
    pub level_name: String,
    pub max_players: u32,
    pub online_mode: bool,
    pub view_distance: u32,
    pub motd: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            server_ip: "127.0.0.1".to_string(),
            server_port: 25565,
            level_name: "world".to_string(),
            max_players: 20,
            online_mode: false, // offline-first for local dev/testing
            view_distance: 10,
            motd: "Melon b1.7.3 server".to_string(),
        }
    }
}

impl ServerConfig {
    pub fn parse_properties(input: &str) -> Result<Self> {
        let mut cfg = Self::default();
        for (line_no, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            let Some((k, v)) = line.split_once('=') else {
                return Err(MelonError::Parse(format!("invalid properties line {}: {}", line_no + 1, raw)));
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "server-ip" => cfg.server_ip = val.to_string(),
                "server-port" => cfg.server_port = val.parse().map_err(|_| MelonError::Parse(format!("invalid server-port: {val}")))?,
                "level-name" => cfg.level_name = val.to_string(),
                "max-players" => cfg.max_players = val.parse().map_err(|_| MelonError::Parse(format!("invalid max-players: {val}")))?,
                "online-mode" => cfg.online_mode = parse_bool(val).ok_or_else(|| MelonError::Parse(format!("invalid online-mode: {val}")))?,
                "view-distance" => cfg.view_distance = val.parse().map_err(|_| MelonError::Parse(format!("invalid view-distance: {val}")))?,
                "motd" => cfg.motd = val.to_string(),
                _ => {
                    // ignore unknown keys for forward/manual compatibility
                }
            }
        }
        Ok(cfg)
    }

    pub fn to_properties_string(&self) -> String {
        format!(
            "# Melon b1.7.3 server properties (bootstrap)\nserver-ip={}\nserver-port={}\nlevel-name={}\nmax-players={}\nonline-mode={}\nview-distance={}\nmotd={}\n",
            self.server_ip,
            self.server_port,
            self.level_name,
            self.max_players,
            self.online_mode,
            self.view_distance,
            self.motd,
        )
    }

    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let text = fs::read_to_string(path)?;
            Self::parse_properties(&text)
        } else {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; }
            }
            let cfg = Self::default();
            let mut f = fs::File::create(path)?;
            f.write_all(cfg.to_properties_string().as_bytes())?;
            Ok(cfg)
        }
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Fixed-step tick clock (20 TPS default).
#[derive(Debug, Clone)]
pub struct TickClock {
    tick_duration: Duration,
    last: Instant,
    accumulator: Duration,
    tick: u64,
}

impl TickClock {
    pub fn new(ticks_per_second: u32) -> Self {
        let tps = ticks_per_second.max(1);
        Self {
            tick_duration: Duration::from_nanos(1_000_000_000u64 / tps as u64),
            last: Instant::now(),
            accumulator: Duration::ZERO,
            tick: 0,
        }
    }

    pub fn tick(&self) -> u64 { self.tick }
    pub fn tick_duration(&self) -> Duration { self.tick_duration }

    /// Advance clock and return number of fixed ticks to run (capped).
    pub fn advance(&mut self, now: Instant, max_ticks: u32) -> u32 {
        let mut delta = now.saturating_duration_since(self.last);
        // Clamp huge deltas (pause/debugger) to avoid spiral of death.
        let max_delta = self.tick_duration.saturating_mul(max_ticks.max(1));
        if delta > max_delta {
            delta = max_delta;
        }
        self.last = now;
        self.accumulator += delta;
        let mut ticks = 0u32;
        while self.accumulator >= self.tick_duration && ticks < max_ticks {
            self.accumulator -= self.tick_duration;
            self.tick += 1;
            ticks += 1;
        }
        ticks
    }
}

pub struct StopFlag {
    stop: AtomicBool,
}

impl StopFlag {
    pub fn new() -> Self { Self { stop: AtomicBool::new(false) } }
    pub fn request_stop(&self) { self.stop.store(true, Ordering::Relaxed); }
    pub fn is_stopped(&self) -> bool { self.stop.load(Ordering::Relaxed) }
}

impl Default for StopFlag {
    fn default() -> Self { Self::new() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self { Self { x, z } }

    pub fn from_block(x: i32, z: i32) -> Self {
        Self { x: x.div_euclid(16), z: z.div_euclid(16) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3d {
    pub const fn new(x: f64, y: f64, z: f64) -> Self { Self { x, y, z } }

    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn version_info_matches_target() {
        let info = version_info();
        assert_eq!(info.name, "Melon b1.7.3");
        assert_eq!(info.target, "Minecraft Java Edition Beta 1.7.3");
    }

    #[test]
    fn tick_rate_is_20() {
        assert_eq!(TICKS_PER_SECOND, 20);
        assert_eq!(NANOS_PER_TICK, 50_000_000);
    }

    #[test]
    fn parse_server_properties_defaults_and_values() {
        let cfg = ServerConfig::parse_properties("server-ip=127.0.0.1\nserver-port=25566\nlevel-name=test\nmax-players=5\nonline-mode=false\nview-distance=8\nmotd=Hello\n").unwrap();
        assert_eq!(cfg.server_ip, "127.0.0.1");
        assert_eq!(cfg.server_port, 25566);
        assert_eq!(cfg.level_name, "test");
        assert_eq!(cfg.max_players, 5);
        assert_eq!(cfg.online_mode, false);
        assert_eq!(cfg.view_distance, 8);
        assert_eq!(cfg.motd, "Hello");
    }

    #[test]
    fn parse_server_properties_ignores_unknown_and_comments() {
        let cfg = ServerConfig::parse_properties("# comment\nunknown-key=wat\nmotd=Melon\n").unwrap();
        assert_eq!(cfg.motd, "Melon");
        assert_eq!(cfg.server_port, 25565);
    }

    #[test]
    fn tick_clock_advances_fixed_ticks() {
        let mut clock = TickClock::new(20);
        let start = clock.last;
        let ticks = clock.advance(start + Duration::from_millis(120), 10);
        assert_eq!(ticks, 2);
        assert_eq!(clock.tick(), 2);
        let ticks2 = clock.advance(start + Duration::from_millis(120), 10);
        assert_eq!(ticks2, 0);
    }

    #[test]
    fn tick_clock_caps_large_delta() {
        let mut clock = TickClock::new(20);
        let start = clock.last;
        let ticks = clock.advance(start + Duration::from_secs(10), 5);
        assert_eq!(ticks, 5);
        assert_eq!(clock.tick(), 5);
    }

    #[test]
    fn chunk_pos_from_block_uses_euclidean_division() {
        assert_eq!(ChunkPos::from_block(0, 0), ChunkPos::new(0, 0));
        assert_eq!(ChunkPos::from_block(15, -1), ChunkPos::new(0, -1));
        assert_eq!(ChunkPos::from_block(-1, -16), ChunkPos::new(-1, -1));
        assert_eq!(ChunkPos::from_block(-17, 32), ChunkPos::new(-2, 2));
    }

    #[test]
    fn vec3d_add_works() {
        let a = Vec3d::new(1.0, 2.0, 3.0);
        let b = Vec3d::new(-1.5, 0.5, 4.0);
        assert_eq!(a.add(b), Vec3d::new(-0.5, 2.5, 7.0));
    }
}










