//! Sound and music, following Beta's rules for names, volumes, pitch and music timing.
//!
//! [`SoundManager`] holds those rules and talks to an [`AudioBackend`]. The real backend is
//! [`engine::Engine`]; tests use one that records the calls.

pub mod blocks;
pub mod decode;
pub mod engine;
pub mod mixer;
pub mod pool;

use crate::options::Options;
use crate::plug::PlayerView;
use melon_core::java_random::JavaRandom;
use melon_core::math_helper;
use pool::{Entry, SoundPool};
use std::path::Path;

/// Distance at which a sound of volume 1 becomes silent.
const RANGE: f32 = 16.0;
const MUSIC: &str = "BgMusic";
const RECORD: &str = "streaming";

/// A sound source to create.
#[derive(Debug, Clone, PartialEq)]
pub struct Source<'a> {
    /// Sources are addressed by name; a new one replaces an old one with the same name.
    pub name: &'a str,
    pub entry: &'a Entry,
    /// Never dropped to make room for other sounds.
    pub priority: bool,
    /// Decoded while playing instead of all at once.
    pub streaming: bool,
    pub pos: [f32; 3],
    /// Linear falloff to silence at this distance, or `None` for constant volume.
    pub range: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    pub pos: [f32; 3],
    pub look: [f32; 3],
    pub up: [f32; 3],
}

pub trait AudioBackend {
    /// Open the output device. Called once, and only if some volume is above zero.
    fn start(&mut self);
    fn create(&mut self, source: &Source);
    fn set_pitch(&mut self, name: &str, pitch: f32);
    fn set_volume(&mut self, name: &str, volume: f32);
    fn play(&mut self, name: &str);
    fn stop(&mut self, name: &str);
    fn is_playing(&mut self, name: &str) -> bool;
    fn set_listener(&mut self, listener: Listener);
}

/// Seeds for the generators, so tests can match the jar.
#[derive(Debug, Clone, Copy)]
pub struct Seeds {
    pub manager: i64,
    pub sounds: i64,
    pub records: i64,
    pub music: i64,
}

impl Seeds {
    pub fn from_time() -> Self {
        let t = crate::timer::Now::read();
        let base = t.wall_ms.wrapping_mul(1_000_003) ^ t.mono_ns;
        let mix = |n: i64| base.wrapping_add(n.wrapping_mul(0x5DEE_CE66_D1CE));
        Seeds { manager: mix(1), sounds: mix(2), records: mix(3), music: mix(4) }
    }
}

pub struct SoundManager {
    backend: Box<dyn AudioBackend>,
    sounds: SoundPool,
    records: SoundPool,
    music: SoundPool,
    rng: JavaRandom,
    /// Counter for source names; wraps at 256, so at most 256 effects exist at once.
    next_source: i32,
    ticks_to_music: i32,
    started: bool,
    music_volume: f32,
    sound_volume: f32,
}

impl SoundManager {
    pub fn new(backend: Box<dyn AudioBackend>, seeds: Seeds, options: &Options) -> Self {
        let mut rng = JavaRandom::new(seeds.manager);
        let mut manager = SoundManager {
            backend,
            sounds: SoundPool::new(true, seeds.sounds),
            records: SoundPool::new(false, seeds.records),
            music: SoundPool::new(true, seeds.music),
            next_source: 0,
            ticks_to_music: rng.next_i32_bound(12000),
            rng,
            started: false,
            music_volume: options.music,
            sound_volume: options.sound,
        };
        manager.start_if_audible();
        manager
    }

    /// F3+S: forget all files and start over with the same output.
    pub fn reset(&mut self, seeds: Seeds) {
        self.sounds = SoundPool::new(true, seeds.sounds);
        self.records = SoundPool::new(false, seeds.records);
        self.music = SoundPool::new(true, seeds.music);
        self.rng = JavaRandom::new(seeds.manager);
        self.next_source = 0;
        self.ticks_to_music = self.rng.next_i32_bound(12000);
    }

    fn start_if_audible(&mut self) {
        if !self.started && (self.sound_volume != 0.0 || self.music_volume != 0.0) {
            self.backend.start();
            self.started = true;
        }
    }

    /// Volumes changed on the options screen.
    pub fn options_changed(&mut self, options: &Options) {
        self.music_volume = options.music;
        self.sound_volume = options.sound;
        self.start_if_audible();
        if self.started {
            if self.music_volume == 0.0 {
                self.backend.stop(MUSIC);
            } else {
                self.backend.set_volume(MUSIC, self.music_volume);
            }
        }
    }

    /// Register one file by its path inside the resources folder. Unknown folders are ignored.
    pub fn add_resource(&mut self, key: &str, path: &Path) {
        let Some((folder, file)) = key.split_once('/') else { return };
        match folder.to_ascii_lowercase().as_str() {
            "sound" | "newsound" => self.sounds.add(file, path),
            "streaming" => self.records.add(file, path),
            "music" | "newmusic" => self.music.add(file, path),
            _ => false,
        };
    }

