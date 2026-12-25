//! Drives `NetClient` with a random stream of server packets for tools/test_client_parity.py.
//!
//! Arguments: seed and ticks. The output is the script itself (B body, A action, P packet, T end of a tick) and our
//! results: O packets that the client sent in this tick, S its state after the tick. The Java side runs the same
//! script through the game's own handler.

use melon_core::digging::{Digging, Ground};
use melon_core::java_random::JavaRandom;
use melon_core::net::adapter::ClientWorld;
use melon_core::net::client::{Body, ClientEvent, NetClient, EYE_HEIGHT};
use melon_core::net::codec::StreamDecoder;
use melon_core::net::region::{self, Region};
use melon_core::net::wire::{MetaValue, WireItem};
use melon_core::packets::{BlockRecord, Packet, Side};
use melon_core::world::World;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const REACH: i32 = 3;
const DIRT_BY_HAND: f32 = 1.0 / 0.5 / 30.0;

/// Digging in the probe's world, reported like the client's multiplayer does.
struct Mine<'a> {
    net: &'a mut NetClient,
    world: &'a mut World,
}

impl Ground for Mine<'_> {
    fn is_remote(&self) -> bool {
        true
    }
    fn block_id(&self, (x, y, z): (i32, i32, i32)) -> u8 {
        ClientWorld::block(self.world, x, y, z).0
    }
    fn dig_speed(&self, _: (i32, i32, i32)) -> f32 {
        DIRT_BY_HAND
    }
    fn report_slot(&mut self) {
        self.net.sync_slot();
    }
    fn hit(&mut self, at: (i32, i32, i32), face: i32) {
        self.net.dig_packet(0, at, face as u8);
    }
    fn click(&mut self, _: (i32, i32, i32)) {}
    fn break_block(&mut self, at: (i32, i32, i32), face: i32, dug: bool) {
        if dug {
            self.net.dig_packet(2, at, face as u8);
        }
        self.net.predict(self.world, at, 0, 0);
    }
    fn tap(&mut self, _: u8, _: (i32, i32, i32)) {}
}

struct Script {
    random: JavaRandom,
    packets: Vec<Packet>,
    window: Option<(i8, i8)>,
    next_window: i8,
    next_id: i32,
    players: Vec<i32>,
    dimension: i8,
    /// Ticks until the position packet ends the loading.
    loading: i32,
    chunks: Vec<(i32, i32)>,
}

impl Script {
    fn below(&mut self, n: i32) -> i32 {
        self.random.next_i32_bound(n)
    }

    fn chance(&mut self, n: i32) -> bool {
        self.below(n) == 0
    }

    fn item(&mut self) -> Option<WireItem> {
        const IDS: [i16; 10] = [17, 5, 4, 280, 263, 15, 306, 264, 50, 35];
        if self.chance(4) {
            return None;
        }
        let id = IDS[self.below(10) as usize];
        let count = if id == 306 { 1 } else { 1 + self.below(64) as i8 };
        let damage = if id == 306 { self.below(100) as i16 } else if matches!(id, 17 | 35) { self.below(3) as i16 } else { 0 };
        Some(WireItem::new(id, count, damage))
    }

