//! Statistics files, `stats/stats_<user>_unsent.dat`: JSON with an MD5 checksum over the values
//! and each statistic's GUID.
//!
//! GUIDs come from the jar's `achievement/map.txt`. Callers pass a lookup from stat id to GUID that
//! returns `None` for an id that is no statistic, and "null" for a statistic without a GUID.

use crate::stats::Stats;
use crate::{MelonError, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// The game always signs with this in place of a session id.
const SESSION: &str = "local";

/// Statistic id and value.
pub type StatList = Vec<(i32, i32)>;

/// Reads `id,guid` lines, the format of `achievement/map.txt`.
pub fn parse_guid_map(text: &str) -> std::collections::HashMap<i32, String> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(',');
            Some((parts.next()?.parse().ok()?, parts.next()?.to_string()))
        })
        .collect()
}

pub fn render_stats(user: &str, stats: &[(i32, i32)], guid: impl Fn(i32) -> Option<String>) -> String {
    let entries: Vec<String> = stats.iter().map(|(id, value)| format!("\r\n    {{\"{id}\":{value}}}")).collect();
    format!(
        "{{\r\n  \"user\":{{\r\n    \"name\":\"{user}\",\r\n    \"sessionid\":\"{SESSION}\"\r\n  }},\r\n  \"stats-change\":[{}\r\n  ],\r\n  \"checksum\":\"{}\"\r\n}}",
        entries.join(","),
        checksum(stats, guid),
    )
}

/// `None` when the checksum is wrong: the game throws such a file away. Unknown ids are skipped.
pub fn parse_stats(text: &str, guid: impl Fn(i32) -> Option<String>) -> Result<Option<StatList>> {
    let root = json::parse(text)?;
    let bad = || MelonError::Parse("statistics file has an unexpected shape".into());
    let mut read = StatList::new();
    for change in root.get("stats-change").and_then(json::Value::array).ok_or_else(bad)? {
        let (id, value) = change.object().and_then(|o| o.first()).ok_or_else(bad)?;
        let id: i32 = id.parse().map_err(|_| bad())?;
        let value: i32 = value.number().and_then(|n| n.parse().ok()).ok_or_else(bad)?;
        if guid(id).is_some() { read.push((id, value)); }
    }
    let stored = root.get("checksum").and_then(json::Value::string).ok_or_else(bad)?;
    if stored != checksum(&read, guid) { return Ok(None); }
    // A repeated id counts in the checksum each time, but the last value wins.
    let mut stats = StatList::new();
    for (id, value) in read {
        match stats.iter_mut().find(|(known, _)| *known == id) {
            Some(entry) => entry.1 = value,
            None => stats.push((id, value)),
        }
    }
    Ok(Some(stats))
}

fn checksum(stats: &[(i32, i32)], guid: impl Fn(i32) -> Option<String>) -> String {
    let mut signed = String::from(SESSION);
    for (id, value) in stats { signed.push_str(&format!("{},{value},", guid(*id).as_deref().unwrap_or("null"))); }
    let hex: String = md5(signed.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    // Printed as a number, so leading zeros vanish.
    let hex = hex.trim_start_matches('0');
    if hex.is_empty() { "0".into() } else { hex.into() }
}

/// A file that cannot be moved stays where it is, as in the game. New statistics can still be saved.
fn rename(from: &Path, to: &Path) {
    if let Err(e) = fs::rename(from, to) { crate::log_warn!("stats", "{} stays where it is: {e}", from.display()); }
}

/// The statistics files of one user.
pub struct StatsStorage {
    dir: PathBuf,
    user: String,
}

impl StatsStorage {
    /// `game_dir` holds the `stats` folder. File names use the lower-case user name; files made
    /// under the original spelling are renamed.
    pub fn open(game_dir: &Path, user: &str) -> Result<Self> {
        let dir = game_dir.join("stats");
        fs::create_dir_all(&dir)?;
        // Files from versions that kept them beside `stats/`.
        for entry in fs::read_dir(game_dir)? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if name.starts_with("stats_") && name.ends_with(".dat") && !dir.join(name).exists() { rename(&path, &dir.join(name)); }
        }
        let storage = Self { dir, user: user.to_string() };
        let lower = user.to_lowercase();
        if lower != user {
            for suffix in ["_unsent.dat", ".dat", "_unsent.old", ".old", "_unsent.tmp", ".tmp"] {
                let (from, to) = (storage.dir.join(format!("stats_{user}{suffix}")), storage.file(suffix));
                if from.is_file() && !to.exists() { rename(&from, &to); }
            }
        }
        Ok(storage)
    }

    fn file(&self, suffix: &str) -> PathBuf { self.dir.join(format!("stats_{}{suffix}", self.user.to_lowercase())) }

    /// The saved statistics. A damaged file gives none, as in the game, which never falls back to
    /// the .old or .tmp file here.
    pub fn load(&self, guid: impl Fn(i32) -> Option<String>) -> Option<StatList> { self.read("_unsent.dat", guid) }

    /// `stats_<user>.dat`, meant for statistics confirmed by a server that never went live. When it
    /// exists the game shows its values added to those of `load`. The game never writes it.
    pub fn load_synced(&self, guid: impl Fn(i32) -> Option<String>) -> Option<StatList> { self.read(".dat", guid) }

    /// Everything the game knows at its start.
    pub fn load_all(&self, guid: impl Fn(i32) -> Option<String>) -> Stats {
        let mut stats = Stats::from_saved(self.load(&guid).unwrap_or_default());
        stats.add_synced(self.load_synced(&guid).unwrap_or_default());
        stats.changed = false;
        stats
    }

    fn read(&self, suffix: &str, guid: impl Fn(i32) -> Option<String>) -> Option<StatList> {
        let text = fs::read(self.file(suffix)).ok()?;
        match parse_stats(&String::from_utf8_lossy(&text).replace(['\r', '\n'], ""), guid) {
            Ok(Some(stats)) => return Some(stats),
            Ok(None) => crate::log_warn!("stats", "CHECKSUM MISMATCH"),
            Err(e) => crate::log_warn!("stats", "{e}"),
        }
        None
    }

    /// Writes through the .tmp file and keeps the previous file as .old.
    pub fn save(&self, stats: &[(i32, i32)], guid: impl Fn(i32) -> Option<String>) -> Result<()> {
        let [current, temp, old] = ["_unsent.dat", "_unsent.tmp", "_unsent.old"].map(|s| self.file(s));
        fs::write(&temp, render_stats(&self.user, stats, guid))?;
        // Copied, not renamed as in the game, so that the statistics are never without their file.
        if current.exists() { fs::copy(&current, &old)?; }
        fs::rename(&temp, &current)?;
        Ok(())
    }
}

