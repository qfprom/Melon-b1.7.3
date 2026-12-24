//! Reading ogg, wav and Beta's scrambled `.mus` files from the user's resources folder.

use lewton::inside_ogg::OggStreamReader;
use lewton::samples::InterleavedSamples;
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

/// How many bytes Beta's codec asks its input for at a time.
const READ_SIZE: i64 = 65_536;

/// How much of an ogg file Beta plays: the bytes, and the length per channel if that is not the whole file.
///
/// Its codec reads more input after every page. At the end of the file Java answers -1, and the codec
/// adds that to the number of bytes it holds. The last page is then a byte short, which counts as the
/// end of the sound. So most sounds lose their last page.
fn played_part(bytes: &[u8]) -> (usize, Option<usize>) {
    // End, granule position and "last page" flag of the page at `at`, if one starts there.
    let page = |at: usize| {
        let head = bytes.get(at..at + 27).filter(|h| h.starts_with(b"OggS"))?;
        let sizes = bytes.get(at + 27..at + 27 + head[26] as usize)?;
        let end = at + 27 + sizes.len() + sizes.iter().map(|s| *s as usize).sum::<usize>();
        let packets = sizes.iter().filter(|s| **s < 255).count();
        Some((end, i64::from_le_bytes(head[6..14].try_into().ok()?), head[5] & 4 != 0, packets))
    };
    let total = bytes.len() as i64;
    let (mut held, mut unread) = (total.min(READ_SIZE), (total - READ_SIZE).max(0));
    let (mut at, mut header_packets) = (0, 0);
    while header_packets < 3 {
        let Some((end, .., packets)) = page(at) else { return (bytes.len(), None) };
        if end as i64 > held {
            if unread == 0 {
                return (bytes.len(), None);
            }
            let n = unread.min(READ_SIZE);
            (held, unread) = (held + n, unread - n);
            continue;
        }
        (at, header_packets) = (end, header_packets + packets);
    }
    let mut length = 0;
    while let Some((end, granule, last, _)) = page(at) {
        if end as i64 > held || granule == 0 {
            break;
        }
        at = end;
        if last {
            return (at, None);
        }
        // -1 marks a page on which no packet ends.
        length = granule.max(length);
        let n = if unread > 0 { unread.min(READ_SIZE) } else { -1 };
        (held, unread) = (held + n, unread - n.max(0));
    }
    (at, Some(length as usize))
}

/// Decodes a file piece by piece.
pub enum Decoder {
    Ogg {
        reader: Box<OggStreamReader<Cursor<Vec<u8>>>>,
        /// Interleaved samples still to hand out.
        left: usize,
    },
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
        let (kept, length) = played_part(&bytes);
        bytes.truncate(kept);
        let reader = Box::new(OggStreamReader::new(Cursor::new(bytes)).map_err(invalid)?);
        let left = length.map_or(usize::MAX, |l| l * reader.ident_hdr.audio_channels as usize);
        Ok(Decoder::Ogg { reader, left })
    }

    /// (channels, sample rate)
    pub fn format(&self) -> (usize, u32) {
        match self {
            Decoder::Ogg { reader: r, .. } => (r.ident_hdr.audio_channels as usize, r.ident_hdr.audio_sample_rate),
            Decoder::Whole(s) => s.as_ref().map_or((1, 44100), |s| (s.channels, s.rate)),
        }
    }

    /// Next piece of interleaved samples, or `None` at the end. A damaged tail ends the sound.
    pub fn next(&mut self) -> Option<Vec<i16>> {
        match self {
            Decoder::Ogg { reader, left } => {
                let mut piece: InterleavedSamples<f32> = reader.read_dec_packet_generic().ok().flatten()?;
                // The decoder hands out the flat end of a long window early, past the cut.
                piece.samples.truncate(*left);
                *left -= piece.samples.len();
                // Beta scales by 32767 and rounds towards zero.
                Some(piece.samples.into_iter().map(|v| (v * 32767.0) as i16).collect())
            }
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
