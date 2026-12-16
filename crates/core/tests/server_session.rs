use melon_core::packets::Packet;
use melon_core::world::Chunk;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

#[test]
fn minimal_headless_server_session_loopback() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    listener.set_nonblocking(false).unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        stream.set_write_timeout(Some(Duration::from_secs(2))).unwrap();

        let mut chunk = Chunk::new(0, 0);
        chunk.generate_flat().expect("flat chunk");
        let map_chunk = chunk.to_map_chunk_packet().expect("map chunk packet");

        let hs = Packet::read_from(&mut stream).expect("server read handshake");
        Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream).expect("server write handshake");
        let login = Packet::read_from(&mut stream).expect("server read login");
        Packet::Login { protocol_version: 14, username: "".into(), map_seed: 97123456, dimension: 0 }
            .write_to(&mut stream).expect("server write login");
        Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }.write_to(&mut stream).expect("server write prechunk");
        map_chunk.write_to(&mut stream).expect("server write mapchunk");
        Packet::SpawnPosition { x: 0, y: 64, z: 0 }.write_to(&mut stream).expect("server write spawn");
        Packet::PlayerPositionLook { x: 0.0, y: 65.62, stance: 67.24, z: 0.0, yaw: 0.0, pitch: 0.0, on_ground: false }
            .write_to(&mut stream).expect("server write poslook");
        Packet::KeepAlive.write_to(&mut stream).expect("server write keepalive");
        let client_keepalive = Packet::read_from(&mut stream).expect("server read keepalive");
        Packet::Disconnect { reason: "Loopback session complete".into() }.write_to(&mut stream).expect("server write disconnect");
        (hs, login, client_keepalive)
    });

    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    client.set_write_timeout(Some(Duration::from_secs(2))).unwrap();

    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut client).expect("client write handshake");
    let hs_resp = Packet::read_from(&mut client).expect("client read handshake");
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }
        .write_to(&mut client).expect("client write login");
    let login_resp = Packet::read_from(&mut client).expect("client read login");
    let prechunk = Packet::read_from(&mut client).expect("client read prechunk");
    let mapchunk = Packet::read_from(&mut client).expect("client read mapchunk");
    let spawn = Packet::read_from(&mut client).expect("client read spawn");
    let poslook = Packet::read_from(&mut client).expect("client read poslook");
    let keepalive = Packet::read_from(&mut client).expect("client read keepalive");
    Packet::KeepAlive.write_to(&mut client).expect("client write keepalive");
    let disconnect = Packet::read_from(&mut client).expect("client read disconnect");

    let (hs, login, client_keepalive) = server.join().expect("join server");

    assert_eq!(hs, Packet::Handshake { username_or_hash: "Player".into() });
    assert_eq!(hs_resp, Packet::Handshake { username_or_hash: "-".into() });
    assert_eq!(login, Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 });
    assert_eq!(login_resp, Packet::Login { protocol_version: 14, username: "".into(), map_seed: 97123456, dimension: 0 });
    assert_eq!(prechunk, Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true });
    match mapchunk {
        Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
            assert_eq!((x,y,z), (0,0,0));
            assert_eq!((x_size_minus1,y_size_minus1,z_size_minus1), (15,127,15));
            let raw = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2).expect("inflate");
            let mut c = Chunk::new(0,0);
            c.apply_raw_payload(&raw).expect("apply");
            assert_eq!(c.get_block_id(0,4,0).unwrap(), 2);
            assert_eq!(c.get_block_id(0,0,0).unwrap(), 7);
        }
        other => panic!("expected MapChunk, got {other:?}"),
    }
    assert_eq!(spawn, Packet::SpawnPosition { x: 0, y: 64, z: 0 });
    assert_eq!(poslook, Packet::PlayerPositionLook { x: 0.0, y: 65.62, stance: 67.24, z: 0.0, yaw: 0.0, pitch: 0.0, on_ground: false });
    assert_eq!(keepalive, Packet::KeepAlive);
    assert_eq!(client_keepalive, Packet::KeepAlive);
    assert_eq!(disconnect, Packet::Disconnect { reason: "Loopback session complete".into() });
}