/// Just enough JSON for these files. Numbers stay text.
mod json {
    use crate::{MelonError, Result};

    pub enum Value {
        Object(Vec<(String, Value)>),
        Array(Vec<Value>),
        String(String),
        Number(String),
        Word,
    }

    impl Value {
        pub fn object(&self) -> Option<&Vec<(String, Value)>> { if let Value::Object(v) = self { Some(v) } else { None } }
        pub fn array(&self) -> Option<&Vec<Value>> { if let Value::Array(v) = self { Some(v) } else { None } }
        pub fn string(&self) -> Option<&str> { if let Value::String(v) = self { Some(v) } else { None } }
        pub fn number(&self) -> Option<&str> { if let Value::Number(v) = self { Some(v) } else { None } }
        pub fn get(&self, key: &str) -> Option<&Value> { self.object()?.iter().find(|(k, _)| k == key).map(|(_, v)| v) }
    }

    pub fn parse(text: &str) -> Result<Value> {
        let mut p = Parser { chars: text.chars().collect(), at: 0 };
        let value = p.value(0)?;
        p.space();
        if p.at == p.chars.len() { Ok(value) } else { p.fail() }
    }

    struct Parser {
        chars: Vec<char>,
        at: usize,
    }

    impl Parser {
        fn fail<T>(&self) -> Result<T> { Err(MelonError::Parse(format!("bad JSON at character {}", self.at))) }
        fn peek(&self) -> Option<char> { self.chars.get(self.at).copied() }
        fn space(&mut self) {
            while self.peek().is_some_and(|c| c.is_ascii_whitespace()) { self.at += 1; }
        }
        fn eat(&mut self, c: char) -> bool {
            self.space();
            let found = self.peek() == Some(c);
            self.at += found as usize;
            found
        }
        fn expect(&mut self, c: char) -> Result<()> { if self.eat(c) { Ok(()) } else { self.fail() } }

        fn value(&mut self, depth: usize) -> Result<Value> {
            if depth > 64 { return self.fail(); }
            self.space();
            match self.peek() {
                Some('{') => {
                    self.at += 1;
                    let mut entries = Vec::new();
                    if self.eat('}') { return Ok(Value::Object(entries)); }
                    loop {
                        self.space();
                        let key = self.string()?;
                        self.expect(':')?;
                        entries.push((key, self.value(depth + 1)?));
                        if !self.eat(',') { break; }
                    }
                    self.expect('}')?;
                    Ok(Value::Object(entries))
                }
                Some('[') => {
                    self.at += 1;
                    let mut items = Vec::new();
                    if self.eat(']') { return Ok(Value::Array(items)); }
                    loop {
                        items.push(self.value(depth + 1)?);
                        if !self.eat(',') { break; }
                    }
                    self.expect(']')?;
                    Ok(Value::Array(items))
                }
                Some('"') => self.string().map(Value::String),
                Some(c) if c == '-' || c.is_ascii_digit() => {
                    let start = self.at;
                    while self.peek().is_some_and(|c| c.is_ascii_digit() || "+-.eE".contains(c)) { self.at += 1; }
                    Ok(Value::Number(self.chars[start..self.at].iter().collect()))
                }
                _ => {
                    for word in ["true", "false", "null"] {
                        if self.chars[self.at..].iter().take(word.len()).copied().eq(word.chars()) {
                            self.at += word.len();
                            return Ok(Value::Word);
                        }
                    }
                    self.fail()
                }
            }
        }

