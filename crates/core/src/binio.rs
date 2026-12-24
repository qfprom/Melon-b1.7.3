use crate::{MelonError, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ByteBuf {
    data: Vec<u8>,
    pos: usize,
}

impl ByteBuf {
    pub fn new() -> Self { Self { data: Vec::new(), pos: 0 } }
    pub fn from_vec(data: Vec<u8>) -> Self { Self { data, pos: 0 } }
    pub fn into_inner(self) -> Vec<u8> { self.data }
    pub fn as_slice(&self) -> &[u8] { &self.data }
    pub fn len(&self) -> usize { self.data.len() }
    pub fn is_empty(&self) -> bool { self.data.is_empty() }
    pub fn remaining(&self) -> usize { self.data.len().saturating_sub(self.pos) }
    pub fn position(&self) -> usize { self.pos }
    pub fn set_position(&mut self, pos: usize) { self.pos = pos; }

    fn ensure(&self, n: usize) -> Result<()> {
        if self.remaining() < n {
            return Err(MelonError::Parse(format!("unexpected EOF: need {} bytes, have {}", n, self.remaining())));
        }
        Ok(())
    }

    pub fn write_u8(&mut self, v: u8) { self.data.push(v); }
    pub fn write_i8(&mut self, v: i8) { self.write_u8(v as u8); }
    pub fn write_bool(&mut self, v: bool) { self.write_u8(if v { 1 } else { 0 }); }

    pub fn write_u16(&mut self, v: u16) { self.data.extend_from_slice(&v.to_be_bytes()); }
    pub fn write_i16(&mut self, v: i16) { self.write_u16(v as u16); }
    pub fn write_i32(&mut self, v: i32) { self.data.extend_from_slice(&v.to_be_bytes()); }
    pub fn write_i64(&mut self, v: i64) { self.data.extend_from_slice(&v.to_be_bytes()); }
    pub fn write_f32(&mut self, v: f32) { self.data.extend_from_slice(&v.to_be_bytes()); }
    pub fn write_f64(&mut self, v: f64) { self.data.extend_from_slice(&v.to_be_bytes()); }

    pub fn write_bytes(&mut self, bytes: &[u8]) { self.data.extend_from_slice(bytes); }

    /// Beta/Java writeUTF: u16 byte length followed by modified UTF-8 bytes.
    pub fn write_java_utf(&mut self, s: &str) -> Result<()> {
        let encoded = encode_java_modified_utf8(s);
        if encoded.len() > u16::MAX as usize {
            return Err(MelonError::Parse(format!("string too long for Java UTF: {} bytes", encoded.len())));
        }
        self.write_u16(encoded.len() as u16);
        self.write_bytes(&encoded);
        Ok(())
    }

    pub fn read_u8(&mut self) -> Result<u8> { self.ensure(1)?; let v = self.data[self.pos]; self.pos += 1; Ok(v) }
    pub fn read_i8(&mut self) -> Result<i8> { Ok(self.read_u8()? as i8) }
    pub fn read_bool(&mut self) -> Result<bool> { Ok(self.read_u8()? != 0) }

    pub fn read_u16(&mut self) -> Result<u16> {
        self.ensure(2)?; let mut b=[0u8;2]; b.copy_from_slice(&self.data[self.pos..self.pos+2]); self.pos+=2; Ok(u16::from_be_bytes(b))
    }
    pub fn read_i16(&mut self) -> Result<i16> { Ok(self.read_u16()? as i16) }
    pub fn read_i32(&mut self) -> Result<i32> {
        self.ensure(4)?; let mut b=[0u8;4]; b.copy_from_slice(&self.data[self.pos..self.pos+4]); self.pos+=4; Ok(i32::from_be_bytes(b))
    }
    pub fn read_i64(&mut self) -> Result<i64> {
        self.ensure(8)?; let mut b=[0u8;8]; b.copy_from_slice(&self.data[self.pos..self.pos+8]); self.pos+=8; Ok(i64::from_be_bytes(b))
    }
    pub fn read_f32(&mut self) -> Result<f32> {
        self.ensure(4)?; let mut b=[0u8;4]; b.copy_from_slice(&self.data[self.pos..self.pos+4]); self.pos+=4; Ok(f32::from_be_bytes(b))
    }
    pub fn read_f64(&mut self) -> Result<f64> {
        self.ensure(8)?; let mut b=[0u8;8]; b.copy_from_slice(&self.data[self.pos..self.pos+8]); self.pos+=8; Ok(f64::from_be_bytes(b))
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<Vec<u8>> {
        self.ensure(n)?; let b = self.data[self.pos..self.pos+n].to_vec(); self.pos += n; Ok(b)
    }

    pub fn read_java_utf(&mut self) -> Result<String> {
        let len = self.read_u16()? as usize;
        let bytes = self.read_bytes(len)?;
        decode_java_modified_utf8(&bytes)
    }

    /// Beta Packet.readString: reads UTF and enforces a max character length.
    pub fn read_java_utf_max(&mut self, max_chars: usize) -> Result<String> {
        let s = self.read_java_utf()?;
        if s.chars().count() > max_chars {
            return Err(MelonError::Parse(format!("string longer than max {} chars", max_chars)));
        }
        Ok(s)
    }

    /// Beta 1.7.3 packet string: u16 char count, then each char as u16 (Java writeChar).
    pub fn write_b17_string(&mut self, s: &str) -> Result<()> {
        let chars: Vec<u16> = s.encode_utf16().collect();
        if chars.len() > i16::MAX as usize {
            return Err(MelonError::Parse(format!("string too long: {} chars", chars.len())));
        }
        self.write_u16(chars.len() as u16);
        for c in chars { self.write_u16(c); }
        Ok(())
    }

    pub fn read_b17_string(&mut self) -> Result<String> {
        let len = self.read_u16()? as usize;
        let mut chars = Vec::with_capacity(len);
        for _ in 0..len { chars.push(self.read_u16()?); }
        String::from_utf16(&chars).map_err(|e| MelonError::Parse(format!("invalid UTF-16 string: {e}")))
    }

    pub fn read_b17_string_max(&mut self, max_chars: usize) -> Result<String> {
        let len = self.read_u16()? as usize;
        if len > max_chars {
            return Err(MelonError::Parse(format!("string longer than max {} chars", max_chars)));
        }
        let mut chars = Vec::with_capacity(len);
        for _ in 0..len { chars.push(self.read_u16()?); }
        String::from_utf16(&chars).map_err(|e| MelonError::Parse(format!("invalid UTF-16 string: {e}")))
    }
}

/// Encode to Java modified UTF-8 (DataInput/DataOutput format).
/// Differences from standard UTF-8: NUL is encoded as 0xC0 0x80; supplementary chars use surrogate pairs.
pub fn encode_java_modified_utf8(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for ch in s.chars() {
        let code = ch as u32;
        if code == 0 {
            out.extend_from_slice(&[0xC0, 0x80]);
        } else if code <= 0x7F {
            out.push(code as u8);
        } else if code <= 0x7FF {
            out.push((0xC0 | ((code >> 6) & 0x1F)) as u8);
            out.push((0x80 | (code & 0x3F)) as u8);
        } else if code <= 0xFFFF {
            out.push((0xE0 | ((code >> 12) & 0x0F)) as u8);
            out.push((0x80 | ((code >> 6) & 0x3F)) as u8);
            out.push((0x80 | (code & 0x3F)) as u8);
        } else {
            // encode as surrogate pair, each as 3-byte modified UTF-8
            let v = code - 0x10000;
            let high = 0xD800 + ((v >> 10) & 0x3FF);
            let low = 0xDC00 + (v & 0x3FF);
            for u in [high, low] {
                out.push((0xE0 | ((u >> 12) & 0x0F)) as u8);
                out.push((0x80 | ((u >> 6) & 0x3F)) as u8);
                out.push((0x80 | (u & 0x3F)) as u8);
            }
        }
    }
    out
}

/// Accepts exactly what `DataInputStream.readUTF` accepts, including a raw zero byte and overlong forms.
pub fn decode_java_modified_utf8(bytes: &[u8]) -> Result<String> {
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b1 = bytes[i];
        if b1 < 0x80 {
            out.push(b1 as u16);
            i += 1;
        } else if (b1 & 0xE0) == 0xC0 {
            if i + 1 >= bytes.len() { return Err(MelonError::Parse("truncated 2-byte UTF sequence".into())); }
            let b2 = bytes[i+1];
            if (b2 & 0xC0) != 0x80 { return Err(MelonError::Parse("invalid 2-byte UTF continuation".into())); }
            let ch = (((b1 & 0x1F) as u16) << 6) | ((b2 & 0x3F) as u16);
            out.push(ch);
            i += 2;
        } else if (b1 & 0xF0) == 0xE0 {
            if i + 2 >= bytes.len() { return Err(MelonError::Parse("truncated 3-byte UTF sequence".into())); }
            let b2 = bytes[i+1]; let b3 = bytes[i+2];
            if (b2 & 0xC0) != 0x80 || (b3 & 0xC0) != 0x80 { return Err(MelonError::Parse("invalid 3-byte UTF continuation".into())); }
            let ch = (((b1 & 0x0F) as u16) << 12) | (((b2 & 0x3F) as u16) << 6) | ((b3 & 0x3F) as u16);
            out.push(ch);
            i += 3;
        } else {
            return Err(MelonError::Parse(format!("invalid Java modified UTF-8 byte: 0x{b1:02x}")));
        }
    }
    // Java strings may hold unpaired surrogates and Rust strings may not: those become U+FFFD.
    Ok(String::from_utf16_lossy(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_primitives() {
        let mut b = ByteBuf::new();
        b.write_bool(true);
        b.write_i8(-5);
        b.write_u16(0x1234);
        b.write_i16(-1234);
        b.write_i32(-123456);
        b.write_i64(-1234567890123);
        b.write_f32(1.5);
        b.write_f64(-2.25);
        let mut r = ByteBuf::from_vec(b.into_inner());
        assert_eq!(r.read_bool().unwrap(), true);
        assert_eq!(r.read_i8().unwrap(), -5);
        assert_eq!(r.read_u16().unwrap(), 0x1234);
        assert_eq!(r.read_i16().unwrap(), -1234);
        assert_eq!(r.read_i32().unwrap(), -123456);
        assert_eq!(r.read_i64().unwrap(), -1234567890123);
        assert_eq!(r.read_f32().unwrap(), 1.5);
        assert_eq!(r.read_f64().unwrap(), -2.25);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn modified_utf8_edge_cases() {
        assert_eq!(encode_java_modified_utf8("a\0\u{1F600}"), [b'a', 0xC0, 0x80, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
        assert_eq!(decode_java_modified_utf8(&[0, 0xC0, 0x80]).unwrap(), "\0\0");
        assert_eq!(decode_java_modified_utf8(&[0xED, 0xA0, 0xBD]).unwrap(), "\u{FFFD}");
        assert!(decode_java_modified_utf8(&[0xF0, 0x9F, 0x98, 0x80]).is_err());
        assert!(decode_java_modified_utf8(&[0xC3]).is_err());
        assert!(ByteBuf::new().write_java_utf(&"x".repeat(65536)).is_err());
    }

    #[test]
    fn roundtrip_java_utf_ascii_and_unicode() {
        let mut b = ByteBuf::new();
        b.write_java_utf("hello").unwrap();
        b.write_java_utf("Melon b1.7.3 ✓").unwrap();
        b.write_java_utf("").unwrap();
        let mut r = ByteBuf::from_vec(b.into_inner());
        assert_eq!(r.read_java_utf().unwrap(), "hello");
        assert_eq!(r.read_java_utf().unwrap(), "Melon b1.7.3 ✓");
        assert_eq!(r.read_java_utf().unwrap(), "");
        assert_eq!(r.remaining(), 0);
    }
}
