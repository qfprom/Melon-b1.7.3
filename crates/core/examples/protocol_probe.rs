//! Probe for tools/test_protocol_parity.py.
//!
//! Without arguments: decodes `side hex` lines, prints the result, the values and our own encoding.
//! `registry`: prints every packet ID with the sides that accept it.

use melon_core::net::region::decompress;
use melon_core::net::wire::{self, MetaValue, Metadata, WireError, WireItem};
use melon_core::packets::{BlockRecord, Packet, Side};
use std::any::Any;
use std::io::{BufRead, Write};

fn units(text: &str) -> String {
    wire::units(text).fold("s".into(), |s, u| s + &format!("{u:04x}"))
}

fn stack(i: &WireItem) -> String {
    format!("({} {} {})", i.id, i.count, i.damage)
}

fn optional(i: &Option<WireItem>) -> String {
    i.as_ref().map_or("null".into(), stack)
}

fn list(all: impl Iterator<Item = String>) -> String {
    format!("[{}]", all.collect::<Vec<_>>().join(","))
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// The same text that the oracle prints for one value.
fn show(v: &dyn Any) -> String {
    macro_rules! numbers {
        ($($t:ty),*) => { $(if let Some(v) = v.downcast_ref::<$t>() { return v.to_string(); })* };
    }
    numbers!(u8, i8, i16, i32, i64);
    if let Some(v) = v.downcast_ref::<bool>() {
        (*v as u8).to_string()
    } else if let Some(v) = v.downcast_ref::<f32>() {
        format!("f{:x}", v.to_bits())
    } else if let Some(v) = v.downcast_ref::<f64>() {
        format!("d{:x}", v.to_bits())
    } else if let Some(v) = v.downcast_ref::<String>() {
        units(v)
    } else if let Some(v) = v.downcast_ref::<Option<WireItem>>() {
        optional(v)
    } else if let Some(v) = v.downcast_ref::<Vec<Option<WireItem>>>() {
        list(v.iter().map(optional))
    } else if let Some(v) = v.downcast_ref::<[String; 4]>() {
        list(v.iter().map(|s| units(s)))
    } else if let Some(v) = v.downcast_ref::<Vec<u8>>() {
        format!("x{}", hex(v))
    } else if let Some(v) = v.downcast_ref::<Vec<BlockRecord>>() {
        list(v.iter().map(|b| format!("{} {} {}", b.coord, b.block, b.meta)))
    } else if let Some(v) = v.downcast_ref::<Vec<(i8, i8, i8)>>() {
        // The game keeps a set.
        let mut all: Vec<_> = v.iter().map(|(x, y, z)| format!("{x} {y} {z}")).collect();
        all.sort();
        all.dedup();
        list(all.into_iter())
    } else if let Some(v) = v.downcast_ref::<Metadata>() {
        list(v.iter().map(|(index, value)| {
            let (kind, text) = match value {
                MetaValue::Byte(v) => (0, v.to_string()),
                MetaValue::Short(v) => (1, v.to_string()),
                MetaValue::Int(v) => (2, v.to_string()),
                MetaValue::Float(v) => (3, show(v)),
                MetaValue::Text(v) => (4, units(v)),
                MetaValue::Item(v) => (5, stack(v)),
                MetaValue::Position(x, y, z) => (6, format!("<{x} {y} {z}>")),
            };
            format!("{index}:{kind}={text}")
        }))
    } else {
        panic!("field type without a text form")
    }
}

fn values(p: &Packet) -> Result<Vec<String>, WireError> {
    if let Packet::MapChunk { x, y, z, x_size_minus1: a, y_size_minus1: b, z_size_minus1: c, compressed_data } = p {
        let len = (*a as usize + 1) * (*b as usize + 1) * (*c as usize + 1) * 5 / 2;
        let raw = decompress(compressed_data, len)?;
        // Java's Arrays.hashCode.
        let hash = raw.iter().fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32));
        return Ok(vec![x.to_string(), y.to_string(), z.to_string(), a.to_string(), b.to_string(), c.to_string(), format!("z{hash}")]);
    }
    if let Packet::SpawnObject { entity_id, kind, x, y, z, thrown: (thrower, v) } = p {
        return Ok([*entity_id, *kind as i32, *x, *y, *z, *thrower, v[0] as i32, v[1] as i32, v[2] as i32].map(|v| v.to_string()).to_vec());
    }
    Ok(p.fields().iter().map(|(_, v)| show(*v)).collect())
}

fn main() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    if std::env::args().nth(1).as_deref() == Some("registry") {
        let ids = list(Packet::TABLE.iter().map(|(id, _, client, server)| format!("[{id},{client},{server}]")));
        writeln!(out, "{{\"ids\":{ids}}}").unwrap();
        return;
    }
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (side, text) = line.split_once(' ').expect("side and hex");
        let side = if side == "server" { Side::Server } else { Side::Client };
        let data: Vec<u8> = (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect();
        let result = Packet::decode(&data, side).and_then(|(p, used)| Ok((values(&p)?, p, used)));
        match result {
            Ok((v, p, used)) => {
                let v = list(v.iter().map(|s| format!("\"{s}\"")));
                let bytes = p.to_bytes().map(|b| hex(&b)).unwrap_or_default();
                writeln!(out, "{{\"r\":\"ok\",\"used\":{used},\"size\":{},\"v\":{v},\"hex\":\"{bytes}\"}}", p.estimated_size())
            }
            Err(WireError::Incomplete(_)) => writeln!(out, "{{\"r\":\"eof\"}}"),
            Err(WireError::Malformed(_)) => writeln!(out, "{{\"r\":\"bad\"}}"),
        }
        .unwrap();
    }
}
