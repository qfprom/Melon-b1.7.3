use crate::binio::ByteBuf;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketId {
    KeepAlive = 0,
    Login = 1,
    Handshake = 2,
    Chat = 3,
    Disconnect = 255,
}

impl PacketId {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::KeepAlive),
            1 => Some(Self::Login),
            2 => Some(Self::Handshake),
            3 => Some(Self::Chat),
            255 => Some(Self::Disconnect),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    KeepAlive,
    Login {
        protocol_version: i32,
        username: String,
        map_seed: i64,
        dimension: i8,
    },
    Handshake {
        username_or_hash: String,
    },
    Chat {
        message: String,
    },
    Disconnect {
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
            Packet::Disconnect { .. } => 255,
        }
    }

    pub fn write(&self, buf: &mut ByteBuf) -> Result<()> {
        buf.write_u8(self.id());
        match self {
            Packet::KeepAlive => {}
            Packet::Login { protocol_version, username, map_seed, dimension } => {
                buf.write_i32(*protocol_version);
                buf.write_java_utf(username)?;
                buf.write_i64(*map_seed);
                buf.write_i8(*dimension);
            }
            Packet::Handshake { username_or_hash } => {
                buf.write_java_utf(username_or_hash)?;
            }
            Packet::Chat { message } => {
                buf.write_java_utf(message)?;
            }
            Packet::Disconnect { reason } => {
                buf.write_java_utf(reason)?;
            }
        }
        Ok(())
    }

    pub fn read(buf: &mut ByteBuf) -> Result<Self> {
        let id = buf.read_u8()?;
        match id {
            0 => Ok(Packet::KeepAlive),
            1 => Ok(Packet::Login {
                protocol_version: buf.read_i32()?,
                username: buf.read_java_utf()?,
                map_seed: buf.read_i64()?,
                dimension: buf.read_i8()?,
            }),
            2 => Ok(Packet::Handshake { username_or_hash: buf.read_java_utf()? }),
            3 => Ok(Packet::Chat { message: buf.read_java_utf()? }),
            255 => Ok(Packet::Disconnect { reason: buf.read_java_utf()? }),
            _ => Err(crate::MelonError::Parse(format!("unsupported/unknown packet id: {id}"))),
        }
    }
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

    #[test]
    fn keepalive_roundtrip() { roundtrip(Packet::KeepAlive); }

    #[test]
    fn login_roundtrip() {
        roundtrip(Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 123456789, dimension: 0 });
    }

    #[test]
    fn handshake_roundtrip() { roundtrip(Packet::Handshake { username_or_hash: "-".into() }); }

    #[test]
    fn chat_roundtrip() { roundtrip(Packet::Chat { message: "hello melon".into() }); }

    #[test]
    fn disconnect_roundtrip() { roundtrip(Packet::Disconnect { reason: "Server closed".into() }); }
}
