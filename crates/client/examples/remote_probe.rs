//! Plays the script of tools/test_remote_parity.py with the client's own session on a server.
//!
//! Standard input: P is a packet that comes in this tick, A something the player does, T the end of a tick. The first
//! tick holds the login and the land, the second the player's place in the world. Both show nothing. Output per tick: O for each packet
//! that the client sends, apart from its steps, then S for what it has in the world.

use melon_client::gui::Stack;
use melon_client::input::MoveInput;
use melon_client::options::Options;
use melon_client::play::records::Records;
use melon_client::play::remote::RemoteLoader;
use melon_client::plug::{Joining, LoadStep, Loader, Session};
use melon_core::entity::EntityKind;
use melon_core::net::codec::StreamDecoder;
use melon_core::packets::{Packet, Side};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::{Duration, Instant};

const MAP: i32 = 358;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

fn bits(values: [[f64; 3]; 3]) -> String {
    values.concat().iter().map(|v| format!("{:x}", v.to_bits())).collect::<Vec<_>>().join(",")
}

fn show(s: &Option<Stack>) -> String {
    s.as_ref().map_or("-".into(), |s| format!("{}x{}:{}", s.id, s.count, s.damage))
}

fn state(s: &dyn Session) -> String {
    let (world, window) = (s.world(), s.window());
    let me = s.player_entity().expect("a player");
    let mut out = format!("window={}", window.slots.iter().map(show).collect::<Vec<_>>().join(","));
    let places = |e: &melon_core::entity::Entity| bits([[e.x, e.y, e.z], [e.prev_x, e.prev_y, e.prev_z], e.drawn_from]);
    write!(out, " cursor={} me={}", show(&window.cursor), places(me)).unwrap();
    let all = window.slots.iter().chain([&window.cursor]).flatten();
    let maps: BTreeSet<i16> = all.filter(|s| s.id == MAP).map(|s| s.damage as i16).collect();
    for id in maps {
        write!(out, " map{id}=").unwrap();
        match world.maps.maps.get(&id) {
            Some(m) => write!(out, "{},{},{},{}", m.center_x, m.center_z, m.dimension, m.scale).unwrap(),
            None => out.push('-'),
        }
    }
    let seen: BTreeMap<_, _> = world.entities.iter().filter(|e| e.id != me.id && !e.dead).map(|e| (e.id, e)).collect();
    for e in seen.values() {
        let name = if matches!(e.kind, EntityKind::Player(_)) { "Player" } else { e.kind.save_name().unwrap_or("null") };
        write!(out, " e{}={name},{},{:x},{:x}", e.id, places(e), e.yaw.to_bits(), e.pitch.to_bits()).unwrap();
    }
    for (x, z) in (0..256).map(|i| (i >> 4, i & 15)) {
        for y in 60..80 {
            let id = world.block_id(x, y, z);
            if id != 0 {
                write!(out, " b{x},{y},{z}={id}:{}", world.block_meta(x, y, z)).unwrap();
            }
        }
    }
    out
}

fn act(s: &mut dyn Session, words: &[&str]) {
    let number = |i: usize| words[i].parse::<i32>().expect("number");
    match words[1] {
        "slot" => s.select_slot(number(2)),
        "click" => s.click_window(number(2), number(3), words[4] == "true"),
        "swing" => s.swing(),
        other => panic!("{other}"),
    }
}

fn drain(stream: &mut TcpStream, decoder: &mut StreamDecoder) -> Vec<Packet> {
    let mut part = [0; 65536];
    stream.set_nonblocking(true).expect("nonblocking");
    loop {
        match stream.read(&mut part) {
            Ok(0) => panic!("the client hung up"),
            Ok(n) => decoder.feed(&part[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => panic!("{e}"),
        }
    }
    stream.set_nonblocking(false).expect("blocking");
    std::iter::from_fn(|| decoder.next_packet().expect("valid packets")).collect()
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("address").port();
    let mut loader = RemoteLoader::start("127.0.0.1", port, "alice", Rc::new(RefCell::new(Records::in_memory())));
    let (mut stream, _) = listener.accept().expect("accept");
    stream.set_nodelay(true).expect("nodelay");
    let mut decoder = StreamDecoder::new(Side::Server);
    let (mut joined, mut session) = (false, None::<Box<dyn Session>>);
    let (mut packets, mut acts) = (Vec::new(), Vec::new());
    let script = std::io::read_to_string(std::io::stdin()).expect("script");
    for line in script.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        match words[0] {
            "P" => packets.extend(unhex(words[1])),
            "A" => acts.push(words),
            _ => {
                stream.write_all(&packets).expect("write");
                packets.clear();
                std::thread::sleep(Duration::from_millis(3));
                if let Some(s) = session.as_deref_mut() {
                    // The order of a tick in the game: the hands, what the player does, and then the world.
                    s.report_slot();
                    acts.drain(..).for_each(|words| act(s, &words));
                    s.tick(MoveInput::default(), &Options::default(), &mut |_| {});
                    s.drain_events(&mut Vec::new());
                    std::thread::sleep(Duration::from_millis(1));
                    for packet in drain(&mut stream, &mut decoder) {
                        let step = matches!(
                            packet,
                            Packet::KeepAlive {} | Packet::PlayerOnGround { .. } | Packet::PlayerPosition { .. }
                                | Packet::PlayerLook { .. } | Packet::PlayerPositionLook { .. }
                        );
                        if !step {
                            println!("O {}", hex(&packet.to_bytes().expect("encodes")));
                        }
                    }
                    println!("S {}", state(s));
                } else {
                    let end = Instant::now() + Duration::from_secs(20);
                    // The loader runs its own ticks, so the place goes out right after the one with the login.
                    session = loop {
                        assert!(Instant::now() < end, "the client got no place in the world");
                        match loader.poll() {
                            LoadStep::Ready(s) => break Some(s),
                            LoadStep::Failed { reason, .. } => panic!("{reason}"),
                            LoadStep::Working(p) if !joined && p.joining == Some(Joining::Downloading) => break None,
                            LoadStep::Working(_) => std::thread::sleep(Duration::from_millis(1)),
                        }
                    };
                    joined = true;
                    drain(&mut stream, &mut decoder);
                }
                println!("T");
            }
        }
    }
}
