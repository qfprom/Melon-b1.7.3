use crate::binio::ByteBuf;
use crate::{MelonError, Result};
use std::collections::BTreeMap;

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
    List { element_type: u8, items: Vec<NbtTag> },
    Compound(BTreeMap<String, NbtTag>),
}

impl NbtTag {
    pub fn type_id(&self) -> u8 {
        match self {
            NbtTag::End => 0,
            NbtTag::Byte(_) => 1,
            NbtTag::Short(_) => 2,
            NbtTag::Int(_) => 3,
            NbtTag::Long(_) => 4,
            NbtTag::Float(_) => 5,
            NbtTag::Double(_) => 6,
            NbtTag::ByteArray(_) => 7,
            NbtTag::String(_) => 8,
            NbtTag::List { .. } => 9,
            NbtTag::Compound(_) => 10,
        }
    }

    pub fn as_compound(&self) -> Option<&BTreeMap<String, NbtTag>> {
        match self { NbtTag::Compound(m) => Some(m), _ => None }
    }
    pub fn as_compound_mut(&mut self) -> Option<&mut BTreeMap<String, NbtTag>> {
        match self { NbtTag::Compound(m) => Some(m), _ => None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedTag {
    pub name: String,
    pub tag: NbtTag,
}

impl NamedTag {
    pub fn new(name: impl Into<String>, tag: NbtTag) -> Self { Self { name: name.into(), tag } }
}

pub fn write_named(buf: &mut ByteBuf, named: &NamedTag) -> Result<()> {
    let id = named.tag.type_id();
    buf.write_u8(id);
    if id == 0 { return Ok(()); }
    buf.write_java_utf(&named.name)?;
    write_payload(buf, &named.tag)
}

pub fn read_named(buf: &mut ByteBuf) -> Result<NamedTag> {
    let id = buf.read_u8()?;
    if id == 0 {
        return Ok(NamedTag::new("", NbtTag::End));
    }
    let name = buf.read_java_utf()?;
    let tag = read_payload(buf, id)?;
    Ok(NamedTag { name, tag })
}

pub fn write_gzip(named: &NamedTag) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut raw = ByteBuf::new();
    write_named(&mut raw, named)?;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(raw.as_slice()).map_err(|e| crate::MelonError::Message(format!("gzip write failed: {e}")))?;
    enc.finish().map_err(|e| crate::MelonError::Message(format!("gzip finish failed: {e}")))
}

pub fn read_gzip(data: &[u8]) -> Result<NamedTag> {
    use std::io::Read;
    let mut dec = flate2::read::GzDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).map_err(|e| crate::MelonError::Message(format!("gzip read failed: {e}")))?;
    let mut buf = ByteBuf::from_vec(out);
    read_named(&mut buf)
}

fn write_payload(buf: &mut ByteBuf, tag: &NbtTag) -> Result<()> {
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
        NbtTag::List { element_type, items } => {
            buf.write_u8(*element_type);
            buf.write_i32(items.len() as i32);
            for item in items {
                if item.type_id() != *element_type {
                    return Err(MelonError::Parse(format!("NBT list element type mismatch: expected {}, got {}", element_type, item.type_id())));
                }
                write_payload(buf, item)?;
            }
        }
        NbtTag::Compound(map) => {
            for (k, v) in map {
                buf.write_u8(v.type_id());
                if v.type_id() == 0 { continue; }
                buf.write_java_utf(k)?;
                write_payload(buf, v)?;
            }
            buf.write_u8(0); // TAG_End
        }
    }
    Ok(())
}

fn read_payload(buf: &mut ByteBuf, id: u8) -> Result<NbtTag> {
    Ok(match id {
        0 => NbtTag::End,
        1 => NbtTag::Byte(buf.read_i8()?),
        2 => NbtTag::Short(buf.read_i16()?),
        3 => NbtTag::Int(buf.read_i32()?),
        4 => NbtTag::Long(buf.read_i64()?),
        5 => NbtTag::Float(buf.read_f32()?),
        6 => NbtTag::Double(buf.read_f64()?),
        7 => {
            let len = buf.read_i32()?;
            if len < 0 { return Err(MelonError::Parse(format!("negative byte array length: {len}"))); }
            NbtTag::ByteArray(buf.read_bytes(len as usize)?)
        }
        8 => NbtTag::String(buf.read_java_utf()?),
        9 => {
            let element_type = buf.read_u8()?;
            let len = buf.read_i32()?;
            if len < 0 { return Err(MelonError::Parse(format!("negative list length: {len}"))); }
            let mut items = Vec::with_capacity(len as usize);
            for _ in 0..len {
                items.push(read_payload(buf, element_type)?);
            }
            NbtTag::List { element_type, items }
        }
        10 => {
            let mut map = BTreeMap::new();
            loop {
                let tid = buf.read_u8()?;
                if tid == 0 { break; }
                let name = buf.read_java_utf()?;
                let tag = read_payload(buf, tid)?;
                map.insert(name, tag);
            }
            NbtTag::Compound(map)
        }
        _ => return Err(MelonError::Parse(format!("unknown NBT tag type: {id}"))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_compound_tag() {
        let mut root = BTreeMap::new();
        root.insert("byte".into(), NbtTag::Byte(-5));
        root.insert("short".into(), NbtTag::Short(1234));
        root.insert("int".into(), NbtTag::Int(-123456));
        root.insert("long".into(), NbtTag::Long(1234567890123));
        root.insert("float".into(), NbtTag::Float(1.5));
        root.insert("double".into(), NbtTag::Double(-2.25));
        root.insert("string".into(), NbtTag::String("hello".into()));
        root.insert("bytes".into(), NbtTag::ByteArray(vec![1,2,3,255]));
        root.insert("list".into(), NbtTag::List { element_type: 3, items: vec![NbtTag::Int(1), NbtTag::Int(2)] });
        let mut nested = BTreeMap::new();
        nested.insert("x".into(), NbtTag::Int(42));
        root.insert("nested".into(), NbtTag::Compound(nested));

        let named = NamedTag::new("root", NbtTag::Compound(root));
        let mut buf = ByteBuf::new();
        write_named(&mut buf, &named).unwrap();
        let mut r = ByteBuf::from_vec(buf.into_inner());
        let decoded = read_named(&mut r).unwrap();
        assert_eq!(decoded, named);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn end_tag_roundtrip() {
        let named = NamedTag::new("", NbtTag::End);
        let mut buf = ByteBuf::new();
        write_named(&mut buf, &named).unwrap();
        let mut r = ByteBuf::from_vec(buf.into_inner());
        let decoded = read_named(&mut r).unwrap();
        assert_eq!(decoded.tag, NbtTag::End);
    }

    #[test]
    fn gzip_roundtrip() {
        let mut root = BTreeMap::new();
        root.insert("hello".into(), NbtTag::String("world".into()));
        let named = NamedTag::new("root", NbtTag::Compound(root));
        let gz = write_gzip(&named).unwrap();
        let decoded = read_gzip(&gz).unwrap();
        assert_eq!(decoded, named);
    }
}
