//! Named Binary Tag codec, as Beta 1.7.3 uses it for level.dat, chunks, players and map data.
//!
//! `Compound` keeps insertion order in memory. When it is written, the entries come out in the
//! order a Java `HashMap` would give them, so uncompressed output is byte-equal to the game's.

use crate::binio::ByteBuf;
use crate::net::inflate::before_damage;
use crate::{MelonError, Result};
use std::io::{Read, Write};

/// Deepest nesting accepted by the reader and writer. Guards the stack against hostile files.
const MAX_DEPTH: usize = 512;

pub const TAG_END: u8 = 0;
pub const TAG_BYTE: u8 = 1;
pub const TAG_SHORT: u8 = 2;
pub const TAG_INT: u8 = 3;
pub const TAG_LONG: u8 = 4;
pub const TAG_FLOAT: u8 = 5;
pub const TAG_DOUBLE: u8 = 6;
pub const TAG_BYTE_ARRAY: u8 = 7;
pub const TAG_STRING: u8 = 8;
pub const TAG_LIST: u8 = 9;
pub const TAG_COMPOUND: u8 = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum NbtTag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    /// `element_type` is what was read from the file. The writer ignores it: it uses the type of
    /// the first item, or `TAG_BYTE` for an empty list, like the game.
    List { element_type: u8, items: Vec<NbtTag> },
    Compound(Compound),
}

impl NbtTag {
    pub fn type_id(&self) -> u8 {
        match self {
            NbtTag::End => TAG_END,
            NbtTag::Byte(_) => TAG_BYTE,
            NbtTag::Short(_) => TAG_SHORT,
            NbtTag::Int(_) => TAG_INT,
            NbtTag::Long(_) => TAG_LONG,
            NbtTag::Float(_) => TAG_FLOAT,
            NbtTag::Double(_) => TAG_DOUBLE,
            NbtTag::ByteArray(_) => TAG_BYTE_ARRAY,
            NbtTag::String(_) => TAG_STRING,
            NbtTag::List { .. } => TAG_LIST,
            NbtTag::Compound(_) => TAG_COMPOUND,
        }
    }

    pub fn list(items: Vec<NbtTag>) -> Self {
        let element_type = items.first().map_or(TAG_BYTE, NbtTag::type_id);
        NbtTag::List { element_type, items }
    }

    pub fn as_compound(&self) -> Option<&Compound> {
        if let NbtTag::Compound(c) = self { Some(c) } else { None }
    }
    pub fn as_compound_mut(&mut self) -> Option<&mut Compound> {
        if let NbtTag::Compound(c) = self { Some(c) } else { None }
    }
}

macro_rules! tag_from {
    ($($ty:ty => $variant:ident),* $(,)?) => {
        $(impl From<$ty> for NbtTag { fn from(v: $ty) -> Self { NbtTag::$variant(v.into()) } })*
    };
}
tag_from! {
    i8 => Byte, i16 => Short, i32 => Int, i64 => Long, f32 => Float, f64 => Double,
    Vec<u8> => ByteArray, String => String, &str => String, Compound => Compound,
}
impl From<bool> for NbtTag {
    fn from(v: bool) -> Self { NbtTag::Byte(v as i8) }
}
impl From<Vec<NbtTag>> for NbtTag {
    fn from(v: Vec<NbtTag>) -> Self { NbtTag::list(v) }
}

impl<const N: usize> From<[(String, NbtTag); N]> for Compound {
    fn from(entries: [(String, NbtTag); N]) -> Self {
        let mut out = Self::new();
        out.extend(entries);
        out
    }
}

impl Extend<(String, NbtTag)> for Compound {
    fn extend<I: IntoIterator<Item = (String, NbtTag)>>(&mut self, entries: I) {
        for (name, tag) in entries { self.insert(name, tag); }
    }
}

/// String-keyed tag map. Small, so lookups scan.
#[derive(Debug, Clone, Default)]
pub struct Compound {
    entries: Vec<(String, NbtTag)>,
}