        fn string(&mut self) -> Result<String> {
            if self.peek() != Some('"') { return self.fail(); }
            self.at += 1;
            let mut out = String::new();
            loop {
                let Some(c) = self.peek() else { return self.fail() };
                self.at += 1;
                match c {
                    '"' => return Ok(out),
                    '\\' => {
                        let Some(escape) = self.peek() else { return self.fail() };
                        self.at += 1;
                        out.push(match escape {
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            'b' => '\u{8}',
                            'f' => '\u{c}',
                            'u' => {
                                let hex: String = self.chars[self.at..].iter().take(4).collect();
                                let Ok(code) = u32::from_str_radix(&hex, 16) else { return self.fail() };
                                self.at += hex.chars().count();
                                char::from_u32(code).unwrap_or('\u{FFFD}')
                            }
                            other => other,
                        });
                    }
                    c => out.push(c),
                }
            }
        }
    }
}

pub fn md5(input: &[u8]) -> [u8; 16] {
    const SHIFTS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut message = input.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 { message.push(0); }
    message.extend_from_slice(&(input.len() as u64 * 8).to_le_bytes());

    let mut state = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    for block in message.chunks_exact(64) {
        let words: Vec<u32> = block.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (mix, word) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let constant = (((i + 1) as f64).sin().abs() * 4294967296.0) as u32;
            let sum = a.wrapping_add(mix).wrapping_add(constant).wrapping_add(words[word]);
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i / 16][i % 4]));
        }
        for (total, value) in state.iter_mut().zip([a, b, c, d]) { *total = total.wrapping_add(value); }
    }
    let mut out = [0; 16];
    for (bytes, word) in out.chunks_exact_mut(4).zip(state) { bytes.copy_from_slice(&word.to_le_bytes()); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_reference_values() {
        let hex = |s: &str| md5(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex("message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(hex(&"1234567890".repeat(8)), "57edf4a22be3c955ac49da2e2107b67a");
    }

    #[test]
    fn stats_round_trip_and_tampering() {
        let guid = |id: i32| (id != 9).then(|| format!("guid{id}"));
        let text = render_stats("someone", &[(1000, 5), (2000, -1)], guid);
        assert_eq!(parse_stats(&text, guid).unwrap(), Some(vec![(1000, 5), (2000, -1)]));
        assert_eq!(parse_stats(&text.replace(":5}", ":6}"), guid).unwrap(), None);
        assert!(parse_stats("{", guid).is_err());
        assert_eq!(parse_stats(&render_stats("x", &[], guid), guid).unwrap(), Some(vec![]));
    }

    #[test]
    fn files_rotate_move_and_take_the_lower_case_name() {
        let game = std::env::temp_dir().join(format!("melon_stats_{}", std::process::id()));
        let _ = fs::remove_dir_all(&game);
        fs::create_dir_all(&game).unwrap();
        let guid = |id: i32| Some(format!("g{id}"));
        fs::write(game.join("stats_Bob_unsent.dat"), render_stats("Bob", &[(1, 2)], guid)).unwrap();
        let storage = StatsStorage::open(&game, "Bob").unwrap();
        assert_eq!(storage.load(guid), Some(vec![(1, 2)]));
        storage.save(&[(1, 3)], guid).unwrap();
        storage.save(&[(1, 4)], guid).unwrap();
        assert_eq!(storage.load(guid), Some(vec![(1, 4)]));
        assert_eq!(storage.read("_unsent.old", guid), Some(vec![(1, 3)]));
        assert_eq!(storage.load_synced(guid), None);
        let mut names: Vec<_> = fs::read_dir(game.join("stats")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["stats_bob_unsent.dat", "stats_bob_unsent.old"]);
        fs::remove_dir_all(&game).unwrap();
    }

    /// Windows does not move a file that a program holds open.
    #[cfg(windows)]
    #[test]
    fn an_old_file_that_cannot_be_moved_does_not_stop_the_new_one() {
        use std::os::windows::fs::OpenOptionsExt;
        let game = std::env::temp_dir().join(format!("melon_stats_held_{}", std::process::id()));
        let _ = fs::remove_dir_all(&game);
        fs::create_dir_all(&game).unwrap();
        let guid = |id: i32| Some(format!("g{id}"));
        let old = game.join("stats_bob_unsent.dat");
        fs::write(&old, "old").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
        let storage = StatsStorage::open(&game, "bob").unwrap();
        storage.save(&[(1, 3)], guid).unwrap();
        assert_eq!(storage.load(guid), Some(vec![(1, 3)]));
        drop(held);
        assert_eq!(fs::read(&old).unwrap(), b"old");
        fs::remove_dir_all(&game).unwrap();
    }
}
