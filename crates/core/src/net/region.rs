//! Content of the map chunk packet.
//!
//! A region is cut along chunk borders. For every chunk, x major and z minor, the payload holds its block IDs,
//! then metadata, block light and sky light. Each part is stored as vertical columns, x major and z minor again.
//! The last three parts hold two blocks per byte, low half first.

use super::inflate::inflate;
use super::wire::{malformed, WireResult};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Read, Write};

pub const WORLD_HEIGHT: i32 = 128;

/// Block box: the lowest corner and the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub size_x: i32,
    pub size_y: i32,
    pub size_z: i32,
}

/// The four arrays of one chunk, each indexed by `x << 11 | z << 7 | y`.
pub struct ChunkArrays<'a> {
    pub blocks: &'a [u8],
    pub meta: &'a [u8],
    pub block_light: &'a [u8],
    pub sky_light: &'a [u8],
}

pub struct ChunkArraysMut<'a> {
    pub blocks: &'a mut [u8],
    pub meta: &'a mut [u8],
    pub block_light: &'a mut [u8],
    pub sky_light: &'a mut [u8],
}

/// The share of a region that lies in one chunk, in chunk-relative coordinates with exclusive ends.
#[derive(Debug, Clone, Copy)]
struct Slice {
    chunk_x: i32,
    chunk_z: i32,
    x: (usize, usize),
    y: (usize, usize),
    z: (usize, usize),
}

impl Slice {
    fn column_starts(self) -> impl Iterator<Item = usize> {
        (self.x.0..self.x.1)
            .flat_map(move |x| (self.z.0..self.z.1).map(move |z| x << 11 | z << 7 | self.y.0))
    }

    fn columns(&self) -> usize {
        (self.x.1 - self.x.0) * (self.z.1 - self.z.0)
    }

    fn height(&self) -> usize {
        self.y.1 - self.y.0
    }

    fn payload_len(&self) -> usize {
        self.columns() * (self.height() + self.height() / 2 * 3)
    }
}

impl Region {
    pub fn chunk(cx: i32, cz: i32) -> Self {
        Self { x: cx.wrapping_mul(16), y: 0, z: cz.wrapping_mul(16), size_x: 16, size_y: WORLD_HEIGHT, size_z: 16 }
    }

    /// Size of the inflated payload that the packet's size fields announce.
    pub fn raw_len(&self) -> usize {
        self.size_x as usize * self.size_y as usize * self.size_z as usize * 5 / 2
    }

    fn slices(&self) -> Vec<Slice> {
        let span = |start: i32, size: i32, chunk: i32| {
            let first = start.wrapping_sub(chunk.wrapping_mul(16));
            (first.max(0) as usize, (first + size).min(16) as usize)
        };
        let y = (self.y.clamp(0, WORLD_HEIGHT) as usize, (self.y + self.size_y).clamp(0, WORLD_HEIGHT) as usize);
        // Past the end of the numbers a region wraps around and touches nothing.
        let last = |start: i32, size: i32| start.wrapping_add(size - 1) >> 4;
        let mut out = Vec::new();
        for chunk_x in self.x >> 4..=last(self.x, self.size_x) {
            for chunk_z in self.z >> 4..=last(self.z, self.size_z) {
                out.push(Slice {
                    chunk_x,
                    chunk_z,
                    x: span(self.x, self.size_x, chunk_x),
                    y,
                    z: span(self.z, self.size_z, chunk_z),
                });
            }
        }
        out
    }

    /// Chunks that the region touches, in payload order.
    pub fn chunks(&self) -> Vec<(i32, i32)> {
        self.slices().iter().map(|s| (s.chunk_x, s.chunk_z)).collect()
    }