    /// Register every file below a resources folder. Returns how many files were usable.
    pub fn add_resources(&mut self, root: &Path) -> usize {
        fn walk(manager: &mut SoundManager, dir: &Path, prefix: &str) {
            let Ok(list) = std::fs::read_dir(dir) else { return };
            let mut entries: Vec<_> = list.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let key = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let path = entry.path();
                if path.is_dir() {
                    walk(manager, &path, &(key + "/"));
                } else {
                    manager.add_resource(&key, &path);
                }
            }
        }
        walk(self, root, "");
        self.sounds.len() + self.records.len() + self.music.len()
    }

    /// Runs every unpaused tick while a world is loaded. There is no music on the main menu.
    pub fn tick_music(&mut self) {
        if !self.started || self.music_volume == 0.0 {
            return;
        }
        if self.backend.is_playing(MUSIC) || self.backend.is_playing(RECORD) {
            return;
        }
        if self.ticks_to_music > 0 {
            self.ticks_to_music -= 1;
            return;
        }
        let Some(entry) = self.music.pick_any() else { return };
        self.ticks_to_music = self.rng.next_i32_bound(12000) + 12000;
        self.backend.create(&Source { name: MUSIC, entry, priority: true, streaming: true, pos: [0.0; 3], range: None });
        self.backend.set_volume(MUSIC, self.music_volume);
        self.backend.play(MUSIC);
    }

    /// Move the ears to the player. Called every frame.
    pub fn update_listener(&mut self, player: Option<&PlayerView>, partial: f32) {
        if !self.started || self.sound_volume == 0.0 {
            return;
        }
        let Some(p) = player else { return };
        let yaw = p.angles.prev_yaw + (p.angles.yaw - p.angles.prev_yaw) * partial;
        let pos = [0, 1, 2].map(|i| (p.prev_pos[i] + (p.pos[i] - p.prev_pos[i]) * partial as f64) as f32);
        let angle = -yaw * 0.017453292 - std::f32::consts::PI;
        let look = [-math_helper::sin(angle), 0.0, -math_helper::cos(angle)];
        self.backend.set_listener(Listener { pos, look, up: [0.0, 1.0, 0.0] });
    }

    /// Start a record, or stop the current one with `None`.
    pub fn play_record(&mut self, name: Option<&str>, pos: [f32; 3], volume: f32) {
        if !self.started || self.sound_volume == 0.0 {
            return;
        }
        if self.backend.is_playing(RECORD) {
            self.backend.stop(RECORD);
        }
        let Some(entry) = name.and_then(|n| self.records.pick(n)) else { return };
        if volume <= 0.0 {
            return;
        }
        if self.backend.is_playing(MUSIC) {
            self.backend.stop(MUSIC);
        }
        self.backend.create(&Source { name: RECORD, entry, priority: true, streaming: true, pos, range: Some(RANGE * 4.0) });
        self.backend.set_volume(RECORD, 0.5 * self.sound_volume);
        self.backend.play(RECORD);
    }

    /// Play a sound at a place in the world. Volumes above 1 only make it carry further.
    pub fn play_at(&mut self, name: &str, pos: [f32; 3], volume: f32, pitch: f32) {
        if !self.started || self.sound_volume == 0.0 {
            return;
        }
        let Some(entry) = self.sounds.pick(name) else { return };
        if volume <= 0.0 {
            return;
        }
        self.next_source = (self.next_source + 1) % 256;
        let source = format!("sound_{}", self.next_source);
        let loud = volume > 1.0;
        let range = if loud { RANGE * volume } else { RANGE };
        self.backend.create(&Source { name: &source, entry, priority: loud, streaming: false, pos, range: Some(range) });
        self.backend.set_pitch(&source, pitch);
        self.backend.set_volume(&source, volume.min(1.0) * self.sound_volume);
        self.backend.play(&source);
    }

    /// World sounds are dropped when the player is out of range at the moment they start.
    pub fn play_in_world(&mut self, name: &str, pos: [f64; 3], volume: f32, pitch: f32, ears: [f64; 3]) {
        let range = if volume > 1.0 { RANGE * volume } else { RANGE };
        let distance_squared: f64 = (0..3).map(|i| (ears[i] - pos[i]) * (ears[i] - pos[i])).sum();
        if distance_squared < (range * range) as f64 {
            self.play_at(name, pos.map(|v| v as f32), volume, pitch);
        }
    }

    /// The sound of a numbered world effect. See [`blocks::effect`] for `rng` and `coin`.
    pub fn play_effect(&mut self, id: i32, at: [i32; 3], data: i32, rng: &mut JavaRandom, coin: f64, ears: [f64; 3]) {
        let Some(cue) = blocks::effect(id, at[0], at[1], at[2], data, rng, coin) else { return };
        if id == 2001 {
            // Block breaks skip the distance check.
            self.play_at(cue.name, cue.pos.map(|v| v as f32), cue.volume, cue.pitch);
        } else {
            self.play_in_world(cue.name, cue.pos, cue.volume, cue.pitch, ears);
        }
    }

    /// Interface sounds: buttons, portals. These are a quarter as loud as their nominal volume.
    pub fn play_interface(&mut self, name: &str, volume: f32, pitch: f32) {
        if !self.started || self.sound_volume == 0.0 {
            return;
        }
        let Some(entry) = self.sounds.pick(name) else { return };
        self.next_source = (self.next_source + 1) % 256;
        let source = format!("sound_{}", self.next_source);
        self.backend.create(&Source { name: &source, entry, priority: false, streaming: false, pos: [0.0; 3], range: None });
        self.backend.set_pitch(&source, pitch);
        self.backend.set_volume(&source, volume.min(1.0) * 0.25 * self.sound_volume);
        self.backend.play(&source);
    }
}
