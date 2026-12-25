//! McRegion (`region/r.X.Z.mcr`) files: 32x32 chunks in 4096-byte sectors behind a location table
//! and a timestamp table. Sector choice matches the game: rewrite in place when the sector count is
//! unchanged, else first fit in freed sectors, else grow the file.

use crate::nbt::{self, NamedTag};
use crate::{MelonError, Result};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SECTOR: usize = 4096;
const HEADER: usize = 2 * SECTOR;
const CHUNKS: usize = 32 * 32;
/// Sector counts are stored in one byte, so a chunk this big cannot be saved.
const MAX_SECTORS: usize = 256;
/// The game closes every open region file when it would hold more than this.
const MAX_OPEN: usize = 256;

const GZIP: u8 = 1;
const ZLIB: u8 = 2;

pub struct RegionFile {
    file: File,
    /// `sector_offset << 8 | sector_count`, 0 when the chunk is absent.
    locations: Vec<u32>,
    /// Unix seconds of the last write.
    timestamps: Vec<u32>,
    free: Vec<bool>,
    grown: u64,
}

impl RegionFile {
    /// Opens for reading and writing. A missing or headerless file gets an empty header.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let mut grown = 0;
        let mut len = file.metadata()?.len();
        if len < SECTOR as u64 {
            file.write_all(&[0; HEADER])?;
            grown += HEADER as u64;
            len = HEADER as u64;
        }
        // Pad a torn file at its end. (The game means to do this too, but writes the padding at
        // offset 0 and wipes part of the location table. That data loss is not reproduced.)
        let padded = len.next_multiple_of(SECTOR as u64).max(HEADER as u64);
        if padded != len { file.set_len(padded)?; }
        Self::from_file(file, grown)
    }

    /// Opens an existing file without write access. Saving through it fails.
    pub fn load(path: &Path) -> Result<Self> { Self::from_file(File::open(path)?, 0) }

    fn from_file(mut file: File, grown: u64) -> Result<Self> {
        let mut header = vec![0u8; HEADER];
        file.seek(SeekFrom::Start(0))?;
        file.read_exact(&mut header)?;
        let words: Vec<u32> = header.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect();
        let (locations, timestamps) = (words[..CHUNKS].to_vec(), words[CHUNKS..].to_vec());
        let mut free = vec![true; (file.metadata()?.len() as usize / SECTOR).max(2)];
        free[..2].fill(false);
        for &location in &locations {
            let (offset, count) = split(location);
            if location != 0 && offset + count <= free.len() { free[offset..offset + count].fill(false); }
        }
        Ok(Self { file, locations, timestamps, free, grown })
    }

    pub fn has_chunk(&self, x: i32, z: i32) -> bool { index(x, z).is_ok_and(|i| self.locations[i] != 0) }
    /// Sector offset and count, `None` when the chunk is absent.
    pub fn location(&self, x: i32, z: i32) -> Option<(usize, usize)> {
        index(x, z).ok().map(|i| self.locations[i]).filter(|&l| l != 0).map(split)
    }
    pub fn timestamp(&self, x: i32, z: i32) -> u32 { index(x, z).map_or(0, |i| self.timestamps[i]) }

    /// Bytes the file grew by since the last call. The game adds this to `SizeOnDisk`.
    pub fn take_growth(&mut self) -> u64 { std::mem::take(&mut self.grown) }

    /// Decompressed chunk bytes, of a damaged chunk those before the damage. `None` when the chunk is absent or its entry makes no sense: the
    /// game treats both as "not generated yet". Coordinates are region-local, 0..32.
    pub fn read_chunk(&self, x: i32, z: i32) -> Result<Option<Vec<u8>>> {
        let Some((offset, count)) = self.location(x, z) else { return Ok(None) };
        if offset + count > self.free.len() { return Ok(None); }
        let mut file = &self.file;
        file.seek(SeekFrom::Start((offset * SECTOR) as u64))?;
        let mut head = [0u8; 5];
        if file.read_exact(&mut head).is_err() { return Ok(None); }
        let len = i32::from_be_bytes([head[0], head[1], head[2], head[3]]);
        if len < 1 || len as usize > SECTOR * count { return Ok(None); }
        let mut data = Vec::with_capacity(len as usize - 1);
        file.take(len as u64 - 1).read_to_end(&mut data)?;
        match head[4] {
            GZIP => Ok(Some(nbt::gunzip_for_tags(&data)?)),
            ZLIB => Ok(Some(nbt::inflate(&data)?)),
            _ => Ok(None),
        }
    }

    pub fn read_chunk_nbt(&self, x: i32, z: i32) -> Result<Option<NamedTag>> {
        self.read_chunk(x, z)?.map(|data| nbt::read_named(&mut crate::binio::ByteBuf::from_vec(data))).transpose()
    }

    /// Compresses and stores a chunk, stamped with the current time.
    pub fn write_chunk(&mut self, x: i32, z: i32, data: &[u8]) -> Result<bool> {
        self.write_packed(x, z, &nbt::deflate(data)?)
    }

    /// Stores zlib data, stamped with the current time.
    pub fn write_packed(&mut self, x: i32, z: i32, zlib: &[u8]) -> Result<bool> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
        self.write_compressed(x, z, zlib, now)
    }

    pub fn write_chunk_nbt(&mut self, x: i32, z: i32, tag: &NamedTag, timestamp: u32) -> Result<()> {
        let mut raw = crate::binio::ByteBuf::new();
        nbt::write_named(&mut raw, tag)?;
        self.write_compressed(x, z, &nbt::deflate(raw.as_slice())?, timestamp).map(|_| ())
    }

    /// Stores zlib data. Returns false, changing nothing, when it needs 256 sectors or more: the
    /// game drops such chunks silently too.
    pub fn write_compressed(&mut self, x: i32, z: i32, zlib: &[u8], timestamp: u32) -> Result<bool> {
        let i = index(x, z)?;
        let before = (self.free.clone(), self.locations[i], self.timestamps[i], self.grown);
        let done = self.store(i, zlib, timestamp);
        // The table on disk still names the old place, so no other chunk may take it.
        if done.is_err() { (self.free, self.locations[i], self.timestamps[i], self.grown) = before; }
        done
    }

    fn store(&mut self, i: usize, zlib: &[u8], timestamp: u32) -> Result<bool> {
        let (old, count) = split(self.locations[i]);
        let mut offset = old;
        // One sector more than needed when the data fills its last sector exactly, like the game.
        let needed = (zlib.len() + 5) / SECTOR + 1;
        if needed >= MAX_SECTORS { return Ok(false); }

        if offset == 0 || count != needed {
            let old_end = (offset + count).min(self.free.len());
            if offset < old_end { self.free[offset..old_end].fill(true); }
            // The two header sectors never become free, even through a corrupt entry.
            self.free[..2].fill(false);
            offset = match self.first_fit(needed) {
                Some(found) => found,
                None => {
                    let end = self.free.len();
                    self.file.seek(SeekFrom::Start((end * SECTOR) as u64))?;
                    self.file.write_all(&vec![0; needed * SECTOR])?;
                    self.free.resize(end + needed, false);
                    self.grown += (needed * SECTOR) as u64;
                    end
                }
            };
            self.free[offset..offset + needed].fill(false);
        }

        // Length, version and data in one write. Bytes after them keep their old contents.
        let mut record = Vec::with_capacity(5 + zlib.len());
        record.extend_from_slice(&(zlib.len() as u32 + 1).to_be_bytes());
        record.push(ZLIB);
        record.extend_from_slice(zlib);
        // The table comes last, so a crash before that leaves the old entry readable. Only a chunk that grows
        // where it is goes the other way round: old data is readable with a larger count, new data is not with
        // the smaller one.
        self.locations[i] = (offset as u32) << 8 | needed as u32;
        self.timestamps[i] = timestamp;
        let table_first = offset == old && needed > count;
        if table_first { self.write_word(i * 4, self.locations[i])?; }
        self.file.seek(SeekFrom::Start((offset * SECTOR) as u64))?;
        self.file.write_all(&record)?;
        if !table_first { self.write_word(i * 4, self.locations[i])?; }
        self.write_word(SECTOR + i * 4, timestamp)?;
        Ok(true)
    }

    fn first_fit(&self, needed: usize) -> Option<usize> {
        let mut run = 0;
        for (i, &free) in self.free.iter().enumerate() {
            run = if free { run + 1 } else { 0 };
            if run == needed { return Some(i + 1 - needed); }
        }
        None
    }

    fn write_word(&mut self, at: usize, word: u32) -> Result<()> {
        self.file.seek(SeekFrom::Start(at as u64))?;
        self.file.write_all(&word.to_be_bytes())?;
        Ok(())
    }
}