    /// Build the raw payload. Missing chunks count as empty.
    pub fn collect<'a>(&self, mut chunk: impl FnMut(i32, i32) -> Option<ChunkArrays<'a>>) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.raw_len());
        for slice in self.slices() {
            let Some(arrays) = chunk(slice.chunk_x, slice.chunk_z) else {
                out.resize(out.len() + slice.payload_len(), 0);
                continue;
            };
            for start in slice.column_starts() {
                out.extend_from_slice(&arrays.blocks[start..start + slice.height()]);
            }
            for half in [arrays.meta, arrays.block_light, arrays.sky_light] {
                for start in slice.column_starts() {
                    out.extend_from_slice(&half[start / 2..start / 2 + slice.height() / 2]);
                }
            }
        }
        out.resize(self.raw_len(), 0);
        out
    }

    /// Write a raw payload into chunks. `visit` gets each touched chunk and must hand its arrays to the callback.
    /// Data for a chunk that `visit` skips is ignored.
    pub fn distribute(&self, raw: &[u8], mut visit: impl FnMut(i32, i32, &mut dyn FnMut(ChunkArraysMut))) {
        let mut offset = 0;
        for slice in self.slices() {
            let end = offset + slice.payload_len();
            let Some(part) = raw.get(offset..end) else { return };
            offset = end;
            visit(slice.chunk_x, slice.chunk_z, &mut |arrays| {
                let mut rest = part;
                let mut copy = |target: &mut [u8], at: usize, len: usize| {
                    let (head, tail) = rest.split_at(len);
                    target[at..at + len].copy_from_slice(head);
                    rest = tail;
                };
                for start in slice.column_starts() {
                    copy(arrays.blocks, start, slice.height());
                }
                for half in [arrays.meta, arrays.block_light, arrays.sky_light] {
                    for start in slice.column_starts() {
                        copy(half, start / 2, slice.height() / 2);
                    }
                }
            });
        }
    }
}

pub fn compress(raw: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::with_capacity(raw.len() / 8), Compression::default());
    // Writing to a Vec cannot fail.
    encoder.write_all(raw).and_then(|_| encoder.finish()).unwrap_or_default()
}

/// Inflate into exactly `len` bytes. Short data leaves zeros behind and surplus data is dropped, like in the game.
pub fn decompress(data: &[u8], len: usize) -> WireResult<Vec<u8>> {
    let mut out = Vec::with_capacity(len + 1);
    let clean = ZlibDecoder::new(data).take(len as u64 + 1).read_to_end(&mut out).is_ok();
    if !clean || out.len() != len {
        // Not a whole stream of the announced size with a good checksum: decide like the game's decoder.
        out = match inflate(data, len) {
            Ok(out) => out,
            Err(_) => return malformed("Bad compressed data format"),
        };
        out.resize(len, 0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    type Store = HashMap<(i32, i32), [Vec<u8>; 4]>;

    fn store(fill: impl Fn(usize) -> u8) -> Store {
        let mut out = HashMap::new();
        for cx in -1..2 {
            for cz in -1..2 {
                let salt = (cx * 5 + cz * 3 + 100) as usize;
                let make = |n: usize, part: usize| (0..n).map(|i| fill(i * 31 + salt * 7 + part)).collect();
                out.insert((cx, cz), [make(32768, 0), make(16384, 1), make(16384, 2), make(16384, 3)]);
            }
        }
        out
    }

    fn read<'a>(s: &'a Store, x: i32, z: i32) -> Option<ChunkArrays<'a>> {
        s.get(&(x, z)).map(|a| ChunkArrays { blocks: &a[0], meta: &a[1], block_light: &a[2], sky_light: &a[3] })
    }

    #[test]
    fn round_trip_across_chunk_borders() {
        let source = store(|i| (i % 251) as u8);
        for region in [
            Region::chunk(0, 0),
            Region { x: -5, y: 10, z: 12, size_x: 12, size_y: 20, size_z: 9 },
            Region { x: 3, y: 0, z: 4, size_x: 1, size_y: 2, size_z: 1 },
        ] {
            let raw = region.collect(|x, z| read(&source, x, z));
            assert_eq!(raw.len(), region.raw_len());
            let raw = decompress(&compress(&raw), region.raw_len()).unwrap();
            let mut target = store(|_| 0);
            region.distribute(&raw, |x, z, apply| {
                let a = target.get_mut(&(x, z)).unwrap();
                let [blocks, meta, block_light, sky_light] = a;
                apply(ChunkArraysMut { blocks, meta, block_light, sky_light });
            });
            assert_eq!(region.collect(|x, z| read(&target, x, z)), raw);
        }
    }
}
