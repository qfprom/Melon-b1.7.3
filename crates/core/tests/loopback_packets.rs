use melon_core::packets::Packet;
use std::net::{TcpListener, TcpStream};
use std::thread;

#[test]
fn loopback_handshake_login_chat_disconnect() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let hs = Packet::read_from(&mut stream).expect("read handshake");
        let login = Packet::read_from(&mut stream).expect("read login");
        let chat = Packet::read_from(&mut stream).expect("read chat");

        // respond
        let resp_login = Packet::Login { protocol_version: 14, username: "Server".into(), map_seed: 0, dimension: 0 };
        resp_login.write_to(&mut stream).expect("write login");
        Packet::SpawnPosition { x: 0, y: 64, z: 0 }.write_to(&mut stream).expect("write spawn");
        Packet::Chat { message: "Welcome".into() }.write_to(&mut stream).expect("write chat");
        Packet::Disconnect { reason: "bye".into() }.write_to(&mut stream).expect("write dc");

        (hs, login, chat)
    });

    let mut client = TcpStream::connect(addr).expect("connect");
    Packet::Handshake { username_or_hash: "Player".into() }.write_to(&mut client).expect("send hs");
    Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 }.write_to(&mut client).expect("send login");
    Packet::Chat { message: "hello".into() }.write_to(&mut client).expect("send chat");

    let resp_login = Packet::read_from(&mut client).expect("resp login");
    let spawn = Packet::read_from(&mut client).expect("spawn");
    let welcome = Packet::read_from(&mut client).expect("welcome");
    let dc = Packet::read_from(&mut client).expect("dc");

    let (hs, login, chat) = server.join().expect("join");

    assert_eq!(hs, Packet::Handshake { username_or_hash: "Player".into() });
    assert_eq!(login, Packet::Login { protocol_version: 14, username: "Player".into(), map_seed: 0, dimension: 0 });
    assert_eq!(chat, Packet::Chat { message: "hello".into() });
    assert_eq!(resp_login, Packet::Login { protocol_version: 14, username: "Server".into(), map_seed: 0, dimension: 0 });
    assert_eq!(spawn, Packet::SpawnPosition { x: 0, y: 64, z: 0 });
    assert_eq!(welcome, Packet::Chat { message: "Welcome".into() });
    assert_eq!(dc, Packet::Disconnect { reason: "bye".into() });
}
