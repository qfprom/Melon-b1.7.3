use melon_core::packets::Packet;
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

        // Minimal session: handshake + login, chunk setup, keepalive roundtrip, disconnect.
        let hs = Packet::read_from(&mut stream).expect("server read handshake");
        Packet::Handshake { username_or_hash: "-".into() }.write_to(&mut stream).expect("server write handshake");
        let login = Packet::read_from(&mut stream).expect("server read login");
        Packet::Login { protocol_version: 14, username: "".into(), map_seed: 97123456, dimension: 0 }
            .write_to(&mut stream).expect("server write login");
        Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }.write_to(&mut stream).expect("server write prechunk");
        Packet::SpawnPosition { x: 0, y: 64, z: 0 }.write_to(&mut stream).expect("server write spawn");
        Packet::PlayerPositionLook { x: 0.0, y: 65.62, stance: 67.24, z: 0.0, yaw: 0.0, pitch: 0.0, on_ground: false }
            .write_to(&mut stream).expect("server write poslook");
        Packet::BlockChange { x: 0, y: 64, z: 0, block_type: 1, block_metadata: 0 }.write_to(&mut stream).expect("server write blockchange");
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
    let spawn = Packet::read_from(&mut client).expect("client read spawn");
    let poslook = Packet::read_from(&mut client).expect("client read poslook");
    let block = Packet::read_from(&mut client).expect("client read blockchange");
    let keepalive = Packet::read_from(&mut client).expect("client read keepalive");
    Packet::KeepAlive.write_to(&mut client).expect("client write keepalive");
    let disconnect = Packet::read_from(&mut client).expect("client read disconnect");

    let (hs, login, client_keepalive) = server.join().expect("join server");

    assert_eq!(hs, Packet::Handshake { username_or_hash: "Player".into() });
    assert_eq!(hs_resp, Packet::Handshake { username_or_hash: "-".into() });
    assert_eq!(login, Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 });
    assert_eq!(login_resp, Packet::Login { protocol_version: 14, username: "".into(), map_seed: 97123456, dimension: 0 });
    assert_eq!(prechunk, Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true });
    assert_eq!(spawn, Packet::SpawnPosition { x: 0, y: 64, z: 0 });
    assert_eq!(poslook, Packet::PlayerPositionLook { x: 0.0, y: 65.62, stance: 67.24, z: 0.0, yaw: 0.0, pitch: 0.0, on_ground: false });
    assert_eq!(block, Packet::BlockChange { x: 0, y: 64, z: 0, block_type: 1, block_metadata: 0 });
    assert_eq!(keepalive, Packet::KeepAlive);
    assert_eq!(client_keepalive, Packet::KeepAlive);
    assert_eq!(disconnect, Packet::Disconnect { reason: "Loopback session complete".into() });
}