    fn enter_world(&mut self) {
        self.players.clear();
        self.window = None;
        self.chunks = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z))).collect();
        // Sometimes long enough for a keep-alive or two.
        self.loading = 8 + self.below(40);
    }

    fn send(&mut self, packet: Packet) {
        self.packets.push(packet);
    }

    fn chunk(&mut self, cx: i32, cz: i32) {
        let region = Region::chunk(cx, cz);
        let mut raw = vec![0u8; region.raw_len()];
        for column in 0..256 {
            (0..64).for_each(|y| raw[column << 7 | y] = if y < 60 { 1 } else { 3 });
        }
        for _ in 0..200 {
            let at = self.below(32768) as usize;
            if at % 128 < 60 {
                raw[at] = [3, 4, 5, 17, 35][self.below(5) as usize];
                raw[32768 + at / 2] = self.below(256) as u8;
            }
        }
        // Metadata under blocks without any stays, as on the wire.
        self.send(Packet::PreChunk { chunk_x: cx, chunk_z: cz, load: true });
        self.send(Packet::MapChunk {
            x: cx * 16, y: 0, z: cz * 16, x_size_minus1: 15, y_size_minus1: 127, z_size_minus1: 15,
            compressed_data: region::compress(&raw),
        });
    }

    fn place(&mut self) {
        let (x, z) = (self.below(200) as f64 / 10.0 - 10.0, self.below(200) as f64 / 10.0 - 10.0);
        let on_ground = self.chance(2);
        let y = 70.0 + self.below(100) as f64 / 7.0;
        let (yaw, pitch) = (self.below(720) as f32 - 360.0, self.below(180) as f32 - 90.0);
        self.send(Packet::PlayerPositionLook { x, y, stance: y - EYE_HEIGHT, z, yaw, pitch, on_ground });
    }

    fn someone(&mut self) -> i32 {
        if self.players.is_empty() || self.chance(20) { 5555 } else { self.players[self.random.next_i32_bound(self.players.len() as i32) as usize] }
    }

    fn block_place(&mut self) -> (i32, i32, i32) {
        (self.below(40) - 20, 1 + self.below(58), self.below(40) - 20)
    }

    fn news(&mut self) {
        let byte = |s: &mut Self| s.below(256) as u8 as i8;
        match self.below(24) {
            0 if self.players.len() < 6 => {
                let entity_id = self.next_id;
                self.next_id += 1;
                self.players.push(entity_id);
                let packet = Packet::SpawnPlayer {
                    entity_id, name: format!("p{entity_id}"), x: self.below(640) - 320, y: 64 * 32 + self.below(320),
                    z: self.below(640) - 320, yaw: byte(self), pitch: byte(self), held_item: [0, 4, 280][self.below(3) as usize],
                };
                self.send(packet);
            }
            1 if self.chance(3) => {
                let entity_id = self.someone();
                self.players.retain(|p| *p != entity_id);
                self.send(Packet::DestroyEntity { entity_id });
            }
            2..=4 => {
                let entity_id = self.someone();
                let [dx, dy, dz] = [self.below(41) - 20, self.below(9) - 4, self.below(41) - 20].map(|v| v as i8);
                self.send(Packet::EntityMove { entity_id, dx, dy, dz });
            }
            5..=7 => {
                let entity_id = self.someone();
                let [dx, dy, dz] = [self.below(41) - 20, self.below(9) - 4, self.below(41) - 20].map(|v| v as i8);
                let packet = Packet::EntityMoveLook { entity_id, dx, dy, dz, yaw: byte(self), pitch: byte(self) };
                self.send(packet);
            }
            8 => {
                let packet = Packet::EntityLook { entity_id: self.someone(), yaw: byte(self), pitch: byte(self) };
                self.send(packet);
            }
            9 => {
                let packet = Packet::EntityTeleport {
                    entity_id: self.someone(), x: self.below(640) - 320, y: 64 * 32 + self.below(320), z: self.below(640) - 320,
                    yaw: byte(self), pitch: byte(self),
                };
                self.send(packet);
            }
            10 => {
                let packet = Packet::EntityMetadata { entity_id: self.someone(), metadata: vec![(0, MetaValue::Byte(self.below(8) as i8 & 2))] };
                self.send(packet);
            }
            11 => {
                let (item_id, damage) = [(-1, 0), (17, 2), (280, 0), (306, 40)][self.below(4) as usize];
                let packet = Packet::EntityEquipment { entity_id: self.someone(), slot: self.below(5) as i16, item_id, damage };
                self.send(packet);
            }
            12 => {
                let (x, y, z) = self.block_place();
                let block_type = [0, 3, 4, 5, 35][self.below(5) as usize];
                let block_metadata = if block_type == 35 { self.below(16) as u8 } else { 0 };
                self.send(Packet::BlockChange { x, y: y as u8, z, block_type, block_metadata });
            }
            13 => {
                let (chunk_x, chunk_z) = (self.below(4) - 2, self.below(4) - 2);
                let records = (0..self.below(12)).map(|_| {
                    BlockRecord::new(self.below(16), 1 + self.below(58), self.below(16), [0, 3, 35][self.below(3) as usize], self.below(16) as u8)
                }).collect();
                self.send(Packet::MultiBlockChange { chunk_x, chunk_z, records });
            }
            14 if self.chance(4) => {
                let (x, y, z) = self.block_place();
                let destroyed = (0..self.below(20)).map(|_| (self.below(5) as i8 - 2, self.below(3) as i8 - 1, self.below(5) as i8 - 2)).collect();
                let packet = Packet::Explosion { x: x as f64 + 0.7, y: y as f64 + 0.3, z: z as f64 - 0.4, radius: 3.0, destroyed };
                self.send(packet);
            }
            15 => {
                let (window_id, len) = self.window.map_or((0, 45), |(id, len)| if self.random.next_i32_bound(3) == 0 { (0, 45) } else { (id, len as i32) });
                let packet = Packet::SetSlot { window_id, slot: self.below(len) as i16, item: self.item() };
                self.send(packet);
            }
            16 if self.chance(3) => {
                let packet = Packet::SetSlot { window_id: -1, slot: -1, item: self.item() };
                self.send(packet);
            }
            17 if self.chance(3) => {
                let (window_id, len) = self.window.filter(|_| self.random.next_i32_bound(2) == 0).map_or((0, 45), |(id, len)| (id, len as i32));
                let items = (0..len).map(|_| if self.chance(2) { None } else { self.item() }).collect();
                self.send(Packet::WindowItems { window_id, items });
            }
            18 if self.window.is_none() => {
                let (kind, slots) = [(0, 27), (0, 54), (1, 9), (2, 3), (3, 9)][self.below(5) as usize];
                let own = if kind == 1 { 10 } else { slots };
                self.next_window = self.next_window % 100 + 1;
                self.window = Some((self.next_window, own + 36));
                self.send(Packet::OpenWindow { window_id: self.next_window, kind, title: "Box".into(), slots });
            }
            19 if self.window.is_some() && self.chance(4) => {
                let window_id = self.window.take().map_or(0, |w| w.0);
                self.send(Packet::CloseWindow { window_id });
            }
            20 => {
                let window_id = self.window.filter(|_| self.random.next_i32_bound(2) == 0).map_or(0, |w| w.0);
                let packet = Packet::Transaction { window_id, action: self.below(50) as i16, accepted: self.chance(2) };
                self.send(packet);
            }
            21 => {
                let packet = Packet::UpdateHealth { health: 1 + self.below(20) as i16 };
                self.send(packet);
            }
            22 => {
                let packet = match self.below(3) {
                    0 => Packet::TimeUpdate { time: self.below(100_000) as i64 },
                    1 => Packet::SpawnPosition { x: self.below(1000), y: self.below(128), z: self.below(1000) },
                    _ => Packet::GameState { reason: 1 + self.below(2) as i8 },
                };
                self.send(packet);
            }
            23 if self.chance(4) => self.place(),
            _ => {}
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn java_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |h, v| h.wrapping_mul(31).wrapping_add(*v as i8 as i32))
}

