//! The `saves` folder: listing, creating, renaming, deleting, and converting old worlds.

use super::level::{LevelRecord, WorldStorage, MCREGION_VERSION};
use crate::nbt::{self, java_string_hash, NamedTag, NbtTag};
use crate::region::{region_path, RegionFile};
use crate::Result;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct WorldSummary {
    pub folder: String,
    /// `LevelName`, or the folder name when that is empty.
    pub name: String,
    /// `LevelName` as it is stored, empty when there is none.
    pub level_name: String,
    pub last_played: i64,
    pub size_on_disk: i64,
    /// The world screen marks these "(must be converted)".
    pub needs_conversion: bool,
}

/// Every folder with a readable level.dat, the last played first.
pub fn list_worlds(saves_dir: &Path) -> Result<Vec<WorldSummary>> {
    let mut worlds = Vec::new();
    for entry in fs::read_dir(saves_dir)? {
        let path = entry?.path();
        if !path.is_dir() { continue; }
        // Names that are not Unicode cannot be shown or opened by name.
        let Some(folder) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Some(level) = LevelRecord::read(&path) else { continue };
        worlds.push(WorldSummary {
            folder: folder.to_string(),
            name: if level.name.is_empty() { folder.to_string() } else { level.name.clone() },
            level_name: level.name,
            last_played: level.last_played,
            size_on_disk: level.size_on_disk,
            needs_conversion: level.version != MCREGION_VERSION,
        });
    }
    worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.folder.encode_utf16().cmp(b.folder.encode_utf16())));
    Ok(worlds)
}

/// Characters the game does not allow in a world folder name.
const FORBIDDEN: [char; 15] = ['/', '\n', '\r', '\t', '\0', '\u{c}', '`', '?', '*', '\\', '<', '>', '|', '"', ':'];

/// Folder for a new world: the trimmed name with forbidden characters as `_`, "World" when empty,
/// and `-` appended until no loadable world has that name.
pub fn folder_for_name(saves_dir: &Path, display_name: &str) -> String {
    free_folder(display_name, |folder| LevelRecord::read(&saves_dir.join(folder)).is_some())
}

/// The same with another way to tell whether a folder holds a world. A list of folder names is no good way: the
/// disk may take `world` or `World.` for `World`.
pub fn free_folder(display_name: &str, is_world: impl Fn(&str) -> bool) -> String {
    let trimmed = java_trim(display_name);
    let mut folder = if trimmed.is_empty() { "World".to_string() } else { trimmed.replace(FORBIDDEN, "_") };
    while is_world(&folder) { folder.push('-'); }
    folder
}

/// `String.trim`: cuts every character up to and including the space, control characters too.
fn java_trim(s: &str) -> &str { s.trim_matches(|c| c <= ' ') }

/// The seed box: a number is used as it is, other text by its Java hash. An empty box or a zero
/// gives `random_seed`.
pub fn parse_seed(text: &str, random_seed: i64) -> i64 {
    if text.is_empty() { return random_seed; }
    let digits: String = text.chars().map(ascii_digit).collect();
    match digits.parse::<i64>() {
        Ok(0) => random_seed,
        Ok(seed) => seed,
        Err(_) => java_string_hash(text) as i64,
    }
}

/// The zeros of all other digit sets below U+10000. Java reads numbers written in any of them.
const DIGIT_ZEROS: [u32; 36] = [
    0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6,
    0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0,
    0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
];

fn ascii_digit(c: char) -> char {
    let value = DIGIT_ZEROS.iter().map(|zero| (c as u32).wrapping_sub(*zero)).find(|v| *v < 10);
    value.and_then(|v| char::from_digit(v, 10)).unwrap_or(c)
}

/// Opens a folder and its level, new or existing. The boolean is true for a new world: the caller
/// must then find a spawn point. The level takes the given display name, as in the game.
pub fn open_world(saves_dir: &Path, folder: &str, display_name: &str, seed: i64) -> Result<(WorldStorage, LevelRecord, bool)> {
    if is_old_format(saves_dir, folder) { convert_world(saves_dir, folder, |_| {})?; }
    let storage = WorldStorage::open(saves_dir, folder, false)?;
    Ok(match storage.load_level() {
        Some(mut level) => {
            level.name = display_name.to_string();
            (storage, level, false)
        }
        None => (storage, LevelRecord::new(seed, display_name), true),
    })
}

