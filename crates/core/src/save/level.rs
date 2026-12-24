//! level.dat, session.lock, player files, and per-dimension chunk storage of one world folder.

use super::chunk::{ChunkRecord, LoadedChunk};
use super::entity::PlayerRecord;
use crate::nbt::{self, Compound, NamedTag};
use crate::region::RegionCache;
use crate::{MelonError, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `version` of a world stored in region files. 0 means the older one-file-per-chunk format.
pub const MCREGION_VERSION: i32 = 19132;

pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Everything in level.dat's `Data` tag.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelRecord {
    pub seed: i64,
    pub spawn: [i32; 3],
    pub time: i64,
    /// Unix milliseconds. Set by every save.
    pub last_played: i64,
    pub size_on_disk: i64,
    pub name: String,
    pub version: i32,
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
    /// The single player's tag, kept whole. Read it with `PlayerRecord::from_nbt`.
    pub player: Option<Compound>,
}

impl LevelRecord {
    pub fn new(seed: i64, name: impl Into<String>) -> Self { Self { seed, name: name.into(), ..Self::default() } }

    /// Dimension the player was saved in. The world opens there: -1 is the Nether, all else is not.
    pub fn dimension(&self) -> Result<i32> { self.player.as_ref().map_or(Ok(0), |p| p.int("Dimension")) }

    /// Reads the root of level.dat. Without a `Data` tag every field is zero, as in the game.
    pub fn from_nbt(root: &Compound) -> Result<Self> {
        let Some(c) = root.compound("Data")? else { return Ok(Self::default()) };
        let level = Self {
            seed: c.long("RandomSeed")?,
            spawn: [c.int("SpawnX")?, c.int("SpawnY")?, c.int("SpawnZ")?],
            time: c.long("Time")?,
            last_played: c.long("LastPlayed")?,
            size_on_disk: c.long("SizeOnDisk")?,
            name: c.string("LevelName")?.to_string(),
            version: c.int("version")?,
            raining: c.bool("raining")?,
            rain_time: c.int("rainTime")?,
            thundering: c.bool("thundering")?,
            thunder_time: c.int("thunderTime")?,
            player: c.compound("Player")?.cloned(),
        };
        level.dimension()?;
        Ok(level)
    }

    pub fn to_nbt(&self) -> Compound {
        let mut c = Compound::new();
        c.put("RandomSeed", self.seed);
        c.put("SpawnX", self.spawn[0]);
        c.put("SpawnY", self.spawn[1]);
        c.put("SpawnZ", self.spawn[2]);
        c.put("Time", self.time);
        c.put("SizeOnDisk", self.size_on_disk);
        c.put("LastPlayed", self.last_played);
        c.put("LevelName", self.name.as_str());
        c.put("version", self.version);
        c.put("rainTime", self.rain_time);
        c.put("raining", self.raining);
        c.put("thunderTime", self.thunder_time);
        c.put("thundering", self.thundering);
        if let Some(player) = &self.player { c.put("Player", player.clone()); }
        let mut root = Compound::new();
        root.put("Data", c);
        root
    }

    /// Reads level.dat, or level.dat_old when that is missing or damaged. `None` when neither works.
    pub fn read(world_dir: &Path) -> Option<Self> {
        ["level.dat", "level.dat_old"].iter().find_map(|file| {
            let root = nbt::read_gzip(&fs::read(world_dir.join(file)).ok()?).and_then(NamedTag::into_compound);
            match root.and_then(|root| Self::from_nbt(&root)) {
                Ok(level) => Some(level),
                Err(e) => {
                    crate::log_warn!("save", "{}: {e}", world_dir.join(file).display());
                    None
                }
            }
        })
    }

    /// Writes through level.dat_new and keeps the previous file as level.dat_old.
    pub fn write(&self, world_dir: &Path) -> Result<()> {
        let [new, old, current] = ["level.dat_new", "level.dat_old", "level.dat"].map(|f| world_dir.join(f));
        // Not forced to the disk: this runs every two seconds and would hold up the game for 5 to 25 ms. When a
        // power failure leaves a damaged level.dat, `read` takes the old one.
        fs::write(&new, nbt::write_gzip(&NamedTag::root(self.to_nbt()))?)?;
        if current.exists() { fs::rename(&current, &old)?; }
        fs::rename(&new, &current)?;
        Ok(())
    }
}

/// One open world folder.
pub struct WorldStorage {
    dir: PathBuf,
    lock_stamp: i64,
    regions: RegionCache,
}

impl WorldStorage {
    /// Creates the folder when needed and takes the session lock from whoever held it.
    /// `with_players` also creates `players/`, for a server.
    pub fn open(saves_dir: &Path, folder: &str, with_players: bool) -> Result<Self> {
        let dir = saves_dir.join(folder);
        fs::create_dir_all(dir.join("data"))?;
        if with_players { fs::create_dir_all(dir.join("players"))?; }
        let lock_stamp = now_millis();
        fs::write(dir.join("session.lock"), lock_stamp.to_be_bytes())?;
        Ok(Self { dir, lock_stamp, regions: RegionCache::new() })
    }

