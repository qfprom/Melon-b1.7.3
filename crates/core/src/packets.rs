use crate::binio::ByteBuf;
use crate::Result;

#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    KeepAlive, // 0
    Login { // 1 (nz)
        protocol_version: i32,
        username: String,
        map_seed: i64,
        dimension: i8,
    },
    Handshake { // 2 (mp)
        username_or_hash: String,
    },
    Chat { // 3 (pe)
        message: String,
    },
    TimeUpdate { // 4 (hg)
        time: i64,
    },
    SpawnPosition { // 6 (rc)
        x: i32,
        y: i32,
        z: i32,
    },
    UpdateHealth { // 8 (eu)
        health: i16,
    },
    Respawn { // 9 (ox)
        dimension: i8,
    },
    PlayerOnGround { // 10 (ig)
        on_ground: bool,
    },
    PlayerPosition { // 11 (af)
        x: f64,
        y: f64,
        stance: f64,
        z: f64,
        on_ground: bool,
    },
    PlayerLook { // 12 (vh)
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    },
    PlayerPositionLook { // 13 (ev)
        x: f64,
        y: f64,
        stance: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    },
    PlayerDigging { // 14 (ic)
        status: i8,
        x: i32,
        y: i8,
        z: i32,
        face: i8,
    },
    PlayerBlockPlacement { // 15 (md)
        x: i32,
        y: i8,
        z: i32,
        direction: i8,
        item_id: i16,
        amount: i8,
        damage: i16,
    },
    HoldingChange { // 16 (ly)
        slot_id: i16,
    },
    PreChunk { // 50 (se)
        chunk_x: i32,
        chunk_z: i32,
        load: bool,
    },
    MapChunk { // 51 (ef) - compressed payload bytes as sent on wire
        x: i32,
        y: i16,
        z: i32,
        x_size_minus1: u8,
        y_size_minus1: u8,
        z_size_minus1: u8,
        compressed_data: Vec<u8>,
    },
    MultiBlockChange { // 52 (wu)
        chunk_x: i32,
        chunk_z: i32,
        coords: Vec<i16>,
        types: Vec<u8>,
        metadata: Vec<u8>,
    },
    BlockChange { // 53 (tv)
        x: i32,
        y: i8,
        z: i32,
        block_type: i8,
        block_metadata: i8,
    },
    Disconnect { // 255 (yr)
        reason: String,
    },
}

impl Packet {
    pub fn id(&self) -> u8 {
        match self {
            Packet::KeepAlive => 0,
            Packet::Login { .. } => 1,
            Packet::Handshake { .. } => 2,
            Packet::Chat { .. } => 3,
            Packet::TimeUpdate { .. } => 4,
            Packet::SpawnPosition { .. } => 6,
            Packet::UpdateHealth { .. } => 8,
            Packet::Respawn { .. } => 9,
            Packet::PlayerOnGround { .. } => 10,
            Packet::PlayerPosition { .. } => 11,
            Packet::PlayerLook { .. } => 12,
            Packet::PlayerPositionLook { .. } => 13,
            Packet::PlayerDigging { .. } => 14,
            Packet::PlayerBlockPlacement { .. } => 15,
            Packet::HoldingChange { .. } => 16,
            Packet::PreChunk { .. } => 50,
            Packet::MapChunk { .. } => 51,
            Packet::MultiBlockChange { .. } => 52,
            Packet::BlockChange { .. } => 53,
            Packet::Disconnect { .. } => 255,
        }
    }

