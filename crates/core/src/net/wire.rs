//! Primitive wire types of protocol 14: big-endian numbers, UTF-16 strings, item stacks and entity metadata.
//!
//! Decoding works on a borrowed slice and reports [`WireError::Incomplete`] when the slice ends early, so a
//! streaming caller can keep the bytes and try again later.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// The value needs at least this many bytes counted from the start of the slice.
    Incomplete(usize),
    /// The bytes can never become a valid packet. The game drops the connection in this case.
    Malformed(String),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::Incomplete(n) => write!(f, "incomplete packet, {n} bytes needed"),
            WireError::Malformed(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for WireError {}

pub type WireResult<T> = std::result::Result<T, WireError>;

pub fn malformed<T>(message: impl Into<String>) -> WireResult<T> {
    Err(WireError::Malformed(message.into()))
}

/// Java strings may hold half of a surrogate pair, a Rust `String` may not. Such a unit becomes a character from the
/// last 2048 code points of the private use planes, and turns back into the same unit when it is sent.
const LONE_SURROGATES: u32 = 0x10F800;

pub fn text_from_units(units: impl IntoIterator<Item = u16>) -> String {
    char::decode_utf16(units)
        .map(|c| {
            c.unwrap_or_else(|e| {
                let index = e.unpaired_surrogate() as u32 - 0xD800;
                char::from_u32(LONE_SURROGATES + index).unwrap_or(char::REPLACEMENT_CHARACTER)
            })
        })
        .collect()
}

/// UTF-16 units of `text` as Java would hold them.
pub fn units(text: &str) -> impl Iterator<Item = u16> + '_ {
    text.chars().flat_map(|c| {
        let mut pair = [0u16; 2];
        let n = if c as u32 >= LONE_SURROGATES {
            pair[0] = (c as u32 - LONE_SURROGATES + 0xD800) as u16;
            1
        } else {
            c.encode_utf16(&mut pair).len()
        };
        pair.into_iter().take(n)
    })
}

/// Cursor over received bytes.
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

macro_rules! read_numbers {
    ($($name:ident: $ty:ty),*) => {$(
        pub fn $name(&mut self) -> WireResult<$ty> {
            const N: usize = std::mem::size_of::<$ty>();
            let mut raw = [0u8; N];
            raw.copy_from_slice(self.bytes(N)?);
            Ok(<$ty>::from_be_bytes(raw))
        }
    )*};
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn bytes(&mut self, n: usize) -> WireResult<&'a [u8]> {
        let end = self.pos + n;
        if end > self.data.len() {
            return Err(WireError::Incomplete(end));
        }
        let out = &self.data[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    read_numbers!(u8: u8, i8: i8, i16: i16, i32: i32, i64: i64, f32: f32, f64: f64);

    /// Any nonzero byte is true.
    pub fn bool(&mut self) -> WireResult<bool> {
        Ok(self.u8()? != 0)
    }

    /// Length-prefixed UTF-16 text. `max` counts UTF-16 units.
    pub fn string(&mut self, max: usize) -> WireResult<String> {
        let len = self.i16()?;
        if len as i32 > max as i32 {
            return malformed(format!(
                "Received string length longer than maximum allowed ({len} > {max})"
            ));
        }
        if len < 0 {
            return malformed("Received string length is less than zero! Weird string!");
        }
        let raw = self.bytes(len as usize * 2)?;
        Ok(text_from_units(raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]))))
    }

    /// Java's modified UTF-8 with a byte-length prefix. Only the window title uses it.
    pub fn java_utf(&mut self) -> WireResult<String> {
        let len = self.i16()? as u16 as usize;
        let raw = self.bytes(len)?;
        let mut units = Vec::with_capacity(len);
        let mut i = 0;
        let cont = |i: usize| match raw.get(i) {
            Some(b) if b & 0xC0 == 0x80 => Ok((b & 0x3F) as u16),
            _ => malformed("malformed modified UTF-8"),
        };
        while i < raw.len() {
            let b = raw[i];
            match b >> 4 {
                0..=7 => {
                    units.push(b as u16);
                    i += 1;
                }
                12 | 13 => {
                    units.push(((b & 0x1F) as u16) << 6 | cont(i + 1)?);
                    i += 2;
                }
                14 => {
                    units.push(((b & 0x0F) as u16) << 12 | cont(i + 1)? << 6 | cont(i + 2)?);
                    i += 3;
                }
                _ => return malformed("malformed modified UTF-8"),
            }
        }
        Ok(text_from_units(units))
    }

    /// A stack, or `None` when the ID is negative.
    pub fn item(&mut self) -> WireResult<Option<WireItem>> {
        let id = self.i16()?;
        if id < 0 {
            return Ok(None);
        }
        Ok(Some(WireItem { id, count: self.i8()?, damage: self.i16()? }))
    }

    pub fn metadata(&mut self) -> WireResult<Metadata> {
        let mut out = Vec::new();
        loop {
            let head = self.u8()?;
            if head == META_END {
                return Ok(out);
            }
            let value = match head >> 5 {
                0 => MetaValue::Byte(self.i8()?),
                1 => MetaValue::Short(self.i16()?),
                2 => MetaValue::Int(self.i32()?),
                3 => MetaValue::Float(self.f32()?),
                4 => MetaValue::Text(self.string(64)?),
                5 => MetaValue::Item(WireItem { id: self.i16()?, count: self.i8()?, damage: self.i16()? }),
                6 => MetaValue::Position(self.i32()?, self.i32()?, self.i32()?),
                _ => return malformed("unknown metadata type 7"),
            };
            if out.len() == META_LIMIT {
                return malformed("Too many entity values");
            }
            out.push((head & 31, value));
        }
    }
}

