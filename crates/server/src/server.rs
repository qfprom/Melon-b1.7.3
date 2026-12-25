//! The server: connections, players and the tick that drives everything.

use crate::lists::NameList;
use crate::player::{Seat, Told, EYE_HEIGHT};
use crate::properties::Properties;
use crate::tracker::{Outbox, Watcher};
use crate::worlds::{Worlds, NETHER};
use melon_core::block::Screen;
use melon_core::dimension::travel::{Teleporter, SCALE};
use melon_core::entity::{obstacles, player as body, unseeded, using, Entity};
use melon_core::events::Event;
use melon_core::game::{load_near, load_square, start_workers};
use melon_core::item::{def, ItemKind, ItemStack};
use melon_core::net::connection::{Connection, LINGER_TICKS};
use melon_core::net::entity::{fixed, EntityView};
use melon_core::packets::{Packet, Side, PROTOCOL_VERSION};
use melon_core::stats;
use melon_core::world::{World, AUTOSAVE_PERIOD};
use melon_core::{log_error, log_info};
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
/// Connections that may be busy with their login at the same time.
const MAX_NEWCOMERS: usize = 100;
/// Ticks that a new connection has for its login.
const LOGIN_TICKS: u32 = 600;
/// Chunk data packets that may wait in a connection before the server holds back chunks, and maps.
const BULK_LIMIT: usize = 4;
const MAP_LIMIT: usize = 2;
/// Chunks around an arriving traveller in which a portal is looked for.
const PORTAL_SEARCH_CHUNKS: i32 = 8;
/// How far effects and lightning are heard and seen.
const EFFECT_RANGE: f64 = 64.0;
const LIGHTNING_RANGE: f64 = 512.0;

/// A connection before its login.
struct Newcomer {
    conn: Connection,
    ticks: u32,
}

pub struct Server {
    pub(crate) properties: Properties,
    listener: TcpListener,
    newcomers: Vec<Newcomer>,
    /// Connections that have their last packet, with the ticks they may still take to read it.
    closing: Vec<(Connection, u32)>,
    pub(crate) players: Vec<Seat>,
    pub(crate) worlds: Worlds,
    pub(crate) ops: NameList,
    pub(crate) banned: NameList,
    pub(crate) banned_ips: NameList,
    pub(crate) white_list: NameList,
    pub(crate) outbox: Outbox,
    pub(crate) ticks: u64,
    pub(crate) saving: bool,
    pub(crate) stopping: bool,
    was_raining: bool,
    console: Option<Receiver<String>>,
}