fn split(location: u32) -> (usize, usize) { ((location >> 8) as usize, (location & 0xFF) as usize) }

fn index(x: i32, z: i32) -> Result<usize> {
    if !(0..32).contains(&x) || !(0..32).contains(&z) {
        return Err(MelonError::Parse(format!("chunk coord out of region bounds: {x},{z}")));
    }
    Ok((x + z * 32) as usize)
}

/// Path of the region file that holds chunk (cx, cz) under a dimension folder.
pub fn region_path(dimension_dir: &Path, cx: i32, cz: i32) -> PathBuf {
    dimension_dir.join("region").join(format!("r.{}.{}.mcr", cx >> 5, cz >> 5))
}

/// Open region files, by path. All calls take world chunk coordinates and a dimension folder.
///
/// A file that could not be opened stays in here as `None`, as in the game: its chunks are made anew, but none of
/// them can be saved. Trying again would let the new land take the place of the old, which is still in the file.
#[derive(Default)]
pub struct RegionCache {
    open: HashMap<PathBuf, Option<RegionFile>>,
}

impl RegionCache {
    pub fn new() -> Self { Self::default() }

    pub fn region(&mut self, dimension_dir: &Path, cx: i32, cz: i32) -> Result<&mut RegionFile> {
        let path = region_path(dimension_dir, cx, cz);
        if !self.open.contains_key(&path) {
            // Beta fails here if one of the files is broken, so that one is never opened again either.
            if self.open.len() >= MAX_OPEN { self.open.retain(|_, file| file.is_none()); }
            let file = RegionFile::open(&path);
            if let Err(e) = &file { crate::log_warn!("save", "{} cannot be opened: {e}", path.display()); }
            self.open.insert(path.clone(), file.ok());
        }
        let broken = || MelonError::Message(format!("{} could not be opened before", path.display()));
        self.open.get_mut(&path).and_then(Option::as_mut).ok_or_else(broken)
    }
    pub fn read(&mut self, dimension_dir: &Path, cx: i32, cz: i32) -> Result<Option<Vec<u8>>> {
        self.region(dimension_dir, cx, cz)?.read_chunk(cx & 31, cz & 31)
    }
    pub fn write(&mut self, dimension_dir: &Path, cx: i32, cz: i32, data: &[u8]) -> Result<bool> {
        self.region(dimension_dir, cx, cz)?.write_chunk(cx & 31, cz & 31, data)
    }
    /// Closes the files. Needed before a world folder is deleted or renamed.
    pub fn close_all(&mut self) { self.open.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("melon_region_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sectors_are_reused_and_survive_reopening() {
        let dir = temp("reuse");
        let path = dir.join("r.0.0.mcr");
        let mut r = RegionFile::open(&path).unwrap();
        let blob = |n: usize| vec![7u8; n];
        r.write_compressed(0, 0, &blob(5000), 1).unwrap();
        r.write_compressed(1, 0, &blob(100), 2).unwrap();
        assert_eq!((r.location(0, 0), r.location(1, 0)), (Some((2, 2)), Some((4, 1))));
        // Outgrows its place, moves to the end, and leaves a hole that the next small chunks fill.
        r.write_compressed(0, 0, &blob(9000), 3).unwrap();
        r.write_compressed(2, 0, &blob(10), 4).unwrap();
        assert_eq!((r.location(0, 0), r.location(2, 0)), (Some((5, 3)), Some((2, 1))));
        assert_eq!(r.take_growth(), 8192 + 6 * 4096);
        drop(r);
        let r = RegionFile::open(&path).unwrap();
        assert_eq!((r.location(0, 0), r.timestamp(0, 0)), (Some((5, 3)), 3));
        assert_eq!(fs::metadata(&path).unwrap().len(), 8 * 4096);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_old_place_taken() {
        let dir = temp("failed");
        let path = dir.join("r.0.0.mcr");
        let mut r = RegionFile::open(&path).unwrap();
        r.write_chunk(0, 0, b"first").unwrap();
        let (writable, free) = (std::mem::replace(&mut r.file, File::open(&path).unwrap()), r.free.clone());
        assert!(r.write_compressed(0, 0, &[1; 9000], 1).is_err());
        assert_eq!((&r.free, r.location(0, 0)), (&free, Some((2, 1))));
        r.file = writable;
        r.write_chunk(1, 0, b"second").unwrap();
        let r = RegionFile::open(&path).unwrap();
        assert_eq!(r.read_chunk(0, 0).unwrap().unwrap(), b"first");
        assert_eq!(r.read_chunk(1, 0).unwrap().unwrap(), b"second");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chunk_data_round_trips_and_bad_entries_read_as_absent() {
        let dir = temp("data");
        let path = dir.join("r.0.0.mcr");
        let mut r = RegionFile::open(&path).unwrap();
        assert!(r.write_chunk(31, 31, b"hello").unwrap());
        assert_eq!(r.read_chunk(31, 31).unwrap().unwrap(), b"hello");
        assert_eq!(r.read_chunk(0, 0).unwrap(), None);
        assert!(!r.write_compressed(0, 0, &vec![0; 256 * 4096], 0).unwrap());
        assert!(!r.has_chunk(0, 0));
        r.write_word(0, 99 << 8 | 1).unwrap();
        drop(r);
        let mut r = RegionFile::load(&path).unwrap();
        assert_eq!(r.read_chunk(0, 0).unwrap(), None);
        assert!(r.write_chunk(0, 0, b"x").is_err(), "load() is read-only");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_torn_file_keeps_its_chunks() {
        let dir = temp("torn");
        let path = dir.join("r.0.0.mcr");
        RegionFile::open(&path).unwrap().write_chunk(3, 0, b"kept").unwrap();
        OpenOptions::new().append(true).open(&path).unwrap().write_all(&[1; 100]).unwrap();
        let r = RegionFile::open(&path).unwrap();
        assert_eq!(r.read_chunk(3, 0).unwrap().unwrap(), b"kept");
        assert_eq!(fs::metadata(&path).unwrap().len() % 4096, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_land_never_replaces_a_file_that_did_not_open() {
        let dir = temp("locked");
        let (path, aside) = (region_path(&dir, 0, 0), dir.join("aside"));
        RegionCache::new().write(&dir, 0, 0, b"old").unwrap();
        // A folder in its place stands for whatever keeps the file from opening for a moment.
        fs::rename(&path, &aside).unwrap();
        fs::create_dir(&path).unwrap();
        let mut cache = RegionCache::new();
        assert!(cache.read(&dir, 0, 0).is_err());
        fs::remove_dir(&path).unwrap();
        fs::rename(&aside, &path).unwrap();

        assert!(cache.write(&dir, 0, 0, b"new").is_err());
        // Other files go on, and making room for them does not bring the broken one back.
        for region in 1..=MAX_OPEN as i32 { cache.write(&dir, region * 32, 0, b"far").unwrap(); }
        assert!(cache.write(&dir, 0, 0, b"new").is_err());
        assert_eq!(RegionCache::new().read(&dir, 0, 0).unwrap().unwrap(), b"old");
        cache.close_all();
        assert_eq!(cache.read(&dir, 0, 0).unwrap().unwrap(), b"old");
        fs::remove_dir_all(dir).unwrap();
    }
}
