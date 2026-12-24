//! Reading ogg, wav and Beta's scrambled `.mus` files from the user's resources folder.

use lewton::inside_ogg::OggStreamReader;
use std::fs;
use std::io::{self, Cursor};
use std::path::Path;

/// Fully decoded sound: interleaved 16-bit samples.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sample {
    pub channels: usize,
    pub rate: u32,
    pub data: Vec<i16>,
}

fn invalid(message: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

fn java_string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// `.mus` files are ogg files scrambled with a rolling key that starts from the file name.
pub fn unscramble(data: &mut [u8], file_name: &str) {
    let mut key = java_string_hash(file_name);
    for byte in data {
        *byte ^= (key >> 8) as u8;
        key = key.wrapping_mul(498_729_871).wrapping_add(85_731i32.wrapping_mul(*byte as i8 as i32));
    }
}

/// Decodes a file piece by piece.
pub enum Decoder {
    Ogg(Box<OggStreamReader<Cursor<Vec<u8>>>>),
    /// Everything at once, handed out as a single piece.
    Whole(Option<Sample>),
}

impl Decoder {
    pub fn open(path: &Path) -> io::Result<Decoder> {
        let mut bytes = fs::read(path)?;
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        match extension.as_str() {
            "wav" => return Ok(Decoder::Whole(Some(parse_wav(&bytes)?))),
            "mus" => unscramble(&mut bytes, path.file_name().and_then(|n| n.to_str()).unwrap_or("")),
            "ogg" => {}
            _ => return Err(invalid(format!("no decoder for .{extension} files"))),
        }
        Ok(Decoder::Ogg(Box::new(OggStreamReader::new(Cursor::new(bytes)).map_err(invalid)?)))
    }

    /// (channels, sample rate)
    pub fn format(&self) -> (usize, u32) {
        match self {
            Decoder::Ogg(r) => (r.ident_hdr.audio_channels as usize, r.ident_hdr.audio_sample_rate),
            Decoder::Whole(s) => s.as_ref().map_or((1, 44100), |s| (s.channels, s.rate)),
        }
    }

    /// Next piece of interleaved samples, or `None` at the end. A damaged tail ends the sound.
    pub fn next(&mut self) -> Option<Vec<i16>> {
        match self {
            Decoder::Ogg(r) => r.read_dec_packet_itl().ok().flatten(),
            Decoder::Whole(s) => s.take().map(|s| s.data),
        }
    }
}

pub fn load(path: &Path) -> io::Result<Sample> {
    let mut decoder = Decoder::open(path)?;
    let (channels, rate) = decoder.format();
    if !(1..=2).contains(&channels) {
        return Err(invalid(format!("{channels} channels")));
    }
    let mut data = Vec::new();
    while let Some(piece) = decoder.next() {
        data.extend_from_slice(&piece);
    }
    Ok(Sample { channels, rate, data })
}

fn parse_wav(bytes: &[u8]) -> io::Result<Sample> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid("not a wav file"));
    }
    let word = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    let mut format = None;
    let mut rest = &bytes[12..];
    while rest.len() >= 8 {
        let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        let body = &rest[8..(8 + size.min(rest.len() - 8))];
        match &rest[..4] {
            b"fmt " if body.len() >= 16 => {
                if word(body, 0) != 1 {
                    return Err(invalid("only PCM wav files are supported"));
                }
                let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                format = Some((word(body, 2) as usize, rate, word(body, 14)));
            }
            b"data" => {
                let (channels, rate, bits) = format.ok_or_else(|| invalid("wav data before its format"))?;
                if !(1..=2).contains(&channels) {
                    return Err(invalid(format!("{channels} channels")));
                }
                let data = match bits {
                    8 => body.iter().map(|b| (*b as i16 - 128) << 8).collect(),
                    16 => body.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(),
                    _ => return Err(invalid(format!("{bits}-bit wav"))),
                };
                return Ok(Sample { channels, rate, data });
            }
            _ => {}
        }
        // Chunks are padded to an even length.
        rest = rest.get(8 + size + (size & 1)..).unwrap_or(&[]);
    }
    Err(invalid("wav file without data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(bits: u16, body: &[u8]) -> Vec<u8> {
        let mut w = Vec::new();
        w.extend(b"RIFF\0\0\0\0WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(22050u32.to_le_bytes());
        w.extend((22050 * bits as u32 / 8).to_le_bytes());
        w.extend((bits / 8).to_le_bytes());
        w.extend(bits.to_le_bytes());
        w.extend(b"data");
        w.extend((body.len() as u32).to_le_bytes());
        w.extend(body);
        w
    }

    #[test]
    fn reads_pcm_wav() {
        let s = parse_wav(&wav(16, &[1, 0, 0xff, 0xff])).unwrap();
        assert_eq!((s.channels, s.rate, s.data), (1, 22050, vec![1, -1]));
        assert_eq!(parse_wav(&wav(8, &[128, 255])).unwrap().data, vec![0, 127 << 8]);
        assert!(parse_wav(b"RIFF").is_err());
    }

    #[test]
    fn hash_matches_java() {
        assert_eq!(java_string_hash("13.mus"), "13.mus".bytes().fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(b as i32)));
        assert_eq!(java_string_hash("hello"), 99162322);
    }
}