fn show(item: &Option<WireItem>) -> String {
    item.map_or("-".into(), |i| format!("{}x{}:{}", i.id, i.count, i.damage))
}

fn state(net: &NetClient, world: &World, with_blocks: bool) -> String {
    let mut out = format!(
        "time={} spawn={:?} rain={} health={} own={} dim={} vehicle={} held={} window=",
        net.time, net.spawn, net.raining, net.health.map_or("-".into(), |h| h.to_string()), net.entity_id, net.dimension,
        net.vehicle.unwrap_or(-1), net.held_slot(),
    ).replace(", ", ",");
    let window = net.window();
    out += &window.slots.iter().map(show).collect::<Vec<_>>().join(",");
    out += &format!(" cursor={}", show(&window.cursor));
    let mut entities: Vec<_> = net.entities().collect();
    entities.sort_by_key(|e| e.id);
    for e in entities {
        let [x, y, z] = e.pos.map(f64::to_bits);
        out += &format!(
            " e{}={:?},{x:x},{y:x},{z:x},{:x},{:x},{},{}",
            e.id, e.reported, e.yaw.to_bits(), e.pitch.to_bits(), e.flag(1), e.equipment.iter().map(show).collect::<Vec<_>>().join("/"),
        ).replace(", ", ",");
    }
    if with_blocks {
        let mut chunks: Vec<_> = world.chunks.iter().collect();
        chunks.sort_by_key(|(at, _)| **at);
        for ((cx, cz), c) in chunks {
            out += &format!(" c{cx},{cz}={}/{}", java_hash(&c.blocks), java_hash(c.data.as_raw()));
        }
    }
    out
}

