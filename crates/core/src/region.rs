use crate::nbt::{self, NamedTag};
use crate::{MelonError, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

const SECTOR_BYTES: usize = 4096;
const HEADER_SECTORS: usize = 2;
const CHUNKS_PER_REGION: usize = 32 * 32; // 1024

fn chunk_index(x: i32, z: i32) -> Result<usize> {
    if !(0..32).contains(&x) || !(0..32).contains(&z) {
        return Err(MelonError::Parse(format!("chunk coord out of region bounds: {x},{z}")));
    }
    Ok((x as usize) + (z as usize) * 32)
}

/// Minimal McRegion (.mcr) region file.
/// Format: 4096-byte location table + 4096-byte timestamp table + 4096-byte sectors.
/// Location entry: 3-byte sector offset + 1-byte sector count.
pub struct RegionFile {
    locations: [u32; CHUNKS_PER_REGION],
    timestamps: [u32; CHUNKS_PER_REGION],
    sectors: Vec<u8>, // raw sector data after header (sector 2 onward)
}

impl RegionFile {
    pub fn new() -> Self {
        Self { locations: [0; CHUNKS_PER_REGION], timestamps: [0; CHUNKS_PER_REGION], sectors: Vec::new() }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let mut header = vec![0u8; SECTOR_BYTES * HEADER_SECTORS];
        f.read_exact(&mut header)?;
        let mut locations = [0u32; CHUNKS_PER_REGION];
        let mut timestamps = [0u32; CHUNKS_PER_REGION];
        for i in 0..CHUNKS_PER_REGION {
            let o = i * 4;
            locations[i] = u32::from_be_bytes([0, header[o], header[o+1], header[o+2]]) << 8 | header[o+3] as u32;
            // store as raw packed? easier keep packed in u32: (offset<<8)|count
            locations[i] = ((header[o] as u32) << 16) | ((header[o+1] as u32) << 8) | (header[o+2] as u32);
            let count = header[o+3] as u32;
            locations[i] = (locations[i] << 8) | count;
            let t0 = SECTOR_BYTES + o;
            timestamps[i] = u32::from_be_bytes([header[t0], header[t0+1], header[t0+2], header[t0+3]]);
        }
        let mut sectors = Vec::new();
        f.read_to_end(&mut sectors)?;
        Ok(Self { locations, timestamps, sectors })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(path)?;
        let mut header = vec![0u8; SECTOR_BYTES * HEADER_SECTORS];
        for i in 0..CHUNKS_PER_REGION {
            let packed = self.locations[i];
            let count = (packed & 0xFF) as u8;
            let off = (packed >> 8) & 0x00FF_FFFF;
            let o = i * 4;
            header[o] = ((off >> 16) & 0xFF) as u8;
            header[o+1] = ((off >> 8) & 0xFF) as u8;
            header[o+2] = (off & 0xFF) as u8;
            header[o+3] = count;
            let t = self.timestamps[i].to_be_bytes();
            let t0 = SECTOR_BYTES + o;
            header[t0..t0+4].copy_from_slice(&t);
        }
        f.write_all(&header)?;
        f.write_all(&self.sectors)?;
        Ok(())
    }

    fn sector_offset_count(&self, idx: usize) -> (usize, usize) {
        let packed = self.locations[idx];
        (((packed >> 8) & 0x00FF_FFFF) as usize, (packed & 0xFF) as usize)
    }

    pub fn read_chunk_nbt(&self, x: i32, z: i32) -> Result<Option<NamedTag>> {
        let idx = chunk_index(x, z)?;
        let (off, count) = self.sector_offset_count(idx);
        if off == 0 || count == 0 { return Ok(None); }
        if off < HEADER_SECTORS { return Err(MelonError::Parse("chunk sector points into header".into())); }
        let start = (off - HEADER_SECTORS) * SECTOR_BYTES;
        let end = start + count * SECTOR_BYTES;
        if end > self.sectors.len() { return Err(MelonError::Parse("chunk sector out of range".into())); }
        let buf = &self.sectors[start..end];
        if buf.len() < 5 { return Err(MelonError::Parse("chunk sector too small".into())); }
        let len = u32::from_be_bytes([buf[0],buf[1],buf[2],buf[3]]) as usize;
        if len < 1 || len + 4 > buf.len() { return Err(MelonError::Parse("invalid chunk data length".into())); }
        let compression = buf[4];
        let data = &buf[5..4+len];
        let nbt = match compression {
            1 => nbt::read_gzip(data)?,
            2 => {
                // zlib
                use std::io::Read as _;
                let mut dec = flate2::read::ZlibDecoder::new(data);
                let mut out = Vec::new();
                dec.read_to_end(&mut out).map_err(|e| MelonError::Message(format!("zlib chunk read failed: {e}")))?;
                let mut b = crate::binio::ByteBuf::from_vec(out);
                nbt::read_named(&mut b)?
            }
            other => return Err(MelonError::Parse(format!("unsupported chunk compression: {other}"))),
        };
        Ok(Some(nbt))
    }

    pub fn write_chunk_nbt(&mut self, x: i32, z: i32, tag: &NamedTag, timestamp: u32) -> Result<()> {
        let idx = chunk_index(x, z)?;
        // encode payload: length(4) + compression(1) + zlib(nbt)
        let mut raw = crate::binio::ByteBuf::new();
        nbt::write_named(&mut raw, tag)?;
        let compressed = crate::world::deflate_zlib(raw.as_slice())?;
        let mut payload = Vec::with_capacity(5 + compressed.len());
        let len = (compressed.len() + 1) as u32; // includes compression byte
        payload.extend_from_slice(&len.to_be_bytes());
        payload.push(2); // zlib
        payload.extend_from_slice(&compressed);
        let needed_sectors = (payload.len() + SECTOR_BYTES - 1) / SECTOR_BYTES;
        // pad to sector boundary
        let pad = needed_sectors * SECTOR_BYTES - payload.len();
        payload.extend(std::iter::repeat(0u8).take(pad));

        // simple append allocation (no reuse/compaction for minimal impl)
        let sector_offset = HEADER_SECTORS + (self.sectors.len() / SECTOR_BYTES);
        self.sectors.extend_from_slice(&payload);
        let packed = ((sector_offset as u32) << 8) | (needed_sectors as u32 & 0xFF);
        self.locations[idx] = packed;
        self.timestamps[idx] = timestamp;
        Ok(())
    }
}

impl Default for RegionFile {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Chunk;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push("melon_mcregion_tests");
        p.push(name);
        p
    }

    #[test]
    fn region_roundtrip_chunk() {
        let mut region = RegionFile::new();
        let mut chunk = Chunk::new(1, 2);
        chunk.generate_flat().unwrap();
        chunk.set_block_id(1,10,1,20).unwrap();
        let tag = chunk.to_nbt(123, true);
        region.write_chunk_nbt(1, 2, &tag, 456).unwrap();
        let out = region.read_chunk_nbt(1, 2).unwrap().expect("chunk present");
        let decoded = Chunk::from_nbt(&out).unwrap();
        assert_eq!(decoded, chunk);
        assert!(region.read_chunk_nbt(0,0).unwrap().is_none());

        let path = temp("r.0.0.mcr");
        if path.exists() { let _ = fs::remove_file(&path); }
        region.save(&path).unwrap();
        let loaded = RegionFile::load(&path).unwrap();
        let out2 = loaded.read_chunk_nbt(1,2).unwrap().expect("chunk present");
        let decoded2 = Chunk::from_nbt(&out2).unwrap();
        assert_eq!(decoded2, chunk);
        let _ = fs::remove_file(&path);
    }
}