/// Item stack as it travels on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WireItem {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
}

impl WireItem {
    pub fn new(id: i16, count: i8, damage: i16) -> Self {
        Self { id, count, damage }
    }
}

/// One watched entity value.
#[derive(Debug, Clone, PartialEq)]
pub enum MetaValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Text(String),
    Item(WireItem),
    Position(i32, i32, i32),
}

/// Watched values with their index (0 to 31), in wire order.
pub type Metadata = Vec<(u8, MetaValue)>;

const META_END: u8 = 127;
/// There are 32 indexes, so a longer list repeats itself. Beta reads on until its memory is full.
const META_LIMIT: usize = 256;

impl From<crate::item::ItemStack> for WireItem {
    fn from(s: crate::item::ItemStack) -> Self {
        Self::new(s.id, s.count, s.damage)
    }
}

impl From<WireItem> for crate::item::ItemStack {
    fn from(i: WireItem) -> Self {
        Self::new(i.id, i.count, i.damage)
    }
}

pub fn put_string(out: &mut Vec<u8>, text: &str) -> WireResult<()> {
    let len = units(text).count();
    if len > i16::MAX as usize {
        return malformed("String too big");
    }
    out.extend((len as i16).to_be_bytes());
    for unit in units(text) {
        out.extend(unit.to_be_bytes());
    }
    Ok(())
}

pub fn put_java_utf(out: &mut Vec<u8>, text: &str) -> WireResult<()> {
    let mut body = Vec::with_capacity(text.len());
    for unit in units(text) {
        match unit {
            1..=0x7F => body.push(unit as u8),
            0 | 0x80..=0x7FF => body.extend([0xC0 | (unit >> 6) as u8, 0x80 | (unit & 0x3F) as u8]),
            _ => body.extend([
                0xE0 | (unit >> 12) as u8,
                0x80 | (unit >> 6 & 0x3F) as u8,
                0x80 | (unit & 0x3F) as u8,
            ]),
        }
    }
    if body.len() > u16::MAX as usize {
        return malformed("String too big");
    }
    out.extend((body.len() as u16).to_be_bytes());
    out.extend(body);
    Ok(())
}

pub fn put_item(out: &mut Vec<u8>, item: &Option<WireItem>) {
    match item {
        None => out.extend((-1i16).to_be_bytes()),
        Some(item) => put_stack(out, item),
    }
}

fn put_stack(out: &mut Vec<u8>, item: &WireItem) {
    out.extend(item.id.to_be_bytes());
    out.push(item.count as u8);
    out.extend(item.damage.to_be_bytes());
}

pub fn put_metadata(out: &mut Vec<u8>, metadata: &Metadata) -> WireResult<()> {
    for (index, value) in metadata {
        if *index > 31 {
            return malformed(format!("Data value id is too big with {index}! (Max is 31)"));
        }
        let kind: u8 = match value {
            MetaValue::Byte(_) => 0,
            MetaValue::Short(_) => 1,
            MetaValue::Int(_) => 2,
            MetaValue::Float(_) => 3,
            MetaValue::Text(_) => 4,
            MetaValue::Item(_) => 5,
            MetaValue::Position(..) => 6,
        };
        out.push(kind << 5 | index);
        match value {
            MetaValue::Byte(v) => out.push(*v as u8),
            MetaValue::Short(v) => out.extend(v.to_be_bytes()),
            MetaValue::Int(v) => out.extend(v.to_be_bytes()),
            MetaValue::Float(v) => out.extend(v.to_be_bytes()),
            MetaValue::Text(v) => put_string(out, v)?,
            MetaValue::Item(v) => put_stack(out, v),
            MetaValue::Position(x, y, z) => {
                for v in [x, y, z] {
                    out.extend(v.to_be_bytes());
                }
            }
        }
    }
    out.push(META_END);
    Ok(())
}
