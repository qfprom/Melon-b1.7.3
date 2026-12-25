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

/// Whether the game's own files are there. The error is for the player.
pub fn check() -> Result<(), String> {
    const NEEDED: [&str; 2] = ["font.txt", "font/default.png"];
    const WHERE: &str = "Melon takes pictures and texts from the original game. Install Beta 1.7.3 in Prism Launcher and start it once, \
        or set MELON_BETA_JAR to the path of its client jar.";
    let path = jar_path().ok_or_else(|| format!("Minecraft Beta 1.7.3 was not found.\n\n{WHERE}"))?;
    let is_complete = Archive::open(&path).is_some_and(|jar| NEEDED.iter().all(|name| jar.read(name).is_some()));
    is_complete.then_some(()).ok_or_else(|| format!("{} is damaged or is not Minecraft Beta 1.7.3.\n\n{WHERE}", path.display()))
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

/// Reads a PNG the way Java 8 shows it to Beta, which is not always what the file means. Grey with 8 or 16 bits comes
/// out lighter, because Java takes it for linear light. A colour that the file declares transparent stays opaque.
pub fn decode_png(bytes: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let (stored, depth) = (reader.info().color_type, reader.info().bit_depth);
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let wide = info.bit_depth == png::BitDepth::Sixteen;
    let bytes_each = if wide { 2 } else { 1 };
    let lightens = matches!(depth, png::BitDepth::Eight | png::BitDepth::Sixteen);
    let grey = |v: &[u8]| match lightens {
        true if wide => lighten(f64::from(u16::from_be_bytes([v[0], v[1]])) / 65535.0),
        true => lighten(f64::from(v[0]) / 255.0),
        false => v[0],
    };
    let has_alpha = !matches!(stored, png::ColorType::Grayscale | png::ColorType::Rgb);
    let mut rgba = Vec::with_capacity(info.width as usize * info.height as usize * 4);
    for px in buf[..info.buffer_size()].chunks_exact(info.color_type.samples() * bytes_each) {
        // The high byte of each value comes first.
        let at = |i: usize| px[i * bytes_each];
        let alpha = |i: usize| if has_alpha { at(i) } else { 255 };
        rgba.extend(match info.color_type {
            png::ColorType::Rgba => [at(0), at(1), at(2), alpha(3)],
            png::ColorType::Rgb => [at(0), at(1), at(2), 255],
            png::ColorType::GrayscaleAlpha => [grey(px), grey(px), grey(px), alpha(1)],
            png::ColorType::Grayscale => [grey(px), grey(px), grey(px), 255],
            png::ColorType::Indexed => return None,
        });
    }
    Some(Image { width: info.width, height: info.height, rgba })
}

/// Linear light from 0 to 1 as an sRGB byte.
fn lighten(v: f64) -> u8 {
    let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0).round() as u8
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Values measured with Java 8, which is what the launcher runs Beta with.
    #[test]
    fn png_reads_as_in_java() {
        use png::{BitDepth::*, ColorType::*};
        let read = |color, depth, trns: &'static [u8], data: &[u8], width: u32| {
            let mut out = Vec::new();
            let mut enc = png::Encoder::new(&mut out, width, 1);
            enc.set_color(color);
            enc.set_depth(depth);
            if !trns.is_empty() {
                enc.set_trns(trns);
            }
            enc.write_header().unwrap().write_image_data(data).unwrap();
            decode_png(&out).unwrap().rgba.chunks(4).map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]])).collect::<Vec<_>>()
        };
        assert_eq!(read(Grayscale, Eight, &[], &[0, 1, 2, 5, 255], 5), [0xff000000, 0xff0d0d0d, 0xff161616, 0xff262626, 0xffffffff]);
        assert_eq!(read(Grayscale, Sixteen, &[], &[0, 0x80, 2, 0x80], 2), [0xff060606, 0xff191919]);
        assert_eq!(read(GrayscaleAlpha, Eight, &[], &[1, 128, 2, 0], 2), [0x800d0d0d, 0x00161616]);
        assert_eq!(read(Grayscale, Four, &[], &[0x01, 0x8f], 4), [0xff000000, 0xff111111, 0xff888888, 0xffffffff]);
        assert_eq!(read(Grayscale, Eight, &[0, 1], &[1], 1), [0xff0d0d0d]);
        assert_eq!(read(Rgb, Eight, &[0, 1, 0, 2, 0, 3], &[1, 2, 3, 4, 5, 6], 2), [0xff010203, 0xff040506]);
        assert_eq!(read(Rgb, Sixteen, &[], &[1, 0xff, 2, 0xff, 3, 0xff], 1), [0xff010203]);
    }
}