    pub fn dir(&self) -> &Path { &self.dir }

    /// Fails when another program has opened the world since. Every save checks this first.
    pub fn check_session_lock(&self) -> Result<()> {
        let bytes = fs::read(self.dir.join("session.lock"))
            .map_err(|_| MelonError::SessionLost("Failed to check session lock, aborting".into()))?;
        if bytes.get(..8) != Some(&self.lock_stamp.to_be_bytes()[..]) {
            return Err(MelonError::SessionLost("The save is being accessed from another location, aborting".into()));
        }
        Ok(())
    }

    pub fn load_level(&self) -> Option<LevelRecord> { LevelRecord::read(&self.dir) }

    /// Stamps `last_played` and `version`, puts `player` in the level, and writes level.dat.
    /// Without a player the `Player` tag goes away, as when the game saves an empty world.
    pub fn save_level(&self, level: &mut LevelRecord, player: Option<&PlayerRecord>) -> Result<()> {
        self.check_session_lock()?;
        level.last_played = now_millis();
        level.version = MCREGION_VERSION;
        level.player = player.map(PlayerRecord::to_nbt);
        level.write(&self.dir)
    }

    /// Folder of a dimension: `DIM-1` for the Nether, the world folder for all others.
    pub fn dimension_dir(&self, dimension: i32) -> PathBuf {
        if dimension == -1 { self.dir.join("DIM-1") } else { self.dir.clone() }
    }

    /// `None` when the chunk was never saved, or its data is unusable: generate it then.
    pub fn load_chunk(&mut self, dimension: i32, x: i32, z: i32) -> Result<Option<LoadedChunk>> {
        let dir = self.dimension_dir(dimension);
        match self.regions.read(&dir, x, z)? {
            Some(data) => LoadedChunk::from_bytes(data, x, z),
            None => Ok(None),
        }
    }

    /// Saves a chunk and adds the file growth to the level's `SizeOnDisk`.
    pub fn save_chunk(&mut self, dimension: i32, chunk: &ChunkRecord, level: &mut LevelRecord) -> Result<()> {
        self.check_session_lock()?;
        self.save_packed(dimension, (chunk.x, chunk.z), &chunk.pack()?, level)
    }

    /// Saves a chunk that [`ChunkRecord::pack`] has made ready.
    pub fn save_packed(&mut self, dimension: i32, (x, z): (i32, i32), zlib: &[u8], level: &mut LevelRecord) -> Result<()> {
        self.check_session_lock()?;
        let dir = self.dimension_dir(dimension);
        let region = self.regions.region(&dir, x, z)?;
        region.write_packed(x & 31, z & 31, zlib)?;
        level.size_on_disk += region.take_growth() as i64;
        Ok(())
    }

    /// Closes the region files.
    pub fn close(&mut self) { self.regions.close_all(); }

    /// `data/<name>.dat`: map data and `idcounts`.
    pub fn data_file(&self, name: &str) -> PathBuf { data_file(&self.dir, name) }

    // Multiplayer servers keep one gzipped player tag per name.

    pub fn load_player(&self, name: &str) -> Result<Option<Compound>> {
        let path = self.player_file(name)?;
        if !path.exists() { return Ok(None); }
        nbt::read_gzip(&fs::read(path)?)?.into_compound().map(Some)
    }

    pub fn save_player(&self, name: &str, player: &PlayerRecord) -> Result<()> {
        let path = self.player_file(name)?;
        fs::create_dir_all(self.dir.join("players"))?;
        crate::disk::replace_file(&path, &nbt::write_gzip(&NamedTag::root(player.to_nbt()))?)?;
        Ok(())
    }

    /// Move the file of a player who cannot be read out of the way. Returns its new place.
    pub fn set_aside_player(&self, name: &str) -> Result<PathBuf> {
        let path = self.player_file(name)?;
        let mut number = 1;
        let aside = loop {
            let aside = path.with_extension(format!("dat_broken{number}"));
            if !aside.exists() { break aside; }
            number += 1;
        };
        fs::rename(path, &aside)?;
        Ok(aside)
    }

    /// Names reach here from the network, so anything that could leave the folder is refused.
    fn player_file(&self, name: &str) -> Result<PathBuf> {
        if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || name.starts_with('.') {
            return Err(MelonError::Message(format!("bad player name {name:?}")));
        }
        Ok(self.dir.join("players").join(format!("{name}.dat")))
    }
}

pub(super) fn data_file(world_dir: &Path, name: &str) -> PathBuf { world_dir.join("data").join(format!("{name}.dat")) }
