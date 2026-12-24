//! Every packet of protocol 14 (Beta 1.7.3) with its exact layout.
//!
//! The table below is the single definition: the enum, the encoder, the decoder and the direction check all come
//! from it. Each field names its Rust type and, after `as`, the codec that puts it on the wire.

use crate::net::wire::{self, malformed, Metadata, Reader, WireError, WireItem, WireResult};
use crate::{MelonError, Result};
use std::io::{Read, Write};

pub const PROTOCOL_VERSION: i32 = 14;

/// The end that receives a packet. It decides which IDs are legal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Client,
    Server,
}

/// Block edit inside one chunk, used by packet 52.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRecord {
    /// `x << 12 | z << 8 | y`, with x and z relative to the chunk.
    pub coord: i16,
    pub block: u8,
    pub meta: u8,
}

impl BlockRecord {
    pub fn new(x: i32, y: i32, z: i32, block: u8, meta: u8) -> Self {
        Self { coord: ((x & 15) << 12 | (z & 15) << 8 | (y & 255)) as i16, block, meta }
    }

    /// Chunk-relative (x, y, z).
    pub fn position(&self) -> (i32, i32, i32) {
        let c = self.coord as i32;
        (c >> 12 & 15, c & 255, c >> 8 & 15)
    }
}

trait Codec<T> {
    fn get(r: &mut Reader) -> WireResult<T>;
    fn put(out: &mut Vec<u8>, v: &T) -> WireResult<()>;
}

/// Big-endian number of the field's own type.
struct Num;
macro_rules! number_codec {
    ($($ty:ident),*) => {$(
        impl Codec<$ty> for Num {
            fn get(r: &mut Reader) -> WireResult<$ty> { r.$ty() }
            fn put(out: &mut Vec<u8>, v: &$ty) -> WireResult<()> { out.extend(v.to_be_bytes()); Ok(()) }
        }
    )*};
}
number_codec!(u8, i8, i16, i32, i64, f32, f64);
impl Codec<bool> for Num {
    fn get(r: &mut Reader) -> WireResult<bool> { r.bool() }
    fn put(out: &mut Vec<u8>, v: &bool) -> WireResult<()> { out.push(*v as u8); Ok(()) }
}

/// UTF-16 text of at most `MAX` units when received.
struct Text<const MAX: usize>;
impl<const MAX: usize> Codec<String> for Text<MAX> {
    fn get(r: &mut Reader) -> WireResult<String> { r.string(MAX) }
    fn put(out: &mut Vec<u8>, v: &String) -> WireResult<()> { wire::put_string(out, v) }
}

struct JavaUtf;
impl Codec<String> for JavaUtf {
    fn get(r: &mut Reader) -> WireResult<String> { r.java_utf() }
    fn put(out: &mut Vec<u8>, v: &String) -> WireResult<()> { wire::put_java_utf(out, v) }
}

struct Stack;
impl Codec<Option<WireItem>> for Stack {
    fn get(r: &mut Reader) -> WireResult<Option<WireItem>> { r.item() }
    fn put(out: &mut Vec<u8>, v: &Option<WireItem>) -> WireResult<()> { wire::put_item(out, v); Ok(()) }
}

struct Stacks;
impl Codec<Vec<Option<WireItem>>> for Stacks {
    fn get(r: &mut Reader) -> WireResult<Vec<Option<WireItem>>> {
        let n = r.i16()?;
        if n < 0 {
            return malformed("negative window item count");
        }
        (0..n).map(|_| r.item()).collect()
    }
    fn put(out: &mut Vec<u8>, v: &Vec<Option<WireItem>>) -> WireResult<()> {
        out.extend((v.len() as i16).to_be_bytes());
        v.iter().for_each(|item| wire::put_item(out, item));
        Ok(())
    }
}

struct Meta;
impl Codec<Metadata> for Meta {
    fn get(r: &mut Reader) -> WireResult<Metadata> { r.metadata() }
    fn put(out: &mut Vec<u8>, v: &Metadata) -> WireResult<()> { wire::put_metadata(out, v) }
}

