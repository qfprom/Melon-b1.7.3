//! The headless client against the server, in lockstep on one thread. Only 127.0.0.1, and every wait has a limit.

use melon_core::net::adapter::ClientWorld;
use melon_core::net::client::{Body, ClientEvent, NetClient};
use melon_core::net::entity::EntityKind;
use melon_core::net::window::{WindowKind, OUTSIDE};
use melon_core::net::wire::WireItem;
use melon_core::packets::Packet;
use melon_core::world::World;
use melon_server::Server;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

#[allow(dead_code)]
#[path = "../examples/session_world.rs"]
mod session_world;

struct Seat {
    net: NetClient,
    world: World,
    body: Body,
    log: Vec<ClientEvent>,
}

impl Seat {
    fn saw(&self, test: impl Fn(&ClientEvent) -> bool) -> bool {
        self.log.iter().any(test)
    }

    fn count(&self, id: i16) -> i32 {
        self.net.inventory().iter().flatten().filter(|i| i.id == id).map(|i| i.count as i32).sum()
    }

    fn block(&self, x: i32, y: i32, z: i32) -> u8 {
        ClientWorld::block(&self.world, x, y, z).0
    }

    fn heard(&self, text: &str) -> bool {
        self.saw(|e| matches!(e, ClientEvent::Chat(line) if line.contains(text)))
    }
}

struct Table {
    dir: PathBuf,
    server: Server,
    console: mpsc::Sender<String>,
    seats: Vec<Seat>,
}

impl Table {
    fn new(name: &str, properties: &str) -> Self {
        Self::on(name, properties, session_world::make)
    }