impl Server {
    /// Open the save and the lists in `root` and start to listen.
    pub fn start(root: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(root)?;
        let properties = Properties::load(&root.join("server.properties"))?;
        let address = properties.address()?;
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let list = |name: &str| NameList::load(root.join(name));
        let seed = properties.seed().unwrap_or_else(random_seed);
        let worlds = Worlds::open(root, &properties, seed).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            ops: list("ops.txt")?,
            banned: list("banned-players.txt")?,
            banned_ips: list("banned-ips.txt")?,
            white_list: list("white-list.txt")?,
            was_raining: worlds.world(0).weather.is_raining(),
            properties,
            listener,
            newcomers: Vec::new(),
            closing: Vec::new(),
            players: Vec::new(),
            worlds,
            outbox: Vec::new(),
            ticks: 0,
            saving: true,
            stopping: false,
            console: None,
        })
    }

    pub fn address(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Take console commands from this channel, one per line.
    pub fn listen_to(&mut self, console: Receiver<String>) {
        self.console = Some(console);
    }

    /// Has someone given the stop command?
    pub fn is_stopping(&self) -> bool {
        self.stopping
    }

    /// Run until a stop command, until `interrupted` or, with a limit, for that many ticks. Saves at the end.
    /// False when a fault in the program ended it.
    pub fn run(&mut self, limit: Option<u64>, interrupted: &AtomicBool) -> bool {
        let mut next = Instant::now();
        while !self.stopping && !interrupted.load(Ordering::SeqCst) && limit.is_none_or(|n| self.ticks < n) {
            if catch_unwind(AssertUnwindSafe(|| self.tick())).is_err() {
                log_error!("server", "Encountered an unexpected fault. Saving and stopping.");
                let _ = catch_unwind(AssertUnwindSafe(|| self.shut_down()));
                return false;
            }
            next += TICK;
            let now = Instant::now();
            if now > next + Duration::from_secs(2) {
                log_info!("server", "Can't keep up! Did the system time change, or is the server overloaded?");
                next = now;
            }
            while Instant::now() < next {
                self.pump();
                std::thread::sleep(Duration::from_millis(2).min(next.saturating_duration_since(Instant::now())));
            }
        }
        self.shut_down();
        true
    }

    /// Do something for one player. When the program fails at it, only he has to go.
    fn guard(&mut self, i: usize, f: impl FnOnce(&mut Self)) {
        if catch_unwind(AssertUnwindSafe(|| f(self))).is_err() {
            log_error!("server", "Something went wrong with {}", self.players[i].name);
            self.kick(i, "Internal server error");
            if self.saving {
                self.save_all();
            }
        }
    }

    pub fn shut_down(&mut self) {
        for i in 0..self.players.len() {
            self.guard(i, |server| server.let_go(i));
            self.players[i].conn.finish(Packet::Disconnect { reason: "Server closed".into() });
        }
        self.save_all();
        let deadline = Instant::now() + Duration::from_millis(500);
        while self.players.iter().any(|p| p.conn.closed().is_none()) && Instant::now() < deadline {
            self.players.iter_mut().for_each(|p| p.conn.pump());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Move bytes on all sockets.
    pub fn pump(&mut self) {
        self.newcomers.iter_mut().for_each(|n| n.conn.pump());
        self.players.iter_mut().for_each(|p| p.conn.pump());
        self.closing.iter_mut().for_each(|(conn, _)| conn.pump());
    }

    /// One tick in the order of the original: worlds, network, block changes, entities, console.
    pub fn tick(&mut self) {
        self.ticks += 1;
        for index in 0..self.worlds.len() {
            if self.ticks % 20 == 0 {
                let time = self.worlds.world(index).time;
                self.send_to_world(index, Packet::TimeUpdate { time });
            }
            self.worlds.tick(index);
            self.settle(index, None);
        }
        // Together with the chunks that the worlds have just saved, so that chests and pockets on the disk are
        // never far apart when the server gets killed.
        if self.saving && self.worlds.world(0).time % AUTOSAVE_PERIOD == 0 {
            (0..self.players.len()).for_each(|i| self.save_player(i));
        }
        self.tell_weather();
        for i in 0..self.players.len() {
            self.guard(i, |server| {
                // The game leaves this to the client. We do not wait for one that says nothing.
                if server.is_dead(i) {
                    server.act(i, |e, world| using::close_window(world, e));
                }
                server.observe(i);
                server.finish_delayed_dig(i);
                server.sync_window(i, false);
            });
        }

        self.closing.retain_mut(|(conn, ticks)| {
            *ticks -= 1;
            *ticks > 0 && conn.closed().is_none()
        });
        self.accept();
        self.pump();
        self.log_in();
        for i in 0..self.players.len() {
            for packet in self.players[i].conn.tick() {
                if self.players[i].leaving.is_none() {
                    self.guard(i, |server| server.handle(i, packet));
                }
            }
            let seat = &mut self.players[i];
            if self.ticks - seat.last_sent > 20 {
                seat.last_sent = self.ticks;
                seat.send(Packet::KeepAlive {});
            }
        }
        self.worlds.flush_blocks(&mut self.players);
        self.track();

        let lines: Vec<String> = self.console.iter().flat_map(|c| c.try_iter()).collect();
        for line in lines {
            self.command(None, &line);
        }
        self.remove_leavers();
        if self.saving {
            let view = self.view_distance();
            self.worlds.unload(&self.players, view);
            if self.ticks % self.properties.number("save-interval").max(20) as u64 == 0 {
                self.save_all();
            }
        }
        self.pump();
    }

    // Login

    fn accept(&mut self) {
        // The others wait in the queue of the system.
        while self.newcomers.len() < MAX_NEWCOMERS {
            let Ok((stream, peer)) = self.listener.accept() else { break };
            // Accepted sockets do not inherit the mode on every system. `Connection::new` sets it.
            match Connection::new(stream, Side::Server) {
                Ok(conn) => self.newcomers.push(Newcomer { conn, ticks: 0 }),
                Err(e) => log_info!("server", "Lost {peer} at once: {e}"),
            }
        }
    }

    fn log_in(&mut self) {
        for mut newcomer in std::mem::take(&mut self.newcomers) {
            newcomer.ticks += 1;
            let mut refusal = (newcomer.ticks >= LOGIN_TICKS).then(|| "Took too long to log in".to_string());
            let mut name = None;
            for packet in newcomer.conn.tick() {
                match packet {
                    // A dash tells the client that nobody verifies the name.
                    Packet::Handshake { .. } => newcomer.conn.send(Packet::Handshake { username_or_hash: "-".into() }),
                    Packet::Login { protocol_version, username, .. } if name.is_none() => {
                        match self.check_login(protocol_version, &username, &newcomer.conn) {
                            Ok(()) => name = Some(username),
                            Err(reason) => refusal = Some(reason),
                        }
                    }
                    Packet::KeepAlive {} => {}
                    _ => refusal = Some("Protocol error".into()),
                }
                if name.is_some() || refusal.is_some() {
                    break;
                }
            }
            if let Some(reason) = refusal {
                log_info!("server", "Disconnecting {}: {reason}", newcomer.conn.peer());
                newcomer.conn.finish(Packet::Disconnect { reason });
                self.closing.push((newcomer.conn, LINGER_TICKS));
            } else if let Some(name) = name {
                self.join(newcomer.conn, name);
            } else if !newcomer.conn.is_over() {
                self.newcomers.push(newcomer);
            }
        }
    }

    fn check_login(&self, version: i32, name: &str, conn: &Connection) -> Result<(), String> {
        let is_name = (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        let refuse = |text: &str| Err(text.to_string());
        if version != PROTOCOL_VERSION {
            return refuse(if version > PROTOCOL_VERSION { "Outdated server!" } else { "Outdated client!" });
        }
        if !is_name {
            // The name becomes a file name.
            return refuse("Invalid username!");
        }
        if self.banned.contains(name) {
            return refuse("You are banned from this server!");
        }
        if self.properties.flag("white-list") && !self.white_list.contains(name) && !self.ops.contains(name) {
            return refuse("You are not white-listed on this server!");
        }
        if self.banned_ips.contains(&conn.peer().ip().to_string()) {
            return refuse("Your IP address is banned from this server!");
        }
        let others = self.players.iter().filter(|p| !p.name.eq_ignore_ascii_case(name)).count();
        if others as i64 >= self.properties.number("max-players") {
            return refuse("The server is full!");
        }
        Ok(())
    }

    fn join(&mut self, mut conn: Connection, name: String) {
        if let Some(i) = self.find_player(&name) {
            self.kick(i, "You logged in from another location");
            self.remove_leavers();
        }
        let saved = match self.worlds.save.load_player(&name) {
            Ok(saved) => saved,
            Err(e) => {
                log_error!("server", "Failed to load player data for {name}: {e}");
                // The next save would write over a file that someone can still repair.
                match self.worlds.save.set_aside_player(&name) {
                    Ok(path) => log_info!("server", "{name} starts anew. The damaged file is now {}", path.display()),
                    Err(e) => {
                        log_error!("server", "The damaged file cannot be moved away: {e}");
                        conn.finish(Packet::Disconnect { reason: "Your player data cannot be read".into() });
                        self.closing.push((conn, LINGER_TICKS));
                        return;
                    }
                }
                None
            }
        };
        let mut seat = Seat::new(conn, name.clone());
        let pvp = self.properties.flag("pvp");
        let is_known = saved.is_some();
        let mut e = saved.unwrap_or_else(|| body::new_player(&name));
        body::serve(&mut e, pvp);
        seat.id = self.worlds.with(0, |world| world.take_entity_id());
        seat.world = self.worlds.index_of(e.player().dimension);
        log_info!("server", "{name} [{}] logged in with entity id {}", seat.conn.peer(), seat.id);
        let id = seat.id;
        self.worlds.with(seat.world, |world| {
            e.id = id;
            e.player_mut().dimension = world.dimension;
            if !is_known {
                let [x, y, z] = spawn_place(world);
                e.place_exactly(x, y, z, 0.0, 0.0);
            }
            enter(world, e);
            // Nobody comes back asleep.
            world.with_entity(id, |e, world| if e.is_sleeping() { body::wake_up(e, world, true, false) });
        });
        let world = self.worlds.world(seat.world);
        seat.send(Packet::Login {
            protocol_version: id,
            username: String::new(),
            map_seed: world.seed,
            dimension: world.dimension as i8,
        });
        let (x, y, z) = world.spawn;
        seat.send(Packet::SpawnPosition { x, y, z });
        send_time(&mut seat, world);
        self.broadcast(&format!("\u{a7}e{name} joined the game."));
        self.players.push(seat);
        self.arrive(self.players.len() - 1);
    }

    pub(crate) fn find_player(&self, name: &str) -> Option<usize> {
        self.players.iter().position(|p| p.name.eq_ignore_ascii_case(name) && p.leaving.is_none())
    }

    pub(crate) fn kick(&mut self, i: usize, reason: &str) {
        let player = &mut self.players[i];
        if player.leaving.is_none() {
            player.leaving = Some(format!("was kicked: {reason}"));
            player.conn.finish(Packet::Disconnect { reason: reason.into() });
        }
    }

    /// Before a player leaves: put away what he holds, and get him out of beds and vehicles.
    fn let_go(&mut self, i: usize) {
        self.act(i, |e, world| {
            using::close_window(world, e);
            if e.vehicle.is_some() {
                e.mount(world, None);
            }
            if e.is_sleeping() {
                body::wake_up(e, world, true, false);
            }
        });
        self.save_player(i);
    }

    fn remove_leavers(&mut self) {
        for player in &mut self.players {
            if player.leaving.is_none() && player.conn.is_over() {
                player.leaving = player.conn.closed().map(|r| format!("lost connection: {r}"));
            }
        }
        while let Some(i) = self.players.iter().position(|p| p.leaving.is_some()) {
            self.guard(i, |server| server.let_go(i));
            let player = self.players.remove(i);
            self.worlds.tracker(player.world).remove(player.id, &mut self.outbox);
            self.worlds.with(player.world, |world| take_out(world, player.id));
            log_info!("server", "{} {}", player.name, player.leaving.as_deref().unwrap_or_default());
            self.broadcast(&format!("\u{a7}e{} left the game.", player.name));
            self.closing.push((player.conn, LINGER_TICKS));
        }
        self.deliver();
    }

    // Saves

    fn save_player(&self, i: usize) {
        let player = &self.players[i];
        let Some(e) = self.entity(i) else { return };
        if let Err(e) = self.worlds.save.save_player(&player.name, e) {
            log_error!("server", "Failed to save player data for {}: {e}", player.name);
        }
    }

    pub(crate) fn save_all(&mut self) {
        (0..self.players.len()).for_each(|i| self.save_player(i));
        if !self.worlds.save() {
            log_error!("server", "The worlds were not saved completely");
        }
    }

    // Messages

    pub(crate) fn broadcast(&mut self, message: &str) {
        self.players.iter_mut().for_each(|p| p.tell(message));
    }

    fn send_to_world(&mut self, index: usize, packet: Packet) {
        self.players.iter_mut().filter(|p| p.world == index).for_each(|p| p.send(packet.clone()));
    }

    fn send_around(&mut self, index: usize, at: [f64; 3], range: f64, except: Option<i32>, packet: Packet) {
        for player in self.players.iter_mut().filter(|p| p.world == index && Some(p.id) != except) {
            if player.distance_squared(at) < range * range {
                player.send(packet.clone());
            }
        }
    }

    /// Hand the collected packets to their players.
    pub(crate) fn deliver(&mut self) {
        for (id, packet) in std::mem::take(&mut self.outbox) {
            if let Some(player) = self.players.iter_mut().find(|p| p.id == id) {
                player.send(packet);
            }
        }
    }

    fn tell_weather(&mut self) {
        let raining = self.worlds.world(0).weather.is_raining();
        if std::mem::replace(&mut self.was_raining, raining) != raining {
            let packet = Packet::GameState { reason: if raining { 1 } else { 2 } };
            self.players.iter_mut().for_each(|p| p.send(packet.clone()));
        }
    }

    /// Turn what happened in a world into packets. `by` is the player whose action it was.
    pub(crate) fn settle(&mut self, index: usize, by: Option<usize>) {
        let actor = by.map(|i| self.players[i].id);
        let near = |x: i32, y: i32, z: i32| [x as f64, y as f64, z as f64];
        for event in self.worlds.with(index, World::drain_events) {
            match event {
                Event::BlockChanged { x, y, z } if (0..128).contains(&y) => self.worlds.block_changed(index, (x, y, z)),
                Event::Aux { except, kind, x, y, z, data } => {
                    let except = match kind {
                        // Whoever breaks a block has seen it already, but clients leave putting out a fire to us.
                        2001 => except.or(actor),
                        1004 if except == actor => None,
                        _ => except,
                    };
                    let packet = Packet::SoundEffect { effect: kind, x, y: y as i8, z, data };
                    self.send_around(index, near(x, y, z), EFFECT_RANGE, except, packet);
                }
                Event::BlockAction { x, y, z, a, b } => {
                    let packet = Packet::BlockAction { x, y: y as i16, z, a: a as u8, b: b as u8 };
                    self.send_around(index, near(x, y, z), EFFECT_RANGE, None, packet);
                }
                Event::Exploded(blast) => {
                    let center = [blast.x as i32, blast.y as i32, blast.z as i32];
                    let offset = |p: &melon_core::BlockPos| ((p.x - center[0]) as i8, (p.y - center[1]) as i8, (p.z - center[2]) as i8);
                    let packet = Packet::Explosion {
                        x: blast.x,
                        y: blast.y,
                        z: blast.z,
                        radius: blast.size,
                        destroyed: blast.cells.iter().map(offset).collect(),
                    };
                    self.send_around(index, [blast.x, blast.y, blast.z], EFFECT_RANGE, None, packet);
                }
                Event::Lightning { id, x, y, z } => {
                    let packet = Packet::Lightning { entity_id: id, kind: 1, x: fixed(x), y: fixed(y), z: fixed(z) };
                    self.send_around(index, [x, y, z], LIGHTNING_RANGE, None, packet);
                }
                Event::EntityStatus { id, status } => {
                    let packet = Packet::EntityStatus { entity_id: id, status };
                    self.worlds.tracker(index).send_with_self(id, packet, &mut self.outbox);
                }
                Event::EntityAnimation { id, animation } => {
                    let packet = Packet::Animation { entity_id: id, animation };
                    self.worlds.tracker(index).send(id, packet, &mut self.outbox);
                }
                Event::PickedUp { id, by, .. } => {
                    let packet = Packet::CollectItem { item_entity_id: id, collector_id: by };
                    self.worlds.tracker(index).send(id, packet, &mut self.outbox);
                }
                Event::Chat { text } => {
                    let Some(player) = by.map(|i| &mut self.players[i]) else { continue };
                    match text.as_str() {
                        "tile.bed.notValid" => player.send(Packet::GameState { reason: 0 }),
                        "tile.bed.occupied" => player.tell("This bed is occupied"),
                        "tile.bed.noSleep" => player.tell("You can only sleep at night"),
                        other => player.tell(other),
                    }
                }
                Event::SaveFailed { error } => log_error!("server", "Something was not saved: {error}"),
                Event::SaveConflict => {
                    log_error!("server", "Another program has opened the world. Nothing is saved from here on. Stopping.");
                    self.stopping = true;
                }
                // Clients make sounds, particles and light themselves.
                _ => {}
            }
        }
        self.deliver();
    }

    fn track(&mut self) {
        let limit = self.view_distance() * 16 - 16;
        for index in 0..self.worlds.len() {
            let views: Vec<_> = self.worlds.world(index).entities.iter().filter(|e| !e.dead).filter_map(EntityView::of).collect();
            let watchers: Vec<_> = self
                .players
                .iter()
                .filter(|p| p.world == index && p.leaving.is_none())
                .map(|p| Watcher { id: p.id, pos: p.at })
                .collect();
            self.worlds.tracker(index).update(&views, &watchers, limit, &mut self.outbox);
            self.worlds.with(index, |world| world.entities.iter_mut().for_each(|e| e.velocity_changed = false));
        }
        self.deliver();
    }

    // Chunks

    pub(crate) fn view_distance(&self) -> i32 {
        self.properties.number("view-distance").clamp(3, 15) as i32
    }

    /// Announce chunks that came into view and drop those that left it, once the player moved eight blocks.
    pub(crate) fn update_view(&mut self, i: usize) {
        let distance = self.view_distance();
        let player = &mut self.players[i];
        let moved = |from: [f64; 3]| (from[0] - player.at[0]).powi(2) + (from[2] - player.at[2]).powi(2) >= 64.0;
        if !player.viewed_from.is_none_or(moved) {
            return;
        }
        player.viewed_from = Some(player.at);
        let center = player.chunk();
        let in_view = |c: &(i32, i32)| (c.0 - center.0).abs() <= distance && (c.1 - center.1).abs() <= distance;
        for (chunk_x, chunk_z) in player.chunks.extract_if(|c| !in_view(c)) {
            player.conn.send(Packet::PreChunk { chunk_x, chunk_z, load: false });
        }
        player.chunk_queue.retain(in_view);
        for (dx, dz) in spiral(distance) {
            let chunk = (center.0 + dx, center.1 + dz);
            if player.chunks.insert(chunk) {
                player.conn.send(Packet::PreChunk { chunk_x: chunk.0, chunk_z: chunk.1, load: true });
                player.chunk_queue.push_back(chunk);
            }
        }
        let far = |c: &(i32, i32)| (c.0 - center.0).pow(2) + (c.1 - center.1).pow(2);
        player.chunk_queue.make_contiguous().sort_by_key(far);
    }

    /// Send the data of one waiting chunk, as long as the connection keeps up.
    pub(crate) fn send_chunk(&mut self, i: usize) {
        let player = &mut self.players[i];
        if player.conn.bulk_waiting() >= BULK_LIMIT {
            return;
        }
        let Some(chunk) = player.chunk_queue.pop_front() else { return };
        for packet in self.worlds.chunk_packets(player.world, chunk) {
            player.conn.send(packet);
        }
    }

    /// The next piece of every map that the player carries.
    pub(crate) fn send_maps(&mut self, i: usize) {
        let player = &mut self.players[i];
        let id = player.id;
        let conn = &mut player.conn;
        self.worlds.with(player.world, |world| {
            let Some(e) = world.entity(id) else { return };
            let is_map = |s: &&ItemStack| def(s.id).is_some_and(|d| d.kind == ItemKind::Map);
            let maps: Vec<_> = e.player().inventory.slots.iter().flatten().filter(is_map).copied().collect();
            for stack in maps {
                if conn.bulk_waiting() > MAP_LIMIT {
                    break;
                }
                if let Some(data) = world.maps.maps.get_mut(&stack.damage).and_then(|map| map.next_packet(id)) {
                    conn.send(Packet::MapData { item_id: stack.id, map_id: stack.damage, data });
                }
            }
        });
    }

    // Players

    /// The player's entity, also for the moment between his death and his next life.
    pub(crate) fn entity(&self, i: usize) -> Option<&Entity> {
        let player = &self.players[i];
        self.worlds.world(player.world).entity_or_departed(player.id)
    }

    pub(crate) fn is_dead(&self, i: usize) -> bool {
        self.entity(i).is_none_or(|e| e.living.health <= 0)
    }

    /// Do something with a player's entity, and tell everyone what came of it.
    pub(crate) fn act<R>(&mut self, i: usize, f: impl FnOnce(&mut Entity, &mut World) -> R) -> Option<R> {
        let id = self.players[i].id;
        self.act_in_world(i, |world| world.with_entity(id, f))
    }

    pub(crate) fn act_in_world<R>(&mut self, i: usize, f: impl FnOnce(&mut World) -> R) -> R {
        let index = self.players[i].world;
        let out = self.worlds.with(index, f);
        self.settle(index, Some(i));
        self.observe(i);
        out
    }

    /// Notice what became of a player: vehicles, beds and windows entered and left.
    pub(crate) fn observe(&mut self, i: usize) {
        let Some(e) = self.entity(i) else { return };
        let (id, vehicle, bed) = (e.id, e.vehicle, e.player().bed.filter(|_| e.is_sleeping()));
        let (pos, yaw, pitch) = ([e.x, e.y, e.z], e.yaw, e.pitch);
        let seat = &mut self.players[i];
        let index = seat.world;
        seat.at = pos;
        if seat.told.vehicle != vehicle {
            seat.told.vehicle = vehicle;
            seat.send(Packet::AttachEntity { entity_id: id, vehicle_id: vehicle.unwrap_or(-1) });
            self.teleport(i, pos, yaw, pitch);
        }
        let old_bed = std::mem::replace(&mut self.players[i].told.bed, bed);
        match (old_bed, bed) {
            (None, Some((x, y, z))) => {
                let packet = Packet::UseBed { entity_id: id, in_bed: 0, x, y: y as i8, z };
                self.worlds.tracker(index).send(id, packet.clone(), &mut self.outbox);
                self.teleport(i, pos, yaw, pitch);
                self.players[i].send(packet);
            }
            (Some(_), None) => {
                let packet = Packet::Animation { entity_id: id, animation: 3 };
                self.worlds.tracker(index).send_with_self(id, packet, &mut self.outbox);
                self.deliver();
                self.teleport(i, pos, yaw, pitch);
            }
            _ => {}
        }
        self.follow_window(i, false);
    }

    pub(crate) fn follow_window(&mut self, i: usize, by_client: bool) {
        let seat = &mut self.players[i];
        self.worlds.with(seat.world, |world| {
            // Nearly always there is nothing to do.
            let at = world.entity(seat.id).map(|e| e.player().window.as_ref().map(|w| w.at));
            if at.is_some_and(|at| !matches!(at, Some(at) if (at == Screen::Inventory) == (seat.window == 0))) {
                world.with_entity(seat.id, |e, world| seat.follow_window(e, world, by_client));
            }
        });
    }

    pub(crate) fn sync_window(&mut self, i: usize, quietly: bool) {
        let seat = &mut self.players[i];
        self.worlds.with(seat.world, |world| world.with_entity(seat.id, |e, world| seat.sync_window(e, world, quietly)));
    }

    /// What follows every tick that a player's own packets caused.
    pub(crate) fn after_move(&mut self, i: usize) {
        self.send_maps(i);
        self.send_chunk(i);
        let (index, id) = (self.players[i].world, self.players[i].id);
        let news = self.worlds.with(index, |world| {
            let e = world.entity_mut(id)?;
            let wants_travel = std::mem::take(&mut e.player_mut().wants_travel);
            Some((e.living.health, wants_travel, e.player_mut().stats.take()))
        });
        let Some((health, wants_travel, counted)) = news else { return };
        let seat = &mut self.players[i];
        for (statistic, mut amount) in counted.into_iter().filter(|(id, _)| !stats::is_counted_by_client(*id)) {
            while amount > 0 {
                let part = amount.min(100);
                seat.send(Packet::Statistic { statistic, amount: part as i8 });
                amount -= part;
            }
        }
        if wants_travel {
            self.travel(i);
        }
        let seat = &mut self.players[i];
        if seat.told.health != Some(health) {
            seat.told.health = Some(health);
            seat.send(Packet::UpdateHealth { health: health as i16 });
        }
    }

    /// Put the player somewhere and wait until the client confirms it.
    pub(crate) fn teleport(&mut self, i: usize, pos: [f64; 3], yaw: f32, pitch: f32) {
        let seat = &mut self.players[i];
        let [x, y, z] = pos;
        seat.at = pos;
        seat.teleport = Some(pos);
        self.worlds.with(seat.world, |world| {
            if let Some(e) = world.entity_mut(seat.id) {
                e.place_exactly(x, y, z, yaw, pitch);
            }
            world.tick_entity(seat.id, false);
        });
        // To the client the fields of eyes and feet are swapped.
        seat.send(Packet::PlayerPositionLook { x, y: y + EYE_HEIGHT, stance: y, z, yaw, pitch, on_ground: false });
    }

    /// Take the player away from everyone in the current world, and its chunks away from him.
    fn depart(&mut self, i: usize) {
        let player = &mut self.players[i];
        self.worlds.tracker(player.world).remove(player.id, &mut self.outbox);
        for (chunk_x, chunk_z) in player.chunks.drain() {
            player.conn.send(Packet::PreChunk { chunk_x, chunk_z, load: false });
        }
        player.chunk_queue.clear();
        player.viewed_from = None;
        player.digging = None;
        player.refused = None;
        player.told = Told::default();
        self.deliver();
    }

    /// Everything that a client needs in a world that its player has just entered.
    fn arrive(&mut self, i: usize) {
        let Some((pos, yaw, pitch)) = self.entity(i).map(|e| ([e.x, e.y, e.z], e.yaw, e.pitch)) else { return };
        self.players[i].at = pos;
        self.update_view(i);
        self.teleport(i, pos, yaw, pitch);
        let index = self.players[i].world;
        self.follow_window(i, false);
        let seat = &mut self.players[i];
        self.worlds.with(index, |world| world.with_entity(seat.id, |e, world| seat.send_window(e, world)));
        self.settle(index, None);
    }

    /// Bring a dead player back, to the bed when there is one.
    pub(crate) fn respawn(&mut self, i: usize) {
        let pvp = self.properties.flag("pvp");
        self.act(i, |e, world| using::close_window(world, e));
        self.depart(i);
        let seat = &mut self.players[i];
        let id = seat.id;
        let Some(mut old) = self.worlds.with(seat.world, |world| take_out(world, id)) else { return };
        seat.world = 0;
        old.player_mut().dimension = 0;
        self.worlds.with(0, |world| {
            if let Some((x, _, z)) = old.player().spawn {
                load_near(world, x, z, 3);
            }
            let mut e = body::respawn(world, &old);
            // The seat and every client know him by this number.
            e.id = id;
            if e.player().spawn.is_none() {
                let [x, y, z] = spawn_place(world);
                e.place(x, y, z, 0.0, 0.0);
            }
            e.yaw = 0.0;
            body::serve(&mut e, pvp);
            enter(world, e);
        });
        // A bed that is gone is told before the new world.
        self.settle(0, Some(i));
        self.players[i].send(Packet::Respawn { dimension: 0 });
        send_time(&mut self.players[i], self.worlds.world(0));
        self.arrive(i);
    }

    /// Through a portal, to the nearest one on the other side.
    fn travel(&mut self, i: usize) {
        if self.worlds.len() <= NETHER {
            return;
        }
        self.act(i, |e, world| using::close_window(world, e));
        self.depart(i);
        let seat = &mut self.players[i];
        let id = seat.id;
        let Some(mut e) = self.worlds.with(seat.world, |world| take_out(world, id)) else { return };
        let scale = if seat.world == NETHER { SCALE } else { 1.0 / SCALE };
        seat.world = NETHER - seat.world;
        let at = [e.x * scale, e.y, e.z * scale];
        let dimension = self.worlds.with(seat.world, |world| {
            let center = (at[0].floor() as i32 >> 4, at[2].floor() as i32 >> 4);
            let mut workers = start_workers(world);
            load_square(world, &mut workers, center, PORTAL_SEARCH_CHUNKS, |_| {});
            let feet = Teleporter::new(unseeded::new_seed()).arrive(world, at).unwrap_or(at);
            e.player_mut().dimension = world.dimension;
            e.place_exactly(feet[0], feet[1], feet[2], e.yaw, 0.0);
            (e.motion_x, e.motion_y, e.motion_z) = (0.0, 0.0, 0.0);
            world.spawn_entity(e);
            world.dimension
        });
        seat.send(Packet::Respawn { dimension: dimension as i8 });
        send_time(seat, self.worlds.world(seat.world));
        self.arrive(i);
    }
}

/// Take a player out of a world, wherever his body is.
fn take_out(world: &mut World, id: i32) -> Option<Entity> {
    world.remove_entity(id);
    let e = world.forget_entity(id);
    let left = world.departed.iter().position(|e| e.id == id).map(|i| world.departed.remove(i));
    let mut e = e.or(left)?;
    (e.dead, e.player_mut().gone) = (false, false);
    Some(e)
}

/// Bring a player into a world, lifted out of whatever is in the way.
fn enter(world: &mut World, mut e: Entity) {
    world.load_chunk(e.x.floor() as i32 >> 4, e.z.floor() as i32 >> 4);
    while e.y < 128.0 && !obstacles(world, &e, &e.aabb).is_empty() {
        let (x, y, z) = (e.x, e.y + 1.0, e.z);
        e.set_position(x, y, z);
    }
    world.spawn_entity(e);
}

fn random_seed() -> i64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() as i64
}

/// Offsets around the center, ring by ring.
fn spiral(distance: i32) -> Vec<(i32, i32)> {
    let mut out: Vec<_> = (-distance..=distance).flat_map(|x| (-distance..=distance).map(move |z| (x, z))).collect();
    out.sort_by_key(|(x, z)| x.abs().max(z.abs()));
    out
}

/// A place within ten blocks of the world spawn.
fn spawn_place(world: &mut World) -> [f64; 3] {
    let (x, y, z) = world.spawn;
    if !world.has_sky() {
        return [x as f64 + 0.5, y as f64, z as f64 + 0.5];
    }
    let x = x + world.rand.next_i32_bound(20) - 10;
    world.load_chunk(x >> 4, z >> 4);
    // The original asks for the height before it moves along z.
    let y = world.rain_height(x, z);
    let z = z + world.rand.next_i32_bound(20) - 10;
    world.load_chunk(x >> 4, z >> 4);
    [x as f64 + 0.5, y as f64, z as f64 + 0.5]
}

fn send_time(seat: &mut Seat, world: &World) {
    seat.send(Packet::TimeUpdate { time: world.time });
    if world.weather.is_raining() {
        seat.send(Packet::GameState { reason: 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("melon_server_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("server.properties"), "server-port=0\nlevel-seed=1\nallow-nether=false\n").unwrap();
        dir
    }

    fn enter(server: &mut Server, name: &str) -> TcpStream {
        let client = TcpStream::connect(server.address().unwrap()).unwrap();
        server.listener.set_nonblocking(false).unwrap();
        let (stream, _) = server.listener.accept().unwrap();
        server.listener.set_nonblocking(true).unwrap();
        server.join(Connection::new(stream, Side::Server).unwrap(), name.into());
        client
    }

    #[test]
    fn a_fault_costs_only_the_player_who_caused_it() {
        let dir = folder("fault");
        let mut server = Server::start(&dir).unwrap();
        let _a = enter(&mut server, "alice");
        let _b = enter(&mut server, "bob");
        server.guard(1, |s| {
            s.act(1, |e, _| {
                e.living.health = 7;
                panic!("on purpose")
            });
        });
        assert_eq!(server.entity(1).unwrap().living.health, 7, "the body is back in the world");
        assert!(server.players[1].leaving.is_some() && server.players[0].leaving.is_none());
        server.tick();
        assert_eq!(server.players.len(), 1);
        assert_eq!(server.worlds.save.load_player("bob").unwrap().unwrap().living.health, 7);
        drop(server);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn players_are_saved_along_with_the_chunks_and_damaged_files_are_kept() {
        let dir = folder("files");
        let players = dir.join("world").join("players");
        let mut server = Server::start(&dir).unwrap();
        std::fs::write(players.join("alice.dat"), "damaged").unwrap();
        let _a = enter(&mut server, "alice");
        assert_eq!(std::fs::read(players.join("alice.dat_broken1")).unwrap(), b"damaged");
        for _ in 0..AUTOSAVE_PERIOD {
            server.tick();
        }
        // Killed: nothing else gets written.
        drop(server);
        let server = Server::start(&dir).unwrap();
        assert!(server.worlds.save.load_player("alice").unwrap().is_some());
        drop(server);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