/// Thrower ID, then a velocity in 1/8000 blocks per tick only when the ID is positive.
struct Thrown;
impl Codec<(i32, [i16; 3])> for Thrown {
    fn get(r: &mut Reader) -> WireResult<(i32, [i16; 3])> {
        let thrower = r.i32()?;
        let velocity = if thrower > 0 { [r.i16()?, r.i16()?, r.i16()?] } else { [0; 3] };
        Ok((thrower, velocity))
    }
    fn put(out: &mut Vec<u8>, (thrower, velocity): &(i32, [i16; 3])) -> WireResult<()> {
        out.extend(thrower.to_be_bytes());
        if *thrower > 0 {
            velocity.iter().for_each(|v| out.extend(v.to_be_bytes()));
        }
        Ok(())
    }
}

/// Zlib stream with an `i32` length.
struct Deflated;
impl Codec<Vec<u8>> for Deflated {
    fn get(r: &mut Reader) -> WireResult<Vec<u8>> {
        let n = r.i32()?;
        // A 256^3 region, the largest one the size bytes can describe, holds 40 MiB of data.
        if !(0..=48 << 20).contains(&n) {
            return malformed(format!("bad chunk data length {n}"));
        }
        Ok(r.bytes(n as usize)?.to_vec())
    }
    fn put(out: &mut Vec<u8>, v: &Vec<u8>) -> WireResult<()> {
        out.extend((v.len() as i32).to_be_bytes());
        out.extend(v);
        Ok(())
    }
}

/// All coordinates, then all IDs, then all metadata.
struct Records;
impl Codec<Vec<BlockRecord>> for Records {
    fn get(r: &mut Reader) -> WireResult<Vec<BlockRecord>> {
        let n = r.i16()? as u16 as usize;
        let coords = r.bytes(n * 2)?;
        let blocks = r.bytes(n)?;
        let metas = r.bytes(n)?;
        Ok((0..n)
            .map(|i| BlockRecord {
                coord: i16::from_be_bytes([coords[i * 2], coords[i * 2 + 1]]),
                block: blocks[i],
                meta: metas[i],
            })
            .collect())
    }
    fn put(out: &mut Vec<u8>, v: &Vec<BlockRecord>) -> WireResult<()> {
        if v.len() > u16::MAX as usize {
            return malformed("too many block changes");
        }
        out.extend((v.len() as u16).to_be_bytes());
        v.iter().for_each(|b| out.extend(b.coord.to_be_bytes()));
        out.extend(v.iter().map(|b| b.block));
        out.extend(v.iter().map(|b| b.meta));
        Ok(())
    }
}

struct Offsets;
impl Codec<Vec<(i8, i8, i8)>> for Offsets {
    fn get(r: &mut Reader) -> WireResult<Vec<(i8, i8, i8)>> {
        let n = r.i32()?.max(0) as usize;
        if n > 1 << 24 {
            return malformed("too many destroyed blocks");
        }
        let raw = r.bytes(n * 3)?;
        Ok(raw.chunks_exact(3).map(|c| (c[0] as i8, c[1] as i8, c[2] as i8)).collect())
    }
    fn put(out: &mut Vec<u8>, v: &Vec<(i8, i8, i8)>) -> WireResult<()> {
        out.extend((v.len() as i32).to_be_bytes());
        v.iter().for_each(|&(x, y, z)| out.extend([x as u8, y as u8, z as u8]));
        Ok(())
    }
}

struct SignText;
impl Codec<[String; 4]> for SignText {
    fn get(r: &mut Reader) -> WireResult<[String; 4]> {
        Ok([r.string(15)?, r.string(15)?, r.string(15)?, r.string(15)?])
    }
    fn put(out: &mut Vec<u8>, v: &[String; 4]) -> WireResult<()> {
        v.iter().try_for_each(|line| wire::put_string(out, line))
    }
}

