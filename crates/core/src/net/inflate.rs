//! Zlib decoding with a fixed output size and the exact verdicts of the C library.
//!
//! `flate2` with its Rust backend is lenient about copies from before the start of the data and works ahead of the
//! wanted output. Damaged chunk data therefore needs this slower decoder to be refused exactly when the game does it.

/// The stream is broken in a part that the C library looks at.
pub struct Damaged;

enum Stop {
    /// The input ended or the output is full. Neither is an error.
    Early,
    Damaged,
}

type Step<T> = Result<T, Stop>;

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    held: u32,
    count: u32,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Step<u32> {
        while self.count < n {
            let byte = *self.data.get(self.pos).ok_or(Stop::Early)?;
            self.pos += 1;
            self.held |= (byte as u32) << self.count;
            self.count += 8;
        }
        let out = self.held & ((1u32 << n) - 1);
        self.held >>= n;
        self.count -= n;
        Ok(out)
    }

    fn align(&mut self) {
        self.held >>= self.count % 8;
        self.count -= self.count % 8;
    }
}

/// Canonical Huffman code: how many codes each length has, and the symbols in code order.
struct Code {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Code {
    /// `strict` refuses every incomplete set. Otherwise a single one-bit code is fine.
    fn new(lengths: &[u8], strict: bool) -> Step<Code> {
        let mut counts = [0u16; 16];
        lengths.iter().for_each(|&l| counts[l as usize] += 1);
        counts[0] = 0;
        let mut left = 1i32;
        for &n in &counts[1..] {
            left = left * 2 - n as i32;
            if left < 0 {
                return Err(Stop::Damaged);
            }
        }
        let longest = counts.iter().rposition(|&n| n > 0).unwrap_or(0);
        if left > 0 && longest > 0 && (strict || longest != 1) {
            return Err(Stop::Damaged);
        }
        let mut symbols: Vec<u16> = (0..lengths.len() as u16).filter(|&s| lengths[s as usize] > 0).collect();
        symbols.sort_by_key(|&s| lengths[s as usize]);
        Ok(Code { counts, symbols })
    }

