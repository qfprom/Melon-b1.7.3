//! Reads textures straight from the user's own Beta 1.7.3 jar (or a texture pack zip) at runtime.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// RGBA8 image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, rgba: vec![0; (width * height * 4) as usize] }
    }
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// Path of the reference jar: `MELON_BETA_JAR`, else the Prism Launcher library.
pub fn jar_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MELON_BETA_JAR").map(PathBuf::from) {
        if p.exists() {
            return Some(p);
        }
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    let p = base.join("PrismLauncher/libraries/com/mojang/minecraft/b1.7.3/minecraft-b1.7.3-client.jar");
    p.exists().then_some(p)
}

struct Entry {
    method: u16,
    packed: usize,
    size: usize,
    header: usize,
}

/// A zip archive held in memory.
pub struct Archive {
    data: Vec<u8>,
    entries: HashMap<String, Entry>,
}

fn u16_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn u32_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize)
}

impl Archive {
    pub fn open(path: &Path) -> Option<Self> {
        Self::parse(std::fs::read(path).ok()?)
    }

    pub fn open_default() -> Option<Self> {
        Self::open(&jar_path()?)
    }

    pub fn parse(data: Vec<u8>) -> Option<Self> {
        const END: [u8; 4] = [0x50, 0x4b, 5, 6];
        const DIR: [u8; 4] = [0x50, 0x4b, 1, 2];
        let end = (0..=data.len().checked_sub(22)?).rev().find(|&i| data[i..i + 4] == END)?;
        let count = u16_at(&data, end + 10)?;
        let mut at = u32_at(&data, end + 16)?;
        let mut entries = HashMap::with_capacity(count);
        for _ in 0..count {
            if data.get(at..at + 4)? != DIR {
                return None;
            }
            let (name_len, extra, comment) =
                (u16_at(&data, at + 28)?, u16_at(&data, at + 30)?, u16_at(&data, at + 32)?);
            let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + name_len)?).into_owned();
            let entry = Entry {
                method: u16_at(&data, at + 10)? as u16,
                packed: u32_at(&data, at + 20)?,
                size: u32_at(&data, at + 24)?,
                header: u32_at(&data, at + 42)?,
            };
            entries.insert(name, entry);
            at += 46 + name_len + extra + comment;
        }
        Some(Self { data, entries })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name.trim_start_matches('/'))
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let e = self.entries.get(name.trim_start_matches('/'))?;
        let start = e.header + 30 + u16_at(&self.data, e.header + 26)? + u16_at(&self.data, e.header + 28)?;
        let raw = self.data.get(start..start + e.packed)?;
        if e.method == 0 {
            return Some(raw.to_vec());
        }
        let mut out = Vec::with_capacity(e.size);
        flate2::read::DeflateDecoder::new(raw).read_to_end(&mut out).ok()?;
        Some(out)
    }

    pub fn image(&self, name: &str) -> Option<Image> {
        decode_png(&self.read(name)?)
    }
}

pub fn decode_png(bytes: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Image { width: info.width, height: info.height, rgba })
}

pub fn encode_png(img: &Image) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("png header");
    w.write_image_data(&img.rgba).expect("png data");
    drop(w);
    out
}