/// Byte string with a one-byte length.
struct Short8;
impl Codec<Vec<u8>> for Short8 {
    fn get(r: &mut Reader) -> WireResult<Vec<u8>> {
        let n = r.u8()? as usize;
        Ok(r.bytes(n)?.to_vec())
    }
    fn put(out: &mut Vec<u8>, v: &Vec<u8>) -> WireResult<()> {
        if v.len() > 255 {
            return malformed("map data too long");
        }
        out.push(v.len() as u8);
        out.extend(v);
        Ok(())
    }
}

macro_rules! packets {
    ($($(#[$doc:meta])* $id:literal $name:ident $dir:ident { $($field:ident: $ty:ty as $codec:ty),* })*) => {
        #[derive(Debug, Clone, PartialEq)]
        pub enum Packet {
            $($(#[$doc])* $name { $($field: $ty),* },)*
        }

        impl Packet {
            /// Every packet ID with its name and whether the client and the server accept it.
            pub const TABLE: &'static [(u8, &'static str, bool, bool)] = &[
                $(($id, stringify!($name), packets!(@client $dir), packets!(@server $dir))),*
            ];

            pub fn id(&self) -> u8 {
                match self { $(Packet::$name { .. } => $id),* }
            }

            /// Every field with its name, in wire order, for logs and tests.
            pub fn fields(&self) -> Vec<(&'static str, &dyn std::any::Any)> {
                match self {
                    $(Packet::$name { $($field),* } => vec![$((stringify!($field), $field as &dyn std::any::Any)),*],)*
                }
            }

            fn encode_body(&self, out: &mut Vec<u8>) -> WireResult<()> {
                let _ = &out;
                match self {
                    $(Packet::$name { $($field),* } => { $(<$codec as Codec<$ty>>::put(out, $field)?;)* })*
                }
                Ok(())
            }

            fn decode_body(id: u8, r: &mut Reader) -> WireResult<Packet> {
                let _ = &r;
                Ok(match id {
                    $($id => Packet::$name { $($field: <$codec as Codec<$ty>>::get(r)?),* },)*
                    _ => return malformed(format!("Bad packet id {id}")),
                })
            }
        }
    };
    (@client both) => { true };
    (@client to_client) => { true };
    (@client to_server) => { false };
    (@server both) => { true };
    (@server to_client) => { false };
    (@server to_server) => { true };
}

packets! {
    0 KeepAlive both {}
    /// To the client, `protocol_version` carries the player's entity ID.
    1 Login both {
        protocol_version: i32 as Num, username: String as Text<16>, map_seed: i64 as Num, dimension: i8 as Num
    }
    /// The name from the client; `-` from a server that does not authenticate.
    2 Handshake both { username_or_hash: String as Text<32> }
    3 Chat both { message: String as Text<119> }
    4 TimeUpdate to_client { time: i64 as Num }
    /// Slot 0 is the held item, 1 to 4 are the armor. An empty slot has item -1.
    5 EntityEquipment to_client { entity_id: i32 as Num, slot: i16 as Num, item_id: i16 as Num, damage: i16 as Num }
    6 SpawnPosition to_client { x: i32 as Num, y: i32 as Num, z: i32 as Num }
    7 UseEntity to_server { user_id: i32 as Num, target_id: i32 as Num, attack: i8 as Num }
    8 UpdateHealth to_client { health: i16 as Num }
    9 Respawn both { dimension: i8 as Num }
    10 PlayerOnGround both { on_ground: bool as Num }
    /// To the server `y` is the feet and `stance` the eyes. To the client the two are swapped.
    11 PlayerPosition both {
        x: f64 as Num, y: f64 as Num, stance: f64 as Num, z: f64 as Num, on_ground: bool as Num
    }
    12 PlayerLook both { yaw: f32 as Num, pitch: f32 as Num, on_ground: bool as Num }
    /// Same swap of `y` and `stance` as packet 11.
    13 PlayerPositionLook both {
        x: f64 as Num, y: f64 as Num, stance: f64 as Num, z: f64 as Num,
        yaw: f32 as Num, pitch: f32 as Num, on_ground: bool as Num
    }
    /// Status 0 starts, 2 finishes, 4 drops the held item.
    14 PlayerDigging to_server {
        status: u8 as Num, x: i32 as Num, y: u8 as Num, z: i32 as Num, face: u8 as Num
    }
    /// Direction 255 uses the held item without a target block.
    15 PlayerBlockPlacement to_server {
        x: i32 as Num, y: u8 as Num, z: i32 as Num, direction: u8 as Num, item: Option<WireItem> as Stack
    }
    16 HoldingChange to_server { slot_id: i16 as Num }
    17 UseBed to_client { entity_id: i32 as Num, in_bed: i8 as Num, x: i32 as Num, y: i8 as Num, z: i32 as Num }
    /// 1 swings the arm, 2 is damage, 3 leaves the bed, 4 eats.
    18 Animation both { entity_id: i32 as Num, animation: i8 as Num }
    /// 1 crouches, 2 stands up, 3 leaves the bed.
    19 EntityAction to_server { entity_id: i32 as Num, action: i8 as Num }
    20 SpawnPlayer to_client {
        entity_id: i32 as Num, name: String as Text<16>, x: i32 as Num, y: i32 as Num, z: i32 as Num,
        yaw: i8 as Num, pitch: i8 as Num, held_item: i16 as Num
    }
    21 SpawnItem to_client {
        entity_id: i32 as Num, item_id: i16 as Num, count: i8 as Num, damage: i16 as Num,
        x: i32 as Num, y: i32 as Num, z: i32 as Num, vx: i8 as Num, vy: i8 as Num, vz: i8 as Num
    }
    22 CollectItem to_client { item_entity_id: i32 as Num, collector_id: i32 as Num }
    23 SpawnObject to_client {
        entity_id: i32 as Num, kind: i8 as Num, x: i32 as Num, y: i32 as Num, z: i32 as Num,
        thrown: (i32, [i16; 3]) as Thrown
    }
    24 SpawnMob to_client {
        entity_id: i32 as Num, kind: i8 as Num, x: i32 as Num, y: i32 as Num, z: i32 as Num,
        yaw: i8 as Num, pitch: i8 as Num, metadata: Metadata as Meta
    }
    25 SpawnPainting to_client {
        entity_id: i32 as Num, title: String as Text<13>, x: i32 as Num, y: i32 as Num, z: i32 as Num,
        direction: i32 as Num
    }
    /// Registered by the game but never sent by it.
    27 PlayerInput to_server {
        strafe: f32 as Num, forward: f32 as Num, pitch: f32 as Num, yaw: f32 as Num,
        jumping: bool as Num, sneaking: bool as Num
    }
    28 EntityVelocity to_client { entity_id: i32 as Num, vx: i16 as Num, vy: i16 as Num, vz: i16 as Num }
    29 DestroyEntity to_client { entity_id: i32 as Num }
    30 Entity to_client { entity_id: i32 as Num }
    31 EntityMove to_client { entity_id: i32 as Num, dx: i8 as Num, dy: i8 as Num, dz: i8 as Num }
    32 EntityLook to_client { entity_id: i32 as Num, yaw: i8 as Num, pitch: i8 as Num }
    33 EntityMoveLook to_client {
        entity_id: i32 as Num, dx: i8 as Num, dy: i8 as Num, dz: i8 as Num, yaw: i8 as Num, pitch: i8 as Num
    }
    34 EntityTeleport to_client {
        entity_id: i32 as Num, x: i32 as Num, y: i32 as Num, z: i32 as Num, yaw: i8 as Num, pitch: i8 as Num
    }
    38 EntityStatus to_client { entity_id: i32 as Num, status: i8 as Num }
    39 AttachEntity to_client { entity_id: i32 as Num, vehicle_id: i32 as Num }
    40 EntityMetadata to_client { entity_id: i32 as Num, metadata: Metadata as Meta }
    50 PreChunk to_client { chunk_x: i32 as Num, chunk_z: i32 as Num, load: bool as Num }
    /// `compressed_data` is the zlib stream as sent. See `net::region` for its content.
    51 MapChunk to_client {
        x: i32 as Num, y: i16 as Num, z: i32 as Num,
        x_size_minus1: u8 as Num, y_size_minus1: u8 as Num, z_size_minus1: u8 as Num,
        compressed_data: Vec<u8> as Deflated
    }
    52 MultiBlockChange to_client { chunk_x: i32 as Num, chunk_z: i32 as Num, records: Vec<BlockRecord> as Records }
    53 BlockChange to_client {
        x: i32 as Num, y: u8 as Num, z: i32 as Num, block_type: u8 as Num, block_metadata: u8 as Num
    }
    /// Note block notes, pistons and similar.
    54 BlockAction to_client { x: i32 as Num, y: i16 as Num, z: i32 as Num, a: u8 as Num, b: u8 as Num }
    /// Destroyed blocks are offsets from the truncated center.
    60 Explosion to_client {
        x: f64 as Num, y: f64 as Num, z: f64 as Num, radius: f32 as Num, destroyed: Vec<(i8, i8, i8)> as Offsets
    }
    61 SoundEffect to_client { effect: i32 as Num, x: i32 as Num, y: i8 as Num, z: i32 as Num, data: i32 as Num }
    /// 0 is an invalid bed, 1 starts rain, 2 stops rain.
    70 GameState to_client { reason: i8 as Num }
    71 Lightning to_client { entity_id: i32 as Num, kind: i8 as Num, x: i32 as Num, y: i32 as Num, z: i32 as Num }
    100 OpenWindow to_client {
        window_id: i8 as Num, kind: i8 as Num, title: String as JavaUtf, slots: i8 as Num
    }
    101 CloseWindow both { window_id: i8 as Num }
    102 WindowClick to_server {
        window_id: i8 as Num, slot: i16 as Num, button: i8 as Num, action: i16 as Num, shift: bool as Num,
        item: Option<WireItem> as Stack
    }
    /// Window -1 is the item on the cursor.
    103 SetSlot to_client { window_id: i8 as Num, slot: i16 as Num, item: Option<WireItem> as Stack }
    104 WindowItems to_client { window_id: i8 as Num, items: Vec<Option<WireItem>> as Stacks }
    105 WindowProgress to_client { window_id: i8 as Num, bar: i16 as Num, value: i16 as Num }
    106 Transaction both { window_id: i8 as Num, action: i16 as Num, accepted: bool as Num }
    130 UpdateSign both { x: i32 as Num, y: i16 as Num, z: i32 as Num, lines: [String; 4] as SignText }
    131 MapData to_client { item_id: i16 as Num, map_id: i16 as Num, data: Vec<u8> as Short8 }
    200 Statistic to_client { statistic: i32 as Num, amount: i8 as Num }
    255 Disconnect both { reason: String as Text<100> }
}

impl Packet {
    /// Whether the given side accepts packet `id`.
    pub fn accepted_by(side: Side, id: u8) -> bool {
        Self::TABLE.iter().any(|&(i, _, client, server)| {
            i == id && match side { Side::Client => client, Side::Server => server }
        })
    }

    /// Chat with the length limit that the game applies before sending.
    pub fn chat(message: &str) -> Packet {
        Packet::Chat { message: wire::text_from_units(wire::units(message).take(119)) }
    }

    pub fn encode(&self, out: &mut Vec<u8>) -> WireResult<()> {
        let start = out.len();
        out.push(self.id());
        self.encode_body(out).inspect_err(|_| out.truncate(start))
    }

    pub fn to_bytes(&self) -> WireResult<Vec<u8>> {
        let mut out = Vec::new();
        self.encode(&mut out)?;
        Ok(out)
    }

    /// Decode one packet from the start of `data`. Returns it with the number of bytes it used.
    pub fn decode(data: &[u8], side: Side) -> WireResult<(Packet, usize)> {
        let mut r = Reader::new(data);
        let id = r.u8()?;
        if !Self::accepted_by(side, id) {
            return malformed(format!("Bad packet id {id}"));
        }
        let packet = Self::decode_body(id, &mut r)?;
        Ok((packet, r.position()))
    }

    /// Bulk data goes to a second, slower queue in the game's connection.
    pub fn is_chunk_data(&self) -> bool {
        matches!(
            self,
            Packet::MapChunk { .. }
                | Packet::MultiBlockChange { .. }
                | Packet::BlockChange { .. }
                | Packet::UpdateSign { .. }
                | Packet::MapData { .. }
        )
    }

    /// The game's own size estimate (without the ID byte). It feeds the send-queue overflow check and is not the
    /// real length for every packet.
    pub fn estimated_size(&self) -> usize {
        use Packet::*;
        let units = |s: &String| wire::units(s).count();
        match self {
            KeepAlive { .. } => 0,
            Login { username, .. } => 13 + units(username),
            Handshake { username_or_hash } => 8 + units(username_or_hash),
            Chat { message } => units(message),
            TimeUpdate { .. } | EntityEquipment { .. } | CollectItem { .. } | AttachEntity { .. } | SetSlot { .. } => 8,
            SpawnPosition { .. } | BlockAction { .. } => 12,
            UseEntity { .. } | PlayerLook { .. } | EntityMoveLook { .. } | PreChunk { .. } => 9,
            UpdateHealth { .. } | HoldingChange { .. } => 2,
            Respawn { .. } | PlayerOnGround { .. } | GameState { .. } | CloseWindow { .. } => 1,
            PlayerPosition { .. } => 33,
            PlayerPositionLook { .. } => 41,
            PlayerDigging { .. } | BlockChange { .. } | WindowClick { .. } => 11,
            PlayerBlockPlacement { .. } => 15,
            UseBed { .. } => 14,
            Animation { .. } | EntityAction { .. } | EntityStatus { .. } | EntityMetadata { .. }
            | WindowProgress { .. } => 5,
            SpawnPlayer { .. } => 28,
            SpawnItem { .. } | SpawnPainting { .. } => 24,
            SpawnObject { thrown, .. } => if thrown.0.wrapping_add(21) > 0 { 6 } else { 0 },
            SpawnMob { .. } | SoundEffect { .. } => 20,
            PlayerInput { .. } => 18,
            EntityVelocity { .. } => 10,
            DestroyEntity { .. } | Entity { .. } | Transaction { .. } => 4,
            EntityMove { .. } => 7,
            EntityLook { .. } | Statistic { .. } => 6,
            EntityTeleport { .. } => 34,
            MapChunk { compressed_data, .. } => 17 + compressed_data.len(),
            MultiBlockChange { records, .. } => 10 + 4 * records.len(),
            Explosion { destroyed, .. } => 32 + 3 * destroyed.len(),
            Lightning { .. } => 17,
            OpenWindow { title, .. } => 3 + units(title),
            WindowItems { items, .. } => 3 + 5 * items.len(),
            UpdateSign { lines, .. } => lines.iter().map(units).sum(),
            MapData { data, .. } => 4 + data.len(),
            Disconnect { reason } => units(reason),
        }
    }

    /// Blocking convenience for simple tools. Accepts packets of either direction.
    pub fn read_from(stream: &mut impl Read) -> Result<Packet> {
        let mut data = vec![0u8; 1];
        stream.read_exact(&mut data)?;
        loop {
            let mut r = Reader::new(&data);
            let id = r.u8().map_err(MelonError::from)?;
            match Self::decode_body(id, &mut r) {
                Ok(packet) => return Ok(packet),
                Err(WireError::Incomplete(need)) => {
                    let have = data.len();
                    data.resize(need, 0);
                    stream.read_exact(&mut data[have..])?;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub fn write_to(&self, stream: &mut impl Write) -> Result<()> {
        stream.write_all(&self.to_bytes()?)?;
        stream.flush()?;
        Ok(())
    }
}

impl From<WireError> for MelonError {
    fn from(e: WireError) -> Self {
        MelonError::Parse(e.to_string())
    }
}