#[test]
fn loopback_login_sends_seeded_terrain_chunk() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut chunk = Chunk::new(0, 0);
        chunk.generate_simple_terrain(12345).expect("terrain");
        let map = chunk.to_map_chunk_packet().expect("map");
        let _hs = Packet::read_from(&mut stream).expect("hs");
        Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream).unwrap();
        let _login = Packet::read_from(&mut stream).expect("login");
        Packet::Login { protocol_version: 14, username: "".into(), map_seed: 12345, dimension: 0 }.write_to(&mut stream).unwrap();
        Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }.write_to(&mut stream).unwrap();
        map.write_to(&mut stream).unwrap();
        Packet::Disconnect { reason: "ok".into() }.write_to(&mut stream).unwrap();
    });
    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut client).unwrap();
    let _ = Packet::read_from(&mut client).unwrap();
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut client).unwrap();
    let _login = Packet::read_from(&mut client).unwrap();
    let pre = Packet::read_from(&mut client).unwrap();
    let map = Packet::read_from(&mut client).unwrap();
    let disc = Packet::read_from(&mut client).unwrap();
    assert_eq!(pre, Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true });
    match map {
        Packet::MapChunk { compressed_data, .. } => {
            let raw = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2).unwrap();
            let mut c = Chunk::new(0,0); c.apply_raw_payload(&raw).unwrap();
            let mut expected = Chunk::new(0,0); expected.generate_simple_terrain(12345).unwrap();
            assert_eq!(c.blocks, expected.blocks);
        }
        _ => panic!("expected mapchunk"),
    }
    assert_eq!(disc, Packet::Disconnect { reason: "ok".into() });
    server.join().unwrap();
}

#[test]
fn loopback_login_sends_beta_shape_chunk() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut chunk = Chunk::new(0, 0);
        chunk.generate_beta_shape(12345).expect("terrain");
        let map = chunk.to_map_chunk_packet().expect("map");
        let _hs = Packet::read_from(&mut stream).expect("hs");
        Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream).unwrap();
        let _login = Packet::read_from(&mut stream).expect("login");
        Packet::Login { protocol_version: 14, username: "".into(), map_seed: 12345, dimension: 0 }.write_to(&mut stream).unwrap();
        Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }.write_to(&mut stream).unwrap();
        map.write_to(&mut stream).unwrap();
        Packet::Disconnect { reason: "ok".into() }.write_to(&mut stream).unwrap();
    });
    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut client).unwrap();
    let _ = Packet::read_from(&mut client).unwrap();
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut client).unwrap();
    let _login = Packet::read_from(&mut client).unwrap();
    let _pre = Packet::read_from(&mut client).unwrap();
    let map = Packet::read_from(&mut client).unwrap();
    let _disc = Packet::read_from(&mut client).unwrap();
    match map {
        Packet::MapChunk { compressed_data, .. } => {
            let raw = melon_core::world::inflate_zlib(&compressed_data, 16*128*16*5/2).unwrap();
            let mut c = Chunk::new(0,0); c.apply_raw_payload(&raw).unwrap();
            let mut expected = Chunk::new(0,0); expected.generate_beta_shape(12345).unwrap();
            assert_eq!(c.blocks, expected.blocks);
        }
        _ => panic!("expected mapchunk"),
    }
    server.join().unwrap();
}

#[test]
fn packet_roundtrip_multiple_frames_in_buffer() {
    let mut buf: Vec<u8> = Vec::new();
    Packet::KeepAlive.write_to(&mut buf).unwrap();
    Packet::Chat { message: "hello".into() }.write_to(&mut buf).unwrap();
    Packet::Disconnect { reason: "bye".into() }.write_to(&mut buf).unwrap();
    let mut cur = std::io::Cursor::new(buf);
    assert_eq!(Packet::read_from(&mut cur).unwrap(), Packet::KeepAlive);
    assert_eq!(Packet::read_from(&mut cur).unwrap(), Packet::Chat { message: "hello".into() });
    assert_eq!(Packet::read_from(&mut cur).unwrap(), Packet::Disconnect { reason: "bye".into() });
}

#[test]
fn two_clients_can_handshake_and_login_sequentially() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = thread::spawn(move || {
        for name in ["P1", "P2"] {
            let (mut stream, _) = listener.accept().expect("accept");
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let hs = Packet::read_from(&mut stream).expect("hs");
            assert_eq!(hs, Packet::Handshake { username_or_hash: name.into() });
            Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream).unwrap();
            let login = Packet::read_from(&mut stream).expect("login");
            assert_eq!(login, Packet::Login { protocol_version: 14, username: name.into(), map_seed: 0, dimension: 0 });
            Packet::Login { protocol_version: 14, username: "".into(), map_seed: 1, dimension: 0 }.write_to(&mut stream).unwrap();
            Packet::Disconnect { reason: "ok".into() }.write_to(&mut stream).unwrap();
        }
    });

    for name in ["P1", "P2"] {
        let mut client = TcpStream::connect(addr).expect("connect");
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        Packet::Handshake { username_or_hash: name.into() }.write_to(&mut client).unwrap();
        let hs = Packet::read_from(&mut client).unwrap();
        assert_eq!(hs, Packet::Handshake { username_or_hash: "-".into() });
        Packet::Login { protocol_version: 14, username: name.into(), map_seed: 0, dimension: 0 }.write_to(&mut client).unwrap();
        let login = Packet::read_from(&mut client).unwrap();
        assert_eq!(login, Packet::Login { protocol_version: 14, username: "".into(), map_seed: 1, dimension: 0 });
        let disc = Packet::read_from(&mut client).unwrap();
        assert_eq!(disc, Packet::Disconnect { reason: "ok".into() });
    }
    server.join().unwrap();
}