/// Changes `LevelName` only. The folder keeps its name, and all other tags stay.
pub fn rename_world(saves_dir: &Path, folder: &str, new_name: &str) -> Result<()> {
    let path = saves_dir.join(folder).join("level.dat");
    if !path.exists() { return Ok(()); }
    let mut root = nbt::read_gzip(&fs::read(&path)?)?.into_compound()?;
    let mut data = root.compound("Data")?.cloned().unwrap_or_default();
    data.put("LevelName", java_trim(new_name));
    // The game changes a detached copy when `Data` is missing, so nothing is stored then.
    if root.contains_key("Data") { root.insert("Data".into(), NbtTag::Compound(data)); }
    fs::write(&path, nbt::write_gzip(&NamedTag::root(root))?)?;
    Ok(())
}

/// Deletes a world folder for good. Close its `WorldStorage` first.
pub fn delete_world(saves_dir: &Path, folder: &str) -> Result<()> {
    // Only a direct child of the saves folder may go.
    let mut parts = Path::new(folder).components();
    if !matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(_)), None)) {
        return Err(crate::MelonError::Message(format!("bad world folder {folder:?}")));
    }
    let dir = saves_dir.join(folder);
    if dir.exists() { fs::remove_dir_all(dir)?; }
    Ok(())
}

// ---- the format before region files ----

/// True when the world must be converted before it opens. (The world list also marks worlds with
/// any other unknown version, but the game opens those as they are.)
pub fn is_old_format(saves_dir: &Path, folder: &str) -> bool {
    LevelRecord::read(&saves_dir.join(folder)).is_some_and(|level| level.version == 0)
}

/// Where the old format keeps a chunk: `<x & 63>/<z & 63>/c.<x>.<z>.dat`, all in base 36.
pub fn old_chunk_path(dimension_dir: &Path, x: i32, z: i32) -> PathBuf {
    dimension_dir.join(to_base36(x & 63)).join(to_base36(z & 63)).join(format!("c.{}.{}.dat", to_base36(x), to_base36(z)))
}

struct OldChunk {
    path: PathBuf,
    x: i32,
    z: i32,
}

/// Moves every old chunk file into region files, marks the world converted, then deletes the old
/// folders. `progress` gets percentages. A chunk that cannot be read is dropped, and a chunk the
/// region file already has is not replaced.
pub fn convert_world(saves_dir: &Path, folder: &str, mut progress: impl FnMut(i32)) -> Result<()> {
    progress(0);
    let world = saves_dir.join(folder);
    let nether = world.join("DIM-1");
    let (mut chunks, mut folders) = (Vec::new(), Vec::new());
    scan_old_chunks(&world, &mut chunks, &mut folders)?;
    let (mut nether_chunks, mut nether_folders) = (Vec::new(), Vec::new());
    if nether.exists() { scan_old_chunks(&nether, &mut nether_chunks, &mut nether_folders)?; }

    let total = chunks.len() + nether_chunks.len() + folders.len() + nether_folders.len();
    let mut done = 0;
    let mut step = || {
        done += 1;
        progress((100.0 * done as f64 / total as f64 + 0.5).floor() as i32);
    };
    for (dir, list) in [(&world, &mut chunks), (&nether, &mut nether_chunks)] {
        list.sort_by_key(|c| (c.x >> 5, c.z >> 5));
        let mut open: Option<(PathBuf, RegionFile)> = None;
        for chunk in list.iter() {
            let path = region_path(dir, chunk.x, chunk.z);
            if open.as_ref().is_none_or(|(p, _)| *p != path) {
                let region = RegionFile::open(&path)?;
                open = Some((path, region));
            }
            let (_, region) = open.as_mut().expect("opened above");
            if !region.has_chunk(chunk.x & 31, chunk.z & 31) {
                match fs::read(&chunk.path).map_err(Into::into).and_then(|gz| nbt::gunzip(&gz)) {
                    Ok(data) => {
                        region.write_chunk(chunk.x & 31, chunk.z & 31, &data)?;
                    }
                    Err(e) => crate::log_warn!("save", "{}: {e}", chunk.path.display()),
                }
            }
            step();
        }
    }

    // The new version number goes in before the old files go away.
    let storage = WorldStorage::open(saves_dir, folder, false)?;
    if let Some(mut level) = storage.load_level() {
        level.version = MCREGION_VERSION;
        level.last_played = super::level::now_millis();
        level.write(storage.dir())?;
    }
    for dir in folders.iter().chain(&nether_folders) {
        if let Err(e) = fs::remove_dir_all(dir) { crate::log_warn!("save", "{}: {e}", dir.display()); }
        step();
    }
    Ok(())
}