    pub fn write(&self, buf: &mut ByteBuf) -> Result<()> {
        buf.write_u8(self.id());
        match self {
            Packet::KeepAlive => {}
            Packet::Login { protocol_version, username, map_seed, dimension } => {
                buf.write_i32(*protocol_version);
                buf.write_b17_string(username)?;
                buf.write_i64(*map_seed);
                buf.write_i8(*dimension);
            }
            Packet::Handshake { username_or_hash } => buf.write_b17_string(username_or_hash)?,
            Packet::Chat { message } => buf.write_b17_string(message)?,
            Packet::TimeUpdate { time } => buf.write_i64(*time),
            Packet::SpawnPosition { x, y, z } => { buf.write_i32(*x); buf.write_i32(*y); buf.write_i32(*z); }
            Packet::UpdateHealth { health } => buf.write_i16(*health),
            Packet::Respawn { dimension } => buf.write_i8(*dimension),
            Packet::PlayerOnGround { on_ground } => buf.write_bool(*on_ground),
            Packet::PlayerPosition { x, y, stance, z, on_ground } => {
                buf.write_f64(*x); buf.write_f64(*y); buf.write_f64(*stance); buf.write_f64(*z); buf.write_bool(*on_ground);
            }
            Packet::PlayerLook { yaw, pitch, on_ground } => {
                buf.write_f32(*yaw); buf.write_f32(*pitch); buf.write_bool(*on_ground);
            }
            Packet::PlayerPositionLook { x, y, stance, z, yaw, pitch, on_ground } => {
                buf.write_f64(*x); buf.write_f64(*y); buf.write_f64(*stance); buf.write_f64(*z);
                buf.write_f32(*yaw); buf.write_f32(*pitch); buf.write_bool(*on_ground);
            }
            Packet::PlayerDigging { status, x, y, z, face } => {
                buf.write_i8(*status); buf.write_i32(*x); buf.write_i8(*y); buf.write_i32(*z); buf.write_i8(*face);
            }
            Packet::PlayerBlockPlacement { x, y, z, direction, item_id, amount, damage } => {
                buf.write_i32(*x); buf.write_i8(*y); buf.write_i32(*z); buf.write_i8(*direction);
                buf.write_i16(*item_id);
                if *item_id >= 0 { buf.write_i8(*amount); buf.write_i16(*damage); }
            }
            Packet::HoldingChange { slot_id } => { buf.write_i16(*slot_id); }
            Packet::PreChunk { chunk_x, chunk_z, load } => {
                buf.write_i32(*chunk_x); buf.write_i32(*chunk_z); buf.write_bool(*load);
            }
            Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
                buf.write_i32(*x); buf.write_i16(*y); buf.write_i32(*z);
                buf.write_u8(*x_size_minus1); buf.write_u8(*y_size_minus1); buf.write_u8(*z_size_minus1);
                buf.write_i32(compressed_data.len() as i32);
                buf.write_bytes(compressed_data);
            }
            Packet::MultiBlockChange { chunk_x, chunk_z, coords, types, metadata } => {
                if coords.len() != types.len() || types.len() != metadata.len() {
                    return Err(crate::MelonError::Parse("MultiBlockChange arrays length mismatch".into()));
                }
                buf.write_i32(*chunk_x); buf.write_i32(*chunk_z);
                buf.write_i16(coords.len() as i16);
                for c in coords { buf.write_i16(*c); }
                buf.write_bytes(types);
                buf.write_bytes(metadata);
            }
            Packet::BlockChange { x, y, z, block_type, block_metadata } => {
                buf.write_i32(*x); buf.write_i8(*y); buf.write_i32(*z); buf.write_i8(*block_type); buf.write_i8(*block_metadata);
            }
            Packet::Disconnect { reason } => buf.write_b17_string(reason)?,
        }
        Ok(())
    }

    pub fn read(buf: &mut ByteBuf) -> Result<Self> {
        let id = buf.read_u8()?;
        match id {
            0 => Ok(Packet::KeepAlive),
            1 => Ok(Packet::Login {
                protocol_version: buf.read_i32()?,
                username: buf.read_b17_string_max(16)?,
                map_seed: buf.read_i64()?,
                dimension: buf.read_i8()?,
            }),
            2 => Ok(Packet::Handshake { username_or_hash: buf.read_b17_string_max(32)? }),
            3 => Ok(Packet::Chat { message: buf.read_b17_string_max(119)? }),
            4 => Ok(Packet::TimeUpdate { time: buf.read_i64()? }),
            6 => Ok(Packet::SpawnPosition { x: buf.read_i32()?, y: buf.read_i32()?, z: buf.read_i32()? }),
            8 => Ok(Packet::UpdateHealth { health: buf.read_i16()? }),
            9 => Ok(Packet::Respawn { dimension: buf.read_i8()? }),
            10 => Ok(Packet::PlayerOnGround { on_ground: buf.read_bool()? }),
            11 => Ok(Packet::PlayerPosition {
                x: buf.read_f64()?, y: buf.read_f64()?, stance: buf.read_f64()?, z: buf.read_f64()?, on_ground: buf.read_bool()?,
            }),
            12 => Ok(Packet::PlayerLook { yaw: buf.read_f32()?, pitch: buf.read_f32()?, on_ground: buf.read_bool()? }),
            13 => Ok(Packet::PlayerPositionLook {
                x: buf.read_f64()?, y: buf.read_f64()?, stance: buf.read_f64()?, z: buf.read_f64()?,
                yaw: buf.read_f32()?, pitch: buf.read_f32()?, on_ground: buf.read_bool()?,
            }),
            14 => Ok(Packet::PlayerDigging { status: buf.read_i8()?, x: buf.read_i32()?, y: buf.read_i8()?, z: buf.read_i32()?, face: buf.read_i8()? }),
            15 => {
                let x=buf.read_i32()?; let y=buf.read_i8()?; let z=buf.read_i32()?; let direction=buf.read_i8()?; let item_id=buf.read_i16()?;
                let (amount, damage) = if item_id >= 0 { (buf.read_i8()?, buf.read_i16()?) } else { (0i8, 0i16) };
                Ok(Packet::PlayerBlockPlacement { x,y,z,direction,item_id,amount,damage })
            }
            16 => Ok(Packet::HoldingChange { slot_id: buf.read_i16()? }),
            50 => Ok(Packet::PreChunk { chunk_x: buf.read_i32()?, chunk_z: buf.read_i32()?, load: buf.read_bool()? }),
            51 => {
                let x = buf.read_i32()?; let y = buf.read_i16()?; let z = buf.read_i32()?;
                let x_size_minus1 = buf.read_u8()?; let y_size_minus1 = buf.read_u8()?; let z_size_minus1 = buf.read_u8()?;
                let len = buf.read_i32()?;
                if len < 0 { return Err(crate::MelonError::Parse(format!("negative MapChunk compressed size: {len}"))); }
                let compressed_data = buf.read_bytes(len as usize)?;
                Ok(Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data })
            }
            52 => {
                let chunk_x = buf.read_i32()?; let chunk_z = buf.read_i32()?;
                let count = buf.read_u16()? as usize;
                let mut coords = Vec::with_capacity(count);
                for _ in 0..count { coords.push(buf.read_i16()?); }
                let types = buf.read_bytes(count)?;
                let metadata = buf.read_bytes(count)?;
                Ok(Packet::MultiBlockChange { chunk_x, chunk_z, coords, types, metadata })
            }
            53 => Ok(Packet::BlockChange { x: buf.read_i32()?, y: buf.read_i8()?, z: buf.read_i32()?, block_type: buf.read_i8()?, block_metadata: buf.read_i8()? }),
            255 => Ok(Packet::Disconnect { reason: buf.read_b17_string_max(100)? }),
            _ => Err(crate::MelonError::Parse(format!("unsupported/unknown packet id: {id}"))),
        }
    }

    pub fn write_to<W: std::io::Write>(&self, w: &mut W) -> Result<()> {
        let mut buf = ByteBuf::new();
        self.write(&mut buf)?;
        w.write_all(buf.as_slice())?;
        Ok(())
    }

    pub fn read_from<R: std::io::Read>(r: &mut R) -> Result<Self> {
        let mut id = [0u8; 1];
        r.read_exact(&mut id)?;
        let mut buf = ByteBuf::new();
        buf.write_u8(id[0]);
        read_payload_into(&mut buf, r, id[0])?;
        let mut full = ByteBuf::from_vec(buf.into_inner());
        Self::read(&mut full)
    }
}

