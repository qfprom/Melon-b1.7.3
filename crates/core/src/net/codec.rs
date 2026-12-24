//! Streaming decoder: bytes in, whole packets out.

use super::wire::{WireError, WireResult};
use crate::packets::{Packet, Side};

/// Collects received bytes and cuts them into packets, however the bytes were split on the way.
pub struct StreamDecoder {
    side: Side,
    buffer: Vec<u8>,
    start: usize,
    /// Buffered length below which another attempt cannot succeed.
    needed: usize,
    failed: Option<WireError>,
}

impl StreamDecoder {
    pub fn new(side: Side) -> Self {
        Self { side, buffer: Vec::new(), start: 0, needed: 1, failed: None }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        if self.start > 0 && self.start >= self.buffer.len() / 2 {
            self.buffer.drain(..self.start);
            self.start = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// Bytes that are held back because they do not form a whole packet yet.
    pub fn pending(&self) -> usize {
        self.buffer.len() - self.start
    }

    /// The next whole packet, or `None` until more bytes arrive. An error is final.
    pub fn next_packet(&mut self) -> WireResult<Option<Packet>> {
        if let Some(e) = &self.failed {
            return Err(e.clone());
        }
        if self.pending() < self.needed {
            return Ok(None);
        }
        match Packet::decode(&self.buffer[self.start..], self.side) {
            Ok((packet, used)) => {
                self.start += used;
                self.needed = 1;
                Ok(Some(packet))
            }
            Err(WireError::Incomplete(needed)) => {
                self.needed = needed;
                Ok(None)
            }
            Err(e) => {
                self.failed = Some(e.clone());
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::wire::{MetaValue, WireItem};

    fn samples() -> Vec<Packet> {
        vec![
            Packet::KeepAlive {},
            Packet::Chat { message: "h\u{e9}llo \u{1F600}".into() },
            Packet::MapChunk {
                x: -16, y: 0, z: 32, x_size_minus1: 15, y_size_minus1: 127, z_size_minus1: 15,
                compressed_data: (0..5000).map(|i| (i * 7) as u8).collect(),
            },
            Packet::SpawnMob {
                entity_id: 7, kind: 54, x: 1, y: 2, z: 3, yaw: -1, pitch: 4,
                metadata: vec![
                    (0, MetaValue::Byte(1)),
                    (16, MetaValue::Item(WireItem::new(5, 3, 2))),
                    (31, MetaValue::Text("x".into())),
                ],
            },
            Packet::WindowItems { window_id: 0, items: vec![None, Some(WireItem::new(276, 1, 9)), None] },
        ]
    }

    #[test]
    fn any_split_gives_the_same_packets() {
        let packets = samples();
        let mut bytes = Vec::new();
        packets.iter().for_each(|p| p.encode(&mut bytes).unwrap());
        for size in [1, 2, 3, 7, 64, 4999, bytes.len()] {
            let mut decoder = StreamDecoder::new(Side::Client);
            let mut got = Vec::new();
            for part in bytes.chunks(size) {
                decoder.feed(part);
                while let Some(p) = decoder.next_packet().unwrap() {
                    got.push(p);
                }
            }
            assert_eq!(got, packets, "split size {size}");
            assert_eq!(decoder.pending(), 0);
        }
    }

    #[test]
    fn wrong_direction_and_garbage_fail_for_good() {
        let mut decoder = StreamDecoder::new(Side::Server);
        decoder.feed(&Packet::TimeUpdate { time: 1 }.to_bytes().unwrap());
        assert!(decoder.next_packet().is_err());
        decoder.feed(&[0]);
        assert!(decoder.next_packet().is_err());
        let mut decoder = StreamDecoder::new(Side::Server);
        decoder.feed(&[3, 0, 120]);
        assert!(matches!(decoder.next_packet(), Err(WireError::Malformed(_))));
    }
}