fn scan_old_chunks(dimension_dir: &Path, chunks: &mut Vec<OldChunk>, folders: &mut Vec<PathBuf>) -> Result<()> {
    for outer in chunk_folders(dimension_dir)? {
        for inner in chunk_folders(&outer)? {
            for entry in fs::read_dir(&inner)? {
                let path = entry?.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if let Some((x, z)) = parse_old_chunk_name(name) { chunks.push(OldChunk { path, x, z }); }
            }
        }
        folders.push(outer);
    }
    Ok(())
}

/// Subfolders named with one or two base-36 digits.
fn chunk_folders(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if (1..=2).contains(&name.len()) && name.bytes().all(is_base36) && path.is_dir() { found.push(path); }
    }
    found.sort();
    Ok(found)
}

fn parse_old_chunk_name(name: &str) -> Option<(i32, i32)> {
    let (x, z) = name.strip_prefix("c.")?.strip_suffix(".dat")?.split_once('.')?;
    let number = |s: &str| {
        let digits = s.strip_prefix('-').unwrap_or(s);
        if digits.is_empty() || !digits.bytes().all(is_base36) { return None; }
        i32::from_str_radix(s, 36).ok()
    };
    Some((number(x)?, number(z)?))
}

fn is_base36(b: u8) -> bool { b.is_ascii_digit() || b.is_ascii_lowercase() }

fn to_base36(n: i32) -> String {
    let mut rest = n.unsigned_abs();
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit(rest % 36, 36).expect("below 36"));
        rest /= 36;
        if rest == 0 { break; }
    }
    if n < 0 { digits.push('-'); }
    digits.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds() {
        assert_eq!(parse_seed("", 7), 7);
        assert_eq!(parse_seed("0", 7), 7);
        assert_eq!(parse_seed("-42", 7), -42);
        assert_eq!(parse_seed("+42", 7), 42);
        assert_eq!(parse_seed(" 42", 7), java_string_hash(" 42") as i64);
        assert_eq!(parse_seed("9223372036854775808", 7), java_string_hash("9223372036854775808") as i64);
        assert_eq!(parse_seed("\u{661}\u{662}", 7), 12);
        assert_eq!(parse_seed("gargamel", 7), "gargamel".bytes().fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(b as i32)) as i64);
    }

    #[test]
    fn old_chunk_names() {
        assert_eq!(old_chunk_path(Path::new("w"), -1, 37), Path::new("w").join("1r").join("11").join("c.-1.11.dat"));
        assert_eq!(parse_old_chunk_name("c.-1.11.dat"), Some((-1, 37)));
        for bad in ["c.1.dat", "c.A.1.dat", "c.+1.1.dat", "c.1.2.3.dat", "c.zzzzzzz.1.dat", "c.-.1.dat"] {
            assert_eq!(parse_old_chunk_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn deleting_outside_the_saves_folder_is_refused() {
        for bad in ["", ".", "..", "../x", "a/b"] { assert!(delete_world(Path::new("saves"), bad).is_err(), "{bad}"); }
        // Elsewhere this is an ordinary name for a folder inside `saves`.
        #[cfg(windows)]
        assert!(delete_world(Path::new("saves"), "C:\\").is_err());
    }
}