fn read_u8<R: std::io::Read>(r: &mut R) -> Result<u8> { let mut b=[0u8;1]; r.read_exact(&mut b)?; Ok(b[0]) }
fn read_i8<R: std::io::Read>(r: &mut R) -> Result<i8> { Ok(read_u8(r)? as i8) }
fn read_bool<R: std::io::Read>(r: &mut R) -> Result<bool> { Ok(read_u8(r)? != 0) }
fn read_u16<R: std::io::Read>(r: &mut R) -> Result<u16> { let mut b=[0u8;2]; r.read_exact(&mut b)?; Ok(u16::from_be_bytes(b)) }
fn read_i16<R: std::io::Read>(r: &mut R) -> Result<i16> { Ok(read_u16(r)? as i16) }
fn read_i32<R: std::io::Read>(r: &mut R) -> Result<i32> { let mut b=[0u8;4]; r.read_exact(&mut b)?; Ok(i32::from_be_bytes(b)) }
fn read_i64<R: std::io::Read>(r: &mut R) -> Result<i64> { let mut b=[0u8;8]; r.read_exact(&mut b)?; Ok(i64::from_be_bytes(b)) }
fn read_f32<R: std::io::Read>(r: &mut R) -> Result<f32> { let mut b=[0u8;4]; r.read_exact(&mut b)?; Ok(f32::from_be_bytes(b)) }
fn read_f64<R: std::io::Read>(r: &mut R) -> Result<f64> { let mut b=[0u8;8]; r.read_exact(&mut b)?; Ok(f64::from_be_bytes(b)) }
fn read_b17_string<R: std::io::Read>(r: &mut R) -> Result<String> {
    let len = read_u16(r)? as usize;
    let mut chars = Vec::with_capacity(len);
    for _ in 0..len { chars.push(read_u16(r)?); }
    String::from_utf16(&chars).map_err(|e| crate::MelonError::Parse(format!("invalid UTF-16 string: {e}")))
}