/// Everything that the client wrote so far.
fn drain(stream: &mut TcpStream, decoder: &mut StreamDecoder) -> Vec<Packet> {
    let mut buffer = [0u8; 65536];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => decoder.feed(&buffer[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => panic!("{e}"),
        }
    }
    std::iter::from_fn(|| decoder.next_packet().expect("valid packets")).collect()
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<i64>().expect("number"));
    let (seed, ticks) = (args.next().unwrap_or(1), args.next().unwrap_or(400));
    let mut s = Script {
        random: JavaRandom::new(seed), packets: Vec::new(), window: None, next_window: 0, next_id: 100, players: Vec::new(),
        dimension: 0, loading: 0, chunks: Vec::new(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let mut net = NetClient::connect(listener.local_addr().expect("address"), "alice").expect("connect");
    let (mut stream, _) = listener.accept().expect("accept");
    stream.set_nodelay(true).expect("nodelay");
    let mut decoder = StreamDecoder::new(Side::Server);
    let mut world = World::new();
    let mut body = Body::standing(0.5, 70.0, 0.5);
    let mut digging: Option<((i32, i32, i32), i32)> = None;
    let mut hand = Digging::default();
    // The player came into a world without chunks, where his first turn is skipped.
    let mut fresh = false;
    let enters = |e: &ClientEvent| matches!(e, ClientEvent::Joined { .. } | ClientEvent::Respawned { world_changed: true, .. });

    for tick in 0..ticks {
        let playing = net.is_playing();
        let script_body = |body: &Body| {
            println!(
                "B {} {} {} {} {} {} {} {} {} {}", body.x, body.feet, body.eyes, body.z, body.yaw, body.pitch, body.on_ground,
                body.sneaking, body.motion[0], body.motion[2],
            );
        };
        if !playing && net.has_world() {
            // He falls while the terrain is on its way.
            if s.chance(3) {
                body.feet -= s.below(60) as f64 / 20.0;
                body.eyes = body.feet + EYE_HEIGHT;
            }
            if s.chance(6) {
                body.yaw += s.below(40) as f32 - 20.0;
            }
            script_body(&body);
        }
        // The player moves.
        if playing {
            if s.chance(2) {
                body.x += (s.below(21) - 10) as f64 / 50.0;
                body.z += (s.below(21) - 10) as f64 / 50.0;
                body.x = body.x.clamp(-12.0, 12.0);
                body.z = body.z.clamp(-12.0, 12.0);
                body.eyes = body.feet + EYE_HEIGHT;
            }
            if s.chance(3) {
                body.yaw += s.below(40) as f32 - 20.0;
                body.pitch = s.below(180) as f32 - 90.0;
            }
            if s.chance(15) {
                body.sneaking = !body.sneaking;
            }
            body.on_ground = digging.is_some() || s.chance(2);
            body.motion = [s.below(100) as f64 / 400.0, 0.0, s.below(100) as f64 / 400.0];
            script_body(&body);
            // Then it acts. These come after the movement packet of this tick on neither side: both queue in order.
            if let Some((at, left)) = digging {
                println!("A dig {} {} {}", at.0, at.1, at.2);
                // The strength needs an empty hand on plain dirt; the script clears the hand first.
                hand.hold(&mut Mine { net: &mut net, world: &mut world }, at, 1);
                digging = (left > 0).then_some((at, left - 1));
                if digging.is_none() {
                    println!("A nodig");
                    hand.stop(true);
                }
            } else {
                match s.below(12) {
                    0 | 1 | 2 => {
                        let len = net.window().slots.len() as i32;
                        let slot = if s.chance(12) { -999 } else { s.below(len) as i16 };
                        let (button, shift) = (s.below(2) as i8, slot >= 0 && s.chance(4));
                        println!("A click {slot} {button} {shift}");
                        net.click(slot, button, shift, || 0);
                    }
                    3 if s.chance(4) => {
                        println!("A close");
                        net.close_window();
                        s.window = None;
                    }
                    4 => {
                        let slot = s.below(9);
                        println!("A slot {slot}");
                        net.select_slot(slot as usize);
                    }
                    5 => {
                        println!("A chat line{tick}");
                        net.chat(&format!("line{tick}"));
                    }
                    6 => {
                        println!("A swing");
                        net.swing_arm();
                    }
                    7 => {
                        println!("A drop");
                        net.drop_item();
                    }
                    8 if !s.players.is_empty() => {
                        let id = s.someone();
                        if net.entity(id).is_some() {
                            println!("A attack {id}");
                            net.attack(id);
                        }
                    }
                    9 if net.held_item().is_none_or(|i| matches!(i.id, 280 | 263 | 264)) => {
                        println!("A use 1 59 1");
                        net.use_on_block((1, 59, 1), 1);
                    }
                    10 | 11 if net.held_item().is_none_or(|i| !matches!(i.id, 306)) => {
                        // Dirt lies on top everywhere.
                        let at = (s.below(12) - 6, 60 + s.below(4), s.below(12) - 6);
                        if ClientWorld::block(&world, at.0, at.1, at.2).0 == 3 && body.on_ground {
                            println!("A start {} {} {}", at.0, at.1, at.2);
                            hand.start(&mut Mine { net: &mut net, world: &mut world }, at, 1);
                            digging = Some((at, s.below(30)));
                        }
                    }
                    _ => {}
                }
            }
        }

        // The server speaks.
        match tick {
            0 => s.send(Packet::Handshake { username_or_hash: "-".into() }),
            1 => {
                s.send(Packet::Login { protocol_version: 7, username: String::new(), map_seed: 99, dimension: 0 });
                s.enter_world();
            }
            _ => {}
        }
        if s.loading > 0 {
            let rest = s.chunks.split_off(s.chunks.len().min(7));
            for (cx, cz) in std::mem::replace(&mut s.chunks, rest) {
                s.chunk(cx, cz);
            }
            s.loading -= 1;
            if s.loading == 0 {
                s.place();
            }
        } else if tick > 1 {
            (0..s.below(6)).for_each(|_| s.news());
            if s.chance(150) {
                let other = s.chance(2);
                if other {
                    s.dimension = -1 - s.dimension;
                }
                s.send(Packet::Respawn { dimension: s.dimension });
                digging = None;
                hand.stop(true);
                println!("N");
                if other {
                    s.enter_world();
                } else {
                    s.window = None;
                    s.place();
                }
            }
        }
        for packet in std::mem::take(&mut s.packets) {
            let bytes = packet.to_bytes().expect("encodes");
            println!("P {}", hex(&bytes));
            stream.write_all(&bytes).expect("write");
        }
        println!("T");
        std::thread::sleep(Duration::from_millis(2));
        if net.has_world() {
            net.sync_slot();
        }
        if net.is_waiting() {
            fresh |= net.wait(&mut world, &mut body).iter().any(enters);
        }
        if net.has_world() {
            body.ticked = !std::mem::take(&mut fresh);
            fresh |= net.tick(&mut world, &mut body).iter().any(enters);
        }
        assert!(!net.is_over(), "the client gave up");
        stream.set_nonblocking(true).expect("nonblocking");
        std::thread::sleep(Duration::from_millis(1));
        for packet in drain(&mut stream, &mut decoder) {
            println!("O {}", hex(&packet.to_bytes().expect("encodes")));
        }
        stream.set_nonblocking(false).expect("blocking");
        if tick > 0 {
            println!("S {}", state(&net, &world, tick % 10 == 0));
        }
    }
}