impl Compound {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &NbtTag)> { self.entries.iter().map(|(k, v)| (k, v)) }
    pub fn contains_key(&self, name: &str) -> bool { self.get(name).is_some() }

    pub fn get(&self, name: &str) -> Option<&NbtTag> {
        self.entries.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut NbtTag> {
        self.entries.iter_mut().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Replaces the value in place when the key exists, like `HashMap.put`.
    pub fn insert(&mut self, name: String, tag: NbtTag) -> Option<NbtTag> {
        if let Some(old) = self.get_mut(&name) { return Some(std::mem::replace(old, tag)); }
        self.entries.push((name, tag));
        None
    }
    pub fn remove(&mut self, name: &str) -> Option<NbtTag> {
        let i = self.entries.iter().position(|(k, _)| k == name)?;
        Some(self.entries.remove(i).1)
    }
    pub fn put(&mut self, name: &str, value: impl Into<NbtTag>) {
        self.insert(name.to_string(), value.into());
    }

    // Typed reads follow the game: a missing key gives the zero value, a key of another type is an
    // error (the game throws ClassCastException there).
    pub fn byte(&self, name: &str) -> Result<i8> {
        match self.get(name) { None => Ok(0), Some(NbtTag::Byte(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn bool(&self, name: &str) -> Result<bool> { Ok(self.byte(name)? != 0) }
    pub fn short(&self, name: &str) -> Result<i16> {
        match self.get(name) { None => Ok(0), Some(NbtTag::Short(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn int(&self, name: &str) -> Result<i32> {
        match self.get(name) { None => Ok(0), Some(NbtTag::Int(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn long(&self, name: &str) -> Result<i64> {
        match self.get(name) { None => Ok(0), Some(NbtTag::Long(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn float(&self, name: &str) -> Result<f32> {
        match self.get(name) { None => Ok(0.0), Some(NbtTag::Float(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn double(&self, name: &str) -> Result<f64> {
        match self.get(name) { None => Ok(0.0), Some(NbtTag::Double(v)) => Ok(*v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn string(&self, name: &str) -> Result<&str> {
        match self.get(name) { None => Ok(""), Some(NbtTag::String(v)) => Ok(v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn bytes(&self, name: &str) -> Result<&[u8]> {
        match self.get(name) { None => Ok(&[]), Some(NbtTag::ByteArray(v)) => Ok(v), Some(t) => Err(wrong_type(name, t)) }
    }
    pub fn list(&self, name: &str) -> Result<&[NbtTag]> {
        match self.get(name) { None => Ok(&[]), Some(NbtTag::List { items, .. }) => Ok(items), Some(t) => Err(wrong_type(name, t)) }
    }
    /// `None` when missing. The game substitutes an empty compound, so callers usually want
    /// `compound(..)?.unwrap_or(&EMPTY)`.
    pub fn compound(&self, name: &str) -> Result<Option<&Compound>> {
        match self.get(name) { None => Ok(None), Some(NbtTag::Compound(v)) => Ok(Some(v)), Some(t) => Err(wrong_type(name, t)) }
    }
}

/// Order does not matter for equality.
impl PartialEq for Compound {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

fn wrong_type(name: &str, tag: &NbtTag) -> MelonError {
    MelonError::Parse(format!("NBT tag '{name}' has unexpected type {}", tag.type_id()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedTag {
    pub name: String,
    pub tag: NbtTag,
}

impl NamedTag {
    pub fn new(name: impl Into<String>, tag: NbtTag) -> Self { Self { name: name.into(), tag } }
    /// An unnamed root compound, the form of every file the game writes.
    pub fn root(compound: Compound) -> Self { Self::new("", NbtTag::Compound(compound)) }
    pub fn into_compound(self) -> Result<Compound> {
        match self.tag {
            NbtTag::Compound(c) => Ok(c),
            _ => Err(MelonError::Parse("Root tag must be a named compound tag".into())),
        }
    }
}

// ---- writing ----

pub fn write_named(buf: &mut ByteBuf, named: &NamedTag) -> Result<()> {
    write_entry(buf, &named.name, &named.tag, 0)
}

fn write_entry(buf: &mut ByteBuf, name: &str, tag: &NbtTag, depth: usize) -> Result<()> {
    buf.write_u8(tag.type_id());
    if tag.type_id() == TAG_END { return Ok(()); }
    buf.write_java_utf(name)?;
    write_payload(buf, tag, depth)
}

fn write_payload(buf: &mut ByteBuf, tag: &NbtTag, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH { return Err(MelonError::Parse("NBT nested too deeply".into())); }
    match tag {
        NbtTag::End => {}
        NbtTag::Byte(v) => buf.write_i8(*v),
        NbtTag::Short(v) => buf.write_i16(*v),
        NbtTag::Int(v) => buf.write_i32(*v),
        NbtTag::Long(v) => buf.write_i64(*v),
        NbtTag::Float(v) => buf.write_f32(*v),
        NbtTag::Double(v) => buf.write_f64(*v),
        NbtTag::ByteArray(v) => {
            buf.write_i32(v.len() as i32);
            buf.write_bytes(v);
        }
        NbtTag::String(v) => buf.write_java_utf(v)?,
        NbtTag::List { items, .. } => {
            let element = items.first().map_or(TAG_BYTE, NbtTag::type_id);
            buf.write_u8(element);
            buf.write_i32(items.len() as i32);
            for item in items {
                if item.type_id() != element {
                    return Err(MelonError::Parse(format!("NBT list mixes types {element} and {}", item.type_id())));
                }
                write_payload(buf, item, depth + 1)?;
            }
        }
        NbtTag::Compound(c) => {
            for i in java_hash_order(c.entries.iter().map(|(k, _)| k.as_str())) {
                let (name, value) = &c.entries[i];
                write_entry(buf, name, value, depth + 1)?;
            }
            buf.write_u8(TAG_END);
        }
    }
    Ok(())
}

/// `String.hashCode`: over UTF-16 units, wrapping.
pub fn java_string_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(u as i32))
}

/// Positions of `keys` in the order `java.util.HashMap` iterates them after inserting each in turn
/// (Java 8 and later: spread hash, order-keeping resize).
pub fn java_hash_order<'a>(keys: impl Iterator<Item = &'a str>) -> Vec<usize> {
    let mut capacity = 16usize;
    let mut buckets: Vec<Vec<(usize, u32)>> = vec![Vec::new(); capacity];
    for (i, key) in keys.enumerate() {
        let h = java_string_hash(key) as u32;
        let h = h ^ (h >> 16);
        let slot = &mut buckets[h as usize & (capacity - 1)];
        slot.push((i, h));
        // An overfull bucket in a small table grows the table; so does passing the load factor.
        if slot.len() > 8 && capacity < 64 { grow(&mut buckets, &mut capacity); }
        if (i + 1) * 4 > capacity * 3 { grow(&mut buckets, &mut capacity); }
    }
    return buckets.into_iter().flatten().map(|(i, _)| i).collect();

    fn grow(buckets: &mut Vec<Vec<(usize, u32)>>, capacity: &mut usize) {
        *capacity *= 2;
        let mut next = vec![Vec::new(); *capacity];
        for entry in buckets.drain(..).flatten() { next[entry.1 as usize & (*capacity - 1)].push(entry); }
        *buckets = next;
    }
}

// ---- reading ----

pub fn read_named(buf: &mut ByteBuf) -> Result<NamedTag> {
    let ty = buf.read_u8()?;
    if ty == TAG_END { return Ok(NamedTag::new("", NbtTag::End)); }
    let name = buf.read_java_utf()?;
    Ok(NamedTag { name, tag: read_payload(buf, ty, 0)? })
}

fn read_payload(buf: &mut ByteBuf, ty: u8, depth: usize) -> Result<NbtTag> {
    if depth > MAX_DEPTH { return Err(MelonError::Parse("NBT nested too deeply".into())); }
    Ok(match ty {
        TAG_END => NbtTag::End,
        TAG_BYTE => NbtTag::Byte(buf.read_i8()?),
        TAG_SHORT => NbtTag::Short(buf.read_i16()?),
        TAG_INT => NbtTag::Int(buf.read_i32()?),
        TAG_LONG => NbtTag::Long(buf.read_i64()?),
        TAG_FLOAT => NbtTag::Float(buf.read_f32()?),
        TAG_DOUBLE => NbtTag::Double(buf.read_f64()?),
        TAG_BYTE_ARRAY => {
            let len = read_len(buf)?;
            NbtTag::ByteArray(buf.read_bytes(len)?)
        }
        TAG_STRING => NbtTag::String(buf.read_java_utf()?),
        TAG_LIST => {
            let element_type = buf.read_u8()?;
            // A negative count is an empty list to the game's `i < count` loop.
            let len = buf.read_i32()?.max(0) as usize;
            if element_type == TAG_END && len > buf.remaining() {
                return Err(MelonError::Parse(format!("NBT list of {len} end tags")));
            }
            let mut items = Vec::with_capacity(len.min(buf.remaining()));
            for _ in 0..len { items.push(read_payload(buf, element_type, depth + 1)?); }
            NbtTag::List { element_type, items }
        }
        TAG_COMPOUND => {
            let mut c = Compound::new();
            loop {
                let ty = buf.read_u8()?;
                if ty == TAG_END { break; }
                let name = buf.read_java_utf()?;
                let value = read_payload(buf, ty, depth + 1)?;
                c.insert(name, value);
            }
            NbtTag::Compound(c)
        }
        other => return Err(MelonError::Parse(format!("unknown NBT tag type {other}"))),
    })
}

fn read_len(buf: &mut ByteBuf) -> Result<usize> {
    let len = buf.read_i32()?;
    if len < 0 || len as usize > buf.remaining() {
        return Err(MelonError::Parse(format!("bad NBT array length {len}")));
    }
    Ok(len as usize)
}

// ---- whole documents ----

pub fn to_bytes(root: &Compound) -> Result<Vec<u8>> {
    let mut buf = ByteBuf::new();
    buf.write_u8(TAG_COMPOUND);
    buf.write_java_utf("")?;
    // Same bytes as `write_named(NamedTag::root(..))` without cloning the tree.
    for i in java_hash_order(root.entries.iter().map(|(k, _)| k.as_str())) {
        let (name, value) = &root.entries[i];
        write_entry(&mut buf, name, value, 1)?;
    }
    buf.write_u8(TAG_END);
    Ok(buf.into_inner())
}

pub fn from_bytes(data: Vec<u8>) -> Result<Compound> {
    read_named(&mut ByteBuf::from_vec(data))?.into_compound()
}

pub fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// The whole content. Fails when the end is missing or the checksum is wrong.
pub fn gunzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(data).read_to_end(&mut out)?;
    Ok(out)
}

pub fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// The content, or as much of a damaged one as the game gets to see. It reads tags straight from the stream and
/// stops at the last end tag, so damage after that does not matter: let the tag reader decide.
pub fn inflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match flate2::read::ZlibDecoder::new(data).read_to_end(&mut out) {
        Ok(_) => Ok(out),
        Err(e) => some_or(before_damage(data, false), e),
    }
}

/// [`gunzip`] with the leniency of [`inflate`].
pub fn gunzip_for_tags(data: &[u8]) -> Result<Vec<u8>> {
    gunzip(data).or_else(|e| {
        let decoder = flate2::bufread::GzDecoder::new(data);
        if decoder.header().is_none() { return Err(e); }
        some_or(before_damage(decoder.into_inner(), true), e)
    })
}

fn some_or(out: Vec<u8>, e: impl Into<MelonError>) -> Result<Vec<u8>> { if out.is_empty() { Err(e.into()) } else { Ok(out) } }

pub fn write_gzip(named: &NamedTag) -> Result<Vec<u8>> {
    let mut buf = ByteBuf::new();
    write_named(&mut buf, named)?;
    gzip(buf.as_slice())
}

pub fn read_gzip(data: &[u8]) -> Result<NamedTag> {
    read_named(&mut ByteBuf::from_vec(gunzip_for_tags(data)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_after_the_last_tag_does_not_matter() {
        let mut c = Compound::new();
        c.put("s", "all of it");
        let bytes = to_bytes(&c).unwrap();
        let (zlib, gz) = (deflate(&bytes).unwrap(), gzip(&bytes).unwrap());
        let read = |data: Result<Vec<u8>>| data.and_then(from_bytes).ok();
        // Without its checksum, and with a wrong one.
        assert_eq!(read(inflate(&zlib[..zlib.len() - 4])), Some(c.clone()));
        assert_eq!(read_gzip(&gz[..gz.len() - 8]).unwrap().into_compound().unwrap(), c);
        let mut wrong = gz.clone();
        wrong[gz.len() - 8] ^= 1;
        assert_eq!(read_gzip(&wrong).unwrap().into_compound().unwrap(), c);
        assert!(gunzip(&wrong).is_err());
        // The checksum of a zlib stream is looked at before the last tag is handed out.
        let mut wrong = zlib.clone();
        *wrong.last_mut().unwrap() ^= 1;
        assert_eq!(read(inflate(&wrong)), None);
        assert_eq!(read(inflate(&zlib[..zlib.len() / 2])), None);
    }

    #[test]
    fn every_type_survives_a_round_trip() {
        let mut inner = Compound::new();
        inner.put("s", "caf\u{e9} \u{1F600} \0");
        let mut c = Compound::new();
        c.put("b", -3i8);
        c.put("sh", i16::MIN);
        c.put("i", 7i32);
        c.put("l", i64::MIN);
        c.put("f", 1.5f32);
        c.put("d", -0.25f64);
        c.put("bytes", vec![0u8, 255, 3]);
        c.put("list", vec![NbtTag::from(inner.clone()), NbtTag::from(inner)]);
        c.put("flag", true);
        assert_eq!(from_bytes(to_bytes(&c).unwrap()).unwrap(), c);
        assert_eq!(read_gzip(&write_gzip(&NamedTag::root(c.clone())).unwrap()).unwrap().into_compound().unwrap(), c);
    }

    #[test]
    fn empty_list_is_written_as_bytes() {
        let mut c = Compound::new();
        c.insert("e".into(), NbtTag::List { element_type: TAG_COMPOUND, items: vec![] });
        assert_eq!(to_bytes(&c).unwrap(), [10, 0, 0, 9, 0, 1, b'e', 1, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn typed_reads_default_when_missing_and_fail_on_wrong_type() {
        let mut c = Compound::new();
        c.put("x", 5i32);
        assert_eq!(c.short("missing").unwrap(), 0);
        assert_eq!(c.string("missing").unwrap(), "");
        assert_eq!(c.int("x").unwrap(), 5);
        assert!(c.short("x").is_err());
    }

    #[test]
    fn hostile_input_is_an_error_not_a_crash() {
        assert!(from_bytes(vec![10, 0, 0, 7, 0, 1, b'a', 0x7F, 0xFF, 0xFF, 0xFF]).is_err());
        assert!(from_bytes(vec![10, 0, 0, 9, 0, 1, b'a', 0, 0x7F, 0xFF, 0xFF, 0xFF, 0]).is_err());
        let mut deep = vec![10, 0, 0];
        for _ in 0..5000 { deep.extend([10, 0, 0]); }
        assert!(from_bytes(deep).is_err());
    }
}