    /// A server on a world of the harness.
    fn on(name: &str, properties: &str, make: fn(&std::path::Path)) -> Self {
        let dir = std::env::temp_dir().join(format!("melon_client_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!("server-ip=127.0.0.1\nserver-port=0\nonline-mode=false\nview-distance=3\nspawn-protection=0\n{properties}");
        std::fs::write(dir.join("server.properties"), text).unwrap();
        make(&dir.join("world"));
        let mut server = Server::start(&dir).unwrap();
        let (console, lines) = mpsc::channel();
        server.listen_to(lines);
        Self { dir, server, console, seats: Vec::new() }
    }

    /// Returns the seat number.
    fn join(&mut self, name: &str) -> usize {
        let net = NetClient::connect(self.server.address().unwrap(), name).unwrap();
        self.seats.push(Seat { net, world: World::new(), body: Body::standing(0.0, 64.0, 0.0), log: Vec::new() });
        self.seats.len() - 1
    }

    fn tick(&mut self) {
        self.server.tick();
        std::thread::sleep(Duration::from_millis(1));
        for seat in &mut self.seats {
            // The game reports a new slot at the start of a tick.
            seat.net.sync_slot();
            let news = seat.net.tick(&mut seat.world, &mut seat.body);
            seat.log.extend(news);
        }
        std::thread::sleep(Duration::from_millis(1));
        self.server.pump();
    }

    fn ticks(&mut self, n: usize) {
        (0..n).for_each(|_| self.tick());
    }

    #[track_caller]
    fn until(&mut self, what: &str, limit: usize, test: impl Fn(&[Seat]) -> bool) -> usize {
        for n in 0..limit {
            if test(&self.seats) {
                return n;
            }
            self.tick();
        }
        panic!("{what}: not after {limit} ticks");
    }

    #[track_caller]
    fn enter(&mut self, name: &str) -> usize {
        let i = self.join(name);
        self.until("position", 200, |s| s[i].net.is_playing());
        self.until("chunks", 200, |s| s[i].block(8, 63, 8) == 3);
        i
    }

    /// Slide along the flat ground in steps of a walking player.
    fn walk(&mut self, i: usize, x: f64, z: f64) {
        for _ in 0..400 {
            let body = &mut self.seats[i].body;
            let (dx, dz) = (x - body.x, z - body.z);
            let far = dx.hypot(dz);
            if far < 1e-9 {
                break;
            }
            let part = (0.2 / far).min(1.0);
            body.x += dx * part;
            body.z += dz * part;
            body.on_ground = true;
            self.tick();
        }
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        self.server.shut_down();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn two_players_share_a_world() {
    let mut t = Table::new("share", "");
    let a = t.enter("alice");
    let b = t.enter("bob");
    assert_eq!((t.seats[a].body.x, t.seats[a].body.feet.round()), (8.5, 64.0));
    assert_eq!((t.seats[a].count(4), t.seats[b].count(276)), (64, 1));
    assert_eq!(t.seats[a].net.health, Some(20));

    // Seeing each other move.
    let id = t.seats[a].net.entity_id;
    t.until("spawn", 20, |s| s[b].net.entity(id).is_some());
    t.walk(a, 11.0, 10.0);
    t.seats[a].body.sneaking = true;
    t.ticks(10);
    let seen = t.seats[b].net.entity(id).unwrap();
    assert!(matches!(&seen.kind, EntityKind::Player { name } if name == "alice"));
    assert!((seen.pos[0] - 11.0).abs() < 0.1 && (seen.pos[2] - 10.0).abs() < 0.1, "{:?}", seen.pos);
    assert!(seen.flag(1));
    t.seats[a].body.sneaking = false;
    assert_eq!(t.seats[a].log.iter().filter(|e| matches!(e, ClientEvent::Placed { .. })).count(), 1, "no corrections");

    t.seats[a].net.chat("hi");
    t.until("chat", 20, |s| s[b].heard("<alice> hi"));

    // A dug block stays away, a refused one comes back.
    let seat = &mut t.seats[a];
    seat.net.dig_packet(0, (11, 63, 10), 1);
    t.ticks(15);
    let seat = &mut t.seats[a];
    seat.net.dig_packet(2, (11, 63, 10), 1);
    seat.net.predict(&mut seat.world, (11, 63, 10), 0, 0);
    t.ticks(90);
    assert_eq!((t.seats[a].block(11, 63, 10), t.seats[b].block(11, 63, 10)), (0, 0));
    let seat = &mut t.seats[a];
    seat.net.predict(&mut seat.world, (9, 63, 9), 0, 0);
    assert_eq!(seat.block(9, 63, 9), 0);
    t.ticks(82);
    assert_eq!(t.seats[a].block(9, 63, 9), 3, "an unconfirmed change reverts");

    // Placing.
    t.seats[a].net.use_on_block((9, 63, 8), 1);
    t.until("placed block", 20, |s| s[a].block(9, 64, 8) == 4 && s[b].block(9, 64, 8) == 4 && s[a].count(4) == 63);

    t.seats[b].net.disconnect();
    t.until("leaving", 40, |s| s[a].heard("bob left the game."));
    assert!(t.seats[a].net.entity(t.seats[b].net.entity_id).is_none());
}

#[test]
fn windows_and_refused_clicks() {
    let mut t = Table::new("windows", "");
    let a = t.enter("alice");
    t.walk(a, 8.5, 10.0);
    t.seats[a].net.use_on_block((8, 64, 12), 2);
    t.until("chest", 20, |s| s[a].net.has_open_window() && s[a].net.window().slots[0].is_some());
    let net = &mut t.seats[a].net;
    assert_eq!(net.window().kind, WindowKind::Chest(3));
    net.click(0, 1, false, || 0);
    net.click(5, 0, false, || 0);
    net.click(1, 0, true, || 0);
    net.click(0, 0, false, || 0);
    net.click(OUTSIDE, 1, false, || 0);
    net.click(6, 0, false, || 0);
    let expected = net.window();
    t.ticks(10);
    let net = &mut t.seats[a].net;
    assert_eq!(net.window(), expected, "the server agrees");
    assert_eq!(net.window().slots[5], Some(WireItem::new(17, 4, 0)));
    assert_eq!(net.window().slots[6], Some(WireItem::new(17, 3, 0)));

    // A wrong idea of the inventory: the server refuses the click and sends the truth.
    let truth = net.held_item();
    net.set_held_item(Some(WireItem::new(57, 64, 0)));
    net.click(54, 0, false, || 0);
    t.ticks(10);
    let net = &mut t.seats[a].net;
    assert_eq!((net.held_item(), net.window().cursor), (None, truth), "the click itself still counts");
    net.click(54, 0, false, || 0);
    t.ticks(10);
    assert_eq!((t.seats[a].net.held_item(), t.seats[a].net.window().cursor), (truth, None));

    // Planks from a log in the own window.
    let net = &mut t.seats[a].net;
    net.click(5, 0, true, || 0);
    net.close_window();
    let log = (9..45).find(|&i| net.window().slots[i].is_some_and(|s| s.id == 17)).unwrap() as i16;
    net.click(log, 0, false, || 0);
    net.click(1, 0, false, || 0);
    net.click(0, 0, true, || 0);
    t.ticks(10);
    assert_eq!(t.seats[a].count(5), 4);
    t.seats[a].net.close_window();
    t.ticks(5);
    // Everything survives a new login.
    let before = *t.seats[a].net.inventory();
    t.seats[a].net.disconnect();
    t.ticks(5);
    let again = t.enter("alice");
    t.ticks(5);
    assert_eq!(*t.seats[again].net.inventory(), before);
}

#[test]
fn corrections_death_and_kicks() {
    let mut t = Table::new("death", "");
    let a = t.enter("alice");
    // Into the chest.
    t.walk(a, 8.5, 10.5);
    let placed = |s: &Seat| s.log.iter().filter(|e| matches!(e, ClientEvent::Placed { .. })).count();
    let before = placed(&t.seats[a]);
    t.seats[a].body.z = 12.5;
    t.until("correction", 20, |s| placed(&s[a]) > before);
    assert!(t.seats[a].body.z < 12.2);

    // Nothing hurts a player in the first three seconds.
    t.seats[a].net.chat("/kill");
    t.ticks(5);
    assert_eq!(t.seats[a].net.health, Some(20));
    t.ticks(60);
    t.seats[a].net.chat("/kill");
    t.until("death", 20, |s| s[a].net.health.is_some_and(|h| h <= 0));
    t.ticks(3);
    t.seats[a].net.respawn();
    t.until("respawn", 60, |s| s[a].saw(|e| matches!(e, ClientEvent::Respawned { world_changed: false, .. })));
    t.until("health", 60, |s| s[a].net.health == Some(20));
    assert_eq!(t.seats[a].count(4), 0);

    t.console.send("kick alice".into()).unwrap();
    t.until("kick", 40, |s| s[a].saw(|e| matches!(e, ClientEvent::Disconnected { kicked: true, .. })));
    assert!(t.seats[a].net.is_over());
    assert_eq!(t.seats[a].net.tick(&mut World::new(), &mut Body::standing(0.0, 0.0, 0.0)), vec![]);
}

/// The server closes the window of somebody who dies, and what he had in the cursor or the grid falls out.
#[test]
fn death_closes_windows() {
    let mut t = Table::new("death_windows", "");
    let (a, b) = (t.enter("alice"), t.enter("bob"));
    let lies = |s: &Seat, id: i16, count: i8| {
        s.net.entities().filter(|e| matches!(&e.kind, EntityKind::Item(i) if (i.id, i.count) == (id, count))).count()
    };
    t.walk(a, 8.5, 10.0);
    t.seats[a].net.use_on_block((8, 64, 12), 2);
    t.until("chest", 20, |s| s[a].net.has_open_window() && s[a].net.window().slots[1].is_some());
    // The first three seconds are safe.
    t.ticks(60);
    let held = t.seats[a].net.window().slots[1].expect("diamonds");
    t.seats[a].net.click(1, 0, false, || 0);
    // One of a stack into the grid.
    let net = &mut t.seats[b].net;
    let slot = (9..45).find(|&i| net.window().slots[i].is_some_and(|s| s.count > 2)).expect("a stack");
    let stack = net.window().slots[slot].unwrap();
    net.click(slot as i16, 0, false, || 0);
    net.click(1, 1, false, || 0);
    t.ticks(5);
    assert!(t.seats[a].net.has_open_window());
    assert_eq!((lies(&t.seats[b], held.id, held.count), lies(&t.seats[a], stack.id, 1)), (0, 0));

    t.console.send("op bob".into()).unwrap();
    t.ticks(2);
    t.seats.iter_mut().for_each(|s| s.net.chat("/kill"));
    t.until("both die", 20, |s| s.iter().all(|s| s.net.health.is_some_and(|h| h <= 0)));
    t.until("the chest closes", 5, |s| !s[a].net.has_open_window());
    t.until("the cursor falls", 5, |s| lies(&s[b], held.id, held.count) == 1);
    t.until("the grid falls", 5, |s| lies(&s[a], stack.id, 1) == 1 && lies(&s[a], stack.id, stack.count - 1) == 1);
}

#[test]
fn food_beds_and_the_portal() {
    let mut t = Table::new("beds", "spawn-monsters=false\n");
    // Monsters would wake whoever sleeps in the open.
    let a = t.enter("alice");
    let b = t.enter("bob");
    t.ticks(60);
    let id = t.seats[a].net.entity_id;
    t.seats[b].net.attack(id);
    // A server ticks its players with gravity, so a hit always counts as one from a fall.
    t.until("hit", 20, |s| s[a].net.health == Some(9));
    t.ticks(5);
    t.seats[a].net.select_slot(8);
    t.seats[a].net.use_item();
    t.until("eating", 20, |s| s[a].net.health == Some(17) && s[a].count(320) == 0);

    t.walk(a, 5.5, 3.5);
    t.walk(b, 13.5, 3.5);
    t.seats[a].net.use_on_block((4, 64, 4), 1);
    t.until("no sleep by day", 20, |s| s[a].heard("You can only sleep at night"));
    t.console.send("time set 13500".into()).unwrap();
    t.ticks(25);
    t.seats[a].net.use_on_block((4, 64, 4), 1);
    t.seats[b].net.use_on_block((14, 64, 4), 1);
    t.until("morning", 200, |s| s[a].net.time >= 24000 && s[b].net.time >= 24000);

    t.ticks(10);
    let to = |seat: &Seat| [seat.body.x, seat.body.z];
    println!("alice {:?} bob {:?}", to(&t.seats[a]), to(&t.seats[b]));
    t.walk(b, 20.9, -7.5);
    // Up onto the frame, and into the portal.
    t.seats[b].body.feet = 65.0;
    t.walk(b, 20.9, -9.5);
    t.until("the Nether", 200, |s| s[b].saw(|e| matches!(e, ClientEvent::Respawned { world_changed: true, .. })));
    t.ticks(100);
    assert!(!t.seats[b].net.is_over());
}

#[test]
fn redstone_fire_charges_and_items() {
    let mut t = Table::on("machines", "", session_world::zoo);
    let a = t.enter("alice");
    let b = t.enter("bob");
    let both = |s: &[Seat], at: (i32, i32, i32), id: u8| [a, b].iter().all(|&i| s[i].block(at.0, at.1, at.2) == id);
    let effects = |s: &Seat, test: fn(&Packet) -> bool| s.log.iter().filter(|e| matches!(e, ClientEvent::Effect(p) if test(p))).count();

    // An item walks into the inventory, and both see who took it.
    let item = t.seats[a].net.entities().find(|e| matches!(&e.kind, EntityKind::Item(i) if i.id == 264)).expect("diamonds").id;
    t.walk(b, -0.5, 10.0);
    t.walk(b, -0.5, 20.8);
    t.until("pick-up", 60, |s| s[b].count(264) == 7);
    let id = t.seats[b].net.entity_id;
    let taken = |e: &ClientEvent| {
        matches!(e, ClientEvent::Collected { item: taken, by } if (taken.id, *by) == (item, id))
    };
    t.until("both see it", 20, |s| s.iter().all(|seat| seat.saw(taken) && seat.net.entity(item).is_none()));

    // A piston out and in again. Its action comes before the blocks that it moves.
    t.walk(b, -0.5, 22.5);
    t.walk(b, 20.5, 22.5);
    t.walk(b, 25.5, 15.5);
    t.seats[b].net.use_on_block((27, 64, 12), 1);
    t.until("piston out", 40, |s| both(s, (28, 66, 12), 1) && both(s, (28, 65, 12), 34));
    t.seats[b].net.use_on_block((27, 64, 12), 1);
    t.until("piston in", 40, |s| both(s, (28, 66, 12), 1) && both(s, (28, 65, 12), 0));
    let moves = |p: &Packet| matches!(p, Packet::BlockAction { x: 28, y: 64, z: 12, .. });
    t.ticks(5);
    assert_eq!((effects(&t.seats[a], moves), effects(&t.seats[b], moves)), (2, 2));

    // Put out a fire, and burn in one.
    t.seats[b].net.dig_packet(0, (30, 63, 14), 1);
    t.until("fire out", 20, |s| both(s, (30, 64, 14), 0));
    t.seats[b].net.select_slot(3);
    // It is thrown to where he looks: at his feet.
    t.seats[b].body.pitch = 90.0;
    t.ticks(2);
    t.console.send("give bob 259 1".into()).unwrap();
    t.until("a lighter", 60, |s| s[b].count(259) == 1);
    let net = &mut t.seats[b].net;
    let slot = net.window().slots.iter().position(|s| s.is_some_and(|i| i.id == 259)).expect("a lighter") as i16;
    if slot != 39 {
        net.click(slot, 0, false, || 0);
        net.click(39, 0, false, || 0);
    }
    t.seats[b].net.use_on_block((30, 63, 14), 1);
    t.until("fire", 20, |s| both(s, (30, 64, 14), 51));
    t.walk(b, 30.5, 15.5);
    t.walk(b, 30.5, 14.5);
    let id = t.seats[b].net.entity_id;
    t.until("burns", 60, |s| s[b].net.health.is_some_and(|h| h < 20) && s[a].net.entity(id).is_some_and(|e| e.flag(0)));
    t.walk(b, 33.5, 14.5);

    // One charge sets off the next.
    t.walk(b, 33.5, -3.5);
    t.seats[b].net.use_on_block((33, 64, 0), 1);
    t.walk(b, 33.5, -12.0);
    let bangs = |p: &Packet| matches!(p, Packet::Explosion { .. });
    t.until("two explosions", 200, |s| effects(&s[a], bangs) == 2 && effects(&s[b], bangs) == 2);
    t.until("both charges gone", 20, |s| both(s, (36, 64, 0), 0) && both(s, (38, 64, 0), 0));
    assert!(t.seats.iter().all(|s| !s.net.entities().any(|e| e.kind == EntityKind::PrimedTnt)));
}

#[test]
fn a_server_that_asks_for_authentication_is_refused() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut net = NetClient::connect(listener.local_addr().unwrap(), "alice").unwrap();
    let (mut stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert!(matches!(Packet::read_from(&mut stream), Ok(Packet::Handshake { .. })));
    Packet::Handshake { username_or_hash: "2e66f1dc032ab5f0".into() }.write_to(&mut stream).unwrap();
    let (mut world, mut body) = (World::new(), Body::standing(0.0, 0.0, 0.0));
    let mut news = Vec::new();
    for _ in 0..200 {
        news.extend(net.tick(&mut world, &mut body));
        std::thread::sleep(Duration::from_millis(5));
        if net.is_over() {
            break;
        }
    }
    assert!(matches!(&news[..], [ClientEvent::Disconnected { reason, kicked: false }] if reason.contains("authentication")));
}