fn read_payload_into<R: std::io::Read>(buf: &mut ByteBuf, r: &mut R, id: u8) -> Result<()> {
    match id {
        0 => {}
        1 => { buf.write_i32(read_i32(r)?); let s=read_b17_string(r)?; buf.write_b17_string(&s)?; buf.write_i64(read_i64(r)?); buf.write_i8(read_i8(r)?); }
        2 => { let s=read_b17_string(r)?; buf.write_b17_string(&s)?; }
        3 => { let s=read_b17_string(r)?; buf.write_b17_string(&s)?; }
        4 => { buf.write_i64(read_i64(r)?); }
        6 => { buf.write_i32(read_i32(r)?); buf.write_i32(read_i32(r)?); buf.write_i32(read_i32(r)?); }
        8 => { buf.write_i16(read_i16(r)?); }
        9 => { buf.write_i8(read_i8(r)?); }
        10 => { buf.write_bool(read_bool(r)?); }
        11 => { buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_bool(read_bool(r)?); }
        12 => { buf.write_f32(read_f32(r)?); buf.write_f32(read_f32(r)?); buf.write_bool(read_bool(r)?); }
        13 => { buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_f64(read_f64(r)?); buf.write_f32(read_f32(r)?); buf.write_f32(read_f32(r)?); buf.write_bool(read_bool(r)?); }
        14 => { buf.write_i8(read_i8(r)?); buf.write_i32(read_i32(r)?); buf.write_i8(read_i8(r)?); buf.write_i32(read_i32(r)?); buf.write_i8(read_i8(r)?); }
        15 => {
            let x=read_i32(r)?; let y=read_i8(r)?; let z=read_i32(r)?; let direction=read_i8(r)?; let item_id=read_i16(r)?;
            buf.write_i32(x); buf.write_i8(y); buf.write_i32(z); buf.write_i8(direction); buf.write_i16(item_id);
            if item_id >= 0 { buf.write_i8(read_i8(r)?); buf.write_i16(read_i16(r)?); }
        }
        16 => { buf.write_i16(read_i16(r)?); }
        50 => { buf.write_i32(read_i32(r)?); buf.write_i32(read_i32(r)?); buf.write_bool(read_bool(r)?); }
        51 => {
            let x=read_i32(r)?; let y=read_i16(r)?; let z=read_i32(r)?;
            let xs=read_u8(r)?; let ys=read_u8(r)?; let zs=read_u8(r)?;
            let len=read_i32(r)?;
            if len < 0 { return Err(crate::MelonError::Parse(format!("negative MapChunk compressed size: {len}"))); }
            let mut data=vec![0u8; len as usize]; r.read_exact(&mut data)?;
            buf.write_i32(x); buf.write_i16(y); buf.write_i32(z);
            buf.write_u8(xs); buf.write_u8(ys); buf.write_u8(zs);
            buf.write_i32(len); buf.write_bytes(&data);
        }
        52 => {
            let cx=read_i32(r)?; let cz=read_i32(r)?; let count=read_u16(r)? as usize;
            buf.write_i32(cx); buf.write_i32(cz); buf.write_u16(count as u16);
            for _ in 0..count { buf.write_i16(read_i16(r)?); }
            let mut types=vec![0u8;count]; r.read_exact(&mut types)?; buf.write_bytes(&types);
            let mut meta=vec![0u8;count]; r.read_exact(&mut meta)?; buf.write_bytes(&meta);
        }
        53 => { buf.write_i32(read_i32(r)?); buf.write_i8(read_i8(r)?); buf.write_i32(read_i32(r)?); buf.write_i8(read_i8(r)?); buf.write_i8(read_i8(r)?); }
        255 => { let s=read_b17_string(r)?; buf.write_b17_string(&s)?; }
        _ => return Err(crate::MelonError::Parse(format!("unsupported/unknown packet id: {id}"))),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(pkt: Packet) {
        let mut buf = ByteBuf::new();
        pkt.write(&mut buf).unwrap();
        let mut r = ByteBuf::from_vec(buf.into_inner());
        let decoded = Packet::read(&mut r).unwrap();
        assert_eq!(decoded, pkt);
        assert_eq!(r.remaining(), 0);
    }

    #[test] fn keepalive_roundtrip() { roundtrip(Packet::KeepAlive); }
    #[test] fn login_roundtrip() {
        roundtrip(Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 123456789, dimension: 0 });
    }
    #[test] fn handshake_roundtrip() { roundtrip(Packet::Handshake { username_or_hash: "-".into() }); }
    #[test] fn chat_roundtrip() { roundtrip(Packet::Chat { message: "hello melon".into() }); }
    #[test] fn time_roundtrip() { roundtrip(Packet::TimeUpdate { time: 12345 }); }
    #[test] fn spawn_position_roundtrip() { roundtrip(Packet::SpawnPosition { x: 1, y: 64, z: -2 }); }
    #[test] fn health_roundtrip() { roundtrip(Packet::UpdateHealth { health: 20 }); }
    #[test] fn respawn_roundtrip() { roundtrip(Packet::Respawn { dimension: 0 }); }
    #[test] fn player_packets_roundtrip() {
        roundtrip(Packet::PlayerOnGround { on_ground: true });
        roundtrip(Packet::PlayerPosition { x: 1.0, y: 2.0, stance: 3.62, z: 4.0, on_ground: false });
        roundtrip(Packet::PlayerLook { yaw: 90.0, pitch: -45.0, on_ground: true });
        roundtrip(Packet::PlayerPositionLook { x: 1.0, y: 2.0, stance: 3.62, z: 4.0, yaw: 90.0, pitch: -45.0, on_ground: true });

        roundtrip(Packet::PlayerDigging { status: 2, x: 10, y: 64, z: -3, face: 1 });
        roundtrip(Packet::PlayerBlockPlacement { x: 10, y: 64, z: -3, direction: 1, item_id: 3, amount: 1, damage: 0 });
        roundtrip(Packet::HoldingChange { slot_id: 4 });
    }
    #[test] fn prechunk_roundtrip() { roundtrip(Packet::PreChunk { chunk_x: 1, chunk_z: -2, load: true }); }
    #[test] fn block_change_roundtrip() { roundtrip(Packet::BlockChange { x: 10, y: 64, z: -5, block_type: 3, block_metadata: 2 }); }
    #[test] fn multiblock_change_roundtrip() {
        roundtrip(Packet::MultiBlockChange { chunk_x: 0, chunk_z: 0, coords: vec![1,2], types: vec![3,4], metadata: vec![0,1] });
    }
    #[test] fn mapchunk_roundtrip() {
        roundtrip(Packet::MapChunk { x: 0, y: 0, z: 0, x_size_minus1: 15, y_size_minus1: 127, z_size_minus1: 15, compressed_data: vec![1,2,3,4] });
    }
    #[test] fn disconnect_roundtrip() { roundtrip(Packet::Disconnect { reason: "Server closed".into() }); }
}