    fn read(&self, bits: &mut Bits) -> Step<usize> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for &n in &self.counts[1..] {
            code |= bits.take(1)? as i32;
            let n = n as i32;
            if code - first < n {
                return Ok(self.symbols[(index + code - first) as usize] as usize);
            }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        Err(Stop::Damaged)
    }
}

const LENGTH_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

fn fixed_codes() -> Step<(Code, Code)> {
    let lengths: Vec<u8> = (0..288).map(|s| match s { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect();
    Ok((Code::new(&lengths, false)?, Code::new(&[5; 32], false)?))
}

fn dynamic_codes(bits: &mut Bits) -> Step<(Code, Code)> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let given = bits.take(4)? as usize + 4;
    if literals > 286 || distances > 30 {
        return Err(Stop::Damaged);
    }
    let mut lengths = [0u8; 19];
    for &slot in &LENGTH_ORDER[..given] {
        lengths[slot] = bits.take(3)? as u8;
    }
    let code = Code::new(&lengths, true)?;
    let mut all = Vec::with_capacity(literals + distances);
    while all.len() < literals + distances {
        let (value, times) = match code.read(bits)? {
            16 => (*all.last().ok_or(Stop::Damaged)?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        all.resize(all.len() + times as usize, value);
    }
    if all.len() > literals + distances || all[256] == 0 {
        return Err(Stop::Damaged);
    }
    Ok((Code::new(&all[..literals], false)?, Code::new(&all[literals..], false)?))
}

fn compressed_block(bits: &mut Bits, out: &mut Vec<u8>, len: usize, literal: Code, distance: Code) -> Step<()> {
    loop {
        let symbol = literal.read(bits)?;
        let run = match symbol {
            0..=255 => {
                if out.len() == len {
                    return Err(Stop::Early);
                }
                out.push(symbol as u8);
                continue;
            }
            256 => return Ok(()),
            257..=264 => symbol - 254,
            265..=284 => {
                let extra = (symbol as u32 - 261) / 4;
                ((4 + (symbol - 265) % 4) << extra) + 3 + bits.take(extra)? as usize
            }
            285 => 258,
            _ => return Err(Stop::Damaged),
        };
        let back = match distance.read(bits)? {
            d @ 0..=3 => d + 1,
            d @ 4..=29 => {
                let extra = d as u32 / 2 - 1;
                ((2 + d % 2) << extra) + 1 + bits.take(extra)? as usize
            }
            _ => return Err(Stop::Damaged),
        };
        for _ in 0..run {
            if out.len() == len {
                return Err(Stop::Early);
            }
            if back > out.len() {
                return Err(Stop::Damaged);
            }
            out.push(out[out.len() - back]);
        }
    }
}

fn stored_block(bits: &mut Bits, out: &mut Vec<u8>, len: usize) -> Step<()> {
    bits.align();
    let size = bits.take(16)?;
    if bits.take(16)? != size ^ 0xFFFF {
        return Err(Stop::Damaged);
    }
    for _ in 0..size {
        if out.len() == len {
            return Err(Stop::Early);
        }
        out.push(bits.take(8)? as u8);
    }
    Ok(())
}

/// Everything between the header and the checksum.
fn blocks(bits: &mut Bits, out: &mut Vec<u8>, len: usize) -> Step<()> {
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored_block(bits, out, len)?,
            1 => {
                let (literal, distance) = fixed_codes()?;
                compressed_block(bits, out, len, literal, distance)?;
            }
            2 => {
                let (literal, distance) = dynamic_codes(bits)?;
                compressed_block(bits, out, len, literal, distance)?;
            }
            _ => return Err(Stop::Damaged),
        }
        if last {
            return Ok(());
        }
    }
}

fn stream(bits: &mut Bits, out: &mut Vec<u8>, len: usize) -> Step<()> {
    let (method, flags) = (bits.take(8)?, bits.take(8)?);
    if (method << 8 | flags) % 31 != 0 || method & 15 != 8 || method >> 4 > 7 {
        return Err(Stop::Damaged);
    }
    if flags & 32 != 0 {
        // It wants a preset dictionary. The game takes the empty result.
        return Err(Stop::Early);
    }
    blocks(bits, out, len)?;
    bits.align();
    let mut expected = 0;
    for _ in 0..4 {
        expected = expected << 8 | bits.take(8)?;
    }
    let (a, b) = out.iter().fold((1u32, 0u32), |(a, b), &v| {
        let a = (a + v as u32) % 65521;
        (a, (b + a) % 65521)
    });
    if expected == b << 16 | a { Ok(()) } else { Err(Stop::Damaged) }
}

/// What Java's streams hand out of a damaged file before they fail. `raw` data has no header and no checksum.
///
/// The C library works on after the byte that was asked for, until it has another one. So the last byte before the
/// damage is lost with it, unless the two lie in different pieces: Java passes the data on 512 bytes at a time.
/// A stream that just ends is no such damage.
pub fn before_damage(data: &[u8], raw: bool) -> Vec<u8> {
    const PIECE: usize = 512;
    let decode = |data| {
        let mut bits = Bits { data, pos: 0, held: 0, count: 0 };
        let mut out = Vec::new();
        let done = if raw { blocks(&mut bits, &mut out, usize::MAX) } else { stream(&mut bits, &mut out, usize::MAX) };
        (out, matches!(done, Err(Stop::Damaged)).then_some(bits.pos))
    };
    let (mut out, damage) = decode(data);
    if let Some(at) = damage {
        let (earlier, _) = decode(&data[..at.saturating_sub(1) / PIECE * PIECE]);
        if earlier.len() < out.len() {
            out.pop();
        }
    }
    out
}

/// At most `len` bytes of the stream. A stream that ends early gives what it has.
pub fn inflate(data: &[u8], len: usize) -> Result<Vec<u8>, Damaged> {
    let mut bits = Bits { data, pos: 0, held: 0, count: 0 };
    let mut out = Vec::with_capacity(len);
    match stream(&mut bits, &mut out, len) {
        Err(Stop::Damaged) => Err(Damaged),
        _ => Ok(out),
    }
}
