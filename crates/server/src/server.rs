//! The server: worlds, players and the tick that drives them.

use crate::lists::NameList;
use crate::player::{Player, EYE_HEIGHT, MAX_AIR, MAX_HEALTH};
use crate::properties::Properties;
use crate::tracker::{Outbox, Tracker, Watcher};
use melon_core::net::adapter::{self, items, EntityIds, Pos, ServerWorld, Signal, Tile};
use melon_core::net::connection::Connection;
use melon_core::net::geom::Aabb;
use melon_core::net::region::{compress, Region, WORLD_HEIGHT};
use melon_core::net::wire::WireItem;
use melon_core::packets::{BlockRecord, Packet, Side, PROTOCOL_VERSION};
use melon_core::{log_error, log_info};
use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
/// Ticks that a new connection has for its login.
const LOGIN_TICKS: u32 = 600;
/// Chunk data packets that may wait in a connection before the server holds back.
const BULK_LIMIT: usize = 4;
/// Block changes in one chunk and tick from which a whole region is sent.
const REGION_THRESHOLD: usize = 10;
/// Chunks around the spawn that stay loaded once they are.
const SPAWN_CHUNKS: i32 = 8;

/// A connection before its login.
struct Newcomer {
    conn: Connection,
    ticks: u32,
}

pub struct Dimension {
    pub world: ServerWorld,
    pub tracker: Tracker,
    /// Changed blocks per chunk since the last flush.
    changes: HashMap<(i32, i32), Vec<Pos>>,
}

pub struct Server {
    pub(crate) properties: Properties,
    pub(crate) dir: PathBuf,
    listener: TcpListener,
    newcomers: Vec<Newcomer>,
    pub(crate) players: Vec<Player>,
    pub(crate) dimensions: Vec<Dimension>,
    pub(crate) ids: EntityIds,
    pub(crate) ops: NameList,
    pub(crate) banned: NameList,
    pub(crate) banned_ips: NameList,
    pub(crate) white_list: NameList,
    pub(crate) outbox: Outbox,
    pub(crate) ticks: u64,
    pub(crate) saving: bool,
    pub(crate) stopping: bool,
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
        let dir = root.join(properties.text("level-name"));
        let seed = properties.seed().unwrap_or_else(random_seed);
        let failed = |e: melon_core::MelonError| io::Error::other(e.to_string());

        let mut ids = EntityIds::default();
        let mut level = adapter::load_level(&dir, seed);
        let mut overworld = ServerWorld::open(&dir, 0, level.clone()).map_err(failed)?;
        if level.spawn.1 < 0 {
            level.spawn = overworld.find_spawn(&mut ids);
            overworld.level = level.clone();
            adapter::save_level(&dir, properties.text("level-name"), &level).map_err(failed)?;
        }
        let nether = ServerWorld::open(&dir, -1, level).map_err(failed)?;
        let dimensions = [overworld, nether]
            .map(|world| Dimension { world, tracker: Tracker::default(), changes: HashMap::new() })
            .into_iter()
            .collect();
        Ok(Self {
            ops: list("ops.txt")?,
            banned: list("banned-players.txt")?,
            banned_ips: list("banned-ips.txt")?,
            white_list: list("white-list.txt")?,
            properties,
            dir,
            listener,
            newcomers: Vec::new(),
            players: Vec::new(),
            dimensions,
            ids,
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

    /// Run until a stop command or, with a limit, for that many ticks. Saves at the end.
    pub fn run(&mut self, limit: Option<u64>) {
        let mut next = Instant::now();
        while !self.stopping && limit.is_none_or(|n| self.ticks < n) {
            self.tick();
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
    }

    pub fn shut_down(&mut self) {
        for i in 0..self.players.len() {
            self.close_window(i);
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
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
        self.accept();
        self.pump();
        self.log_in();
        let lines: Vec<String> = self.console.iter().flat_map(|c| c.try_iter()).collect();
        for line in lines {
            self.command(None, &line);
        }
        for i in 0..self.players.len() {
            self.players[i].moves_this_tick = 0;
            for packet in self.players[i].conn.tick() {
                if self.players[i].leaving.is_none() {
                    self.handle(i, packet);
                }
            }
        }
        self.advance_sleep();
        for dimension in &mut self.dimensions {
            dimension.world.tick(&mut self.ids);
        }
        for i in 0..self.players.len() {
            if self.players[i].leaving.is_none() {
                self.tick_player(i);
            }
        }
        self.deliver_signals();
        self.track();
        self.flush_blocks();
        if self.ticks % 20 == 0 {
            for player in &mut self.players {
                let time = self.dimensions[player.world].world.level.time;
                player.send(Packet::TimeUpdate { time });
            }
        }
        self.remove_leavers();
        if self.ticks % 100 == 0 {
            self.unload_chunks();
        }
        let interval = self.properties.number("save-interval").max(20) as u64;
        if self.saving && self.ticks % interval == 0 {
            self.save_all();
        }
        self.pump();
    }

    // Login

    fn accept(&mut self) {
        while let Ok((stream, peer)) = self.listener.accept() {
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

    fn join(&mut self, conn: Connection, name: String) {
        if let Some(i) = self.find_player(&name) {
            self.kick(i, "You logged in from another location");
            self.remove_leavers();
        }
        let mut player = Player::new(conn, name.clone(), self.ids.next());
        let record = adapter::load_player(&self.dir, &name);
        let is_known = record.is_some();
        if let Some(record) = record {
            player.world = (record.dimension == -1 && self.properties.flag("allow-nether")) as usize;
            player.restore(record);
        }
        log_info!("server", "{name} [{}] logged in with entity id {}", player.conn.peer(), player.id);
        let dimension = &mut self.dimensions[player.world];
        if !is_known {
            player.pos = spawn_place(&mut dimension.world, &mut self.ids);
        }
        lift_out_of_blocks(&mut player, &mut dimension.world, &mut self.ids);
        let level = dimension.world.level.clone();
        player.send(Packet::Login {
            protocol_version: player.id,
            username: String::new(),
            map_seed: level.seed,
            dimension: dimension.world.dimension,
        });
        let (x, y, z) = level.spawn;
        player.send(Packet::SpawnPosition { x, y, z });
        send_time(&mut player, &dimension.world);
        self.broadcast(&format!("\u{a7}e{name} joined the game."));
        self.players.push(player);
        let i = self.players.len() - 1;
        self.stream_chunks(i);
        let (pos, yaw, pitch) = (self.players[i].pos, self.players[i].yaw, self.players[i].pitch);
        self.teleport(i, pos, yaw, pitch);
        let player = &mut self.players[i];
        player.resend_window(&mut self.dimensions[player.world].world);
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

    fn remove_leavers(&mut self) {
        for player in &mut self.players {
            if player.leaving.is_none() && player.conn.is_over() {
                player.leaving = player.conn.closed().map(|r| format!("lost connection: {r}"));
            }
        }
        while let Some(i) = self.players.iter().position(|p| p.leaving.is_some()) {
            self.close_window(i);
            self.wake(i, false);
            self.save_player(i);
            let player = self.players.remove(i);
            self.dimensions[player.world].tracker.remove(player.id, &mut self.outbox);
            log_info!("server", "{} {}", player.name, player.leaving.as_deref().unwrap_or_default());
            self.broadcast(&format!("\u{a7}e{} left the game.", player.name));
        }
        self.deliver();
    }

    // Saves

    fn save_player(&self, i: usize) {
        let player = &self.players[i];
        let record = player.record(self.dimensions[player.world].world.dimension);
        if let Err(e) = adapter::save_player(&self.dir, &player.name, &record) {
            log_error!("server", "Failed to save player data for {}: {e}", player.name);
        }
    }

    pub(crate) fn save_all(&mut self) {
        (0..self.players.len()).for_each(|i| self.save_player(i));
        for dimension in &mut self.dimensions {
            if let Err(e) = dimension.world.save() {
                log_error!("server", "Failed to save dimension {}: {e}", dimension.world.dimension);
            }
        }
        if let Err(e) = adapter::save_level(&self.dir, self.properties.text("level-name"), &self.dimensions[0].world.level) {
            log_error!("server", "Failed to save the level: {e}");
        }
    }

    fn unload_chunks(&mut self) {
        for (index, dimension) in self.dimensions.iter_mut().enumerate() {
            let mut needed: HashSet<(i32, i32)> = HashSet::new();
            for player in self.players.iter().filter(|p| p.world == index) {
                needed.extend(&player.chunks);
            }
            let (sx, _, sz) = dimension.world.level.spawn;
            let is_spawn = |(x, z): (i32, i32)| {
                index == 0 && (x - (sx >> 4)).abs() <= SPAWN_CHUNKS && (z - (sz >> 4)).abs() <= SPAWN_CHUNKS
            };
            let loaded: Vec<_> = dimension.world.world.chunks.keys().copied().collect();
            for (x, z) in loaded.into_iter().filter(|c| !needed.contains(c) && !is_spawn(*c)) {
                if let Err(e) = dimension.world.unload_chunk(x, z) {
                    log_error!("server", "Failed to save chunk {x} {z}: {e}");
                }
            }
        }
    }

    // Messages

    pub(crate) fn broadcast(&mut self, message: &str) {
        self.players.iter_mut().for_each(|p| p.tell(message));
    }

    /// Hand the collected packets to their players.
    fn deliver(&mut self) {
        for (id, packet) in std::mem::take(&mut self.outbox) {
            if let Some(player) = self.players.iter_mut().find(|p| p.id == id) {
                player.send(packet);
            }
        }
    }

    fn deliver_signals(&mut self) {
        for (index, dimension) in self.dimensions.iter_mut().enumerate() {
            for signal in std::mem::take(&mut dimension.world.signals) {
                let (at, except, packet) = match signal {
                    Signal::Block(at) => {
                        let list = dimension.changes.entry((at.0 >> 4, at.2 >> 4)).or_default();
                        if !list.contains(&at) {
                            list.push(at);
                        }
                        continue;
                    }
                    Signal::Rain(on) => {
                        for player in self.players.iter_mut().filter(|p| p.world == index) {
                            player.send(Packet::GameState { reason: if on { 1 } else { 2 } });
                        }
                        continue;
                    }
                    Signal::Effect { id, at, data, except } => {
                        (at, except, Packet::SoundEffect { effect: id, x: at.0, y: at.1 as i8, z: at.2, data })
                    }
                    Signal::Action { at, a, b } => {
                        (at, None, Packet::BlockAction { x: at.0, y: at.1 as i16, z: at.2, a, b })
                    }
                };
                for player in self.players.iter_mut().filter(|p| p.world == index && Some(p.id) != except) {
                    if player.distance_squared([at.0 as f64, at.1 as f64, at.2 as f64]) < 64.0 * 64.0 {
                        player.send(packet.clone());
                    }
                }
            }
        }
    }

    fn track(&mut self) {
        let limit = self.view_distance() * 16 - 16;
        for (index, dimension) in self.dimensions.iter_mut().enumerate() {
            let here = || self.players.iter().filter(|p| p.world == index && p.leaving.is_none());
            let mut views: Vec<_> = dimension.world.entities.iter().filter(|e| !e.dead).map(|e| e.view.clone()).collect();
            views.extend(here().filter(|p| !p.is_dead()).map(Player::view));
            let watchers: Vec<_> = here().map(|p| Watcher { id: p.id, pos: p.pos }).collect();
            dimension.tracker.update(&views, &watchers, limit, &mut self.outbox);
            dimension.world.entities.iter_mut().for_each(|e| e.view.knocked = false);
        }
        self.players.iter_mut().for_each(|p| p.knocked = false);
        self.deliver();
    }

    // Chunks

    fn view_distance(&self) -> i32 {
        self.properties.number("view-distance").clamp(3, 15) as i32
    }

    /// Announce chunks that came into view, drop those that left it and send waiting data.
    fn stream_chunks(&mut self, i: usize) {
        let distance = self.view_distance();
        let player = &mut self.players[i];
        let world = &mut self.dimensions[player.world].world;
        let center = (player.pos[0].floor() as i32 >> 4, player.pos[2].floor() as i32 >> 4);
        if player.chunk_center != Some(center) {
            player.chunk_center = Some(center);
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
        // One chunk per movement packet, as long as the connection keeps up.
        for _ in 0..player.moves_this_tick.max(1) {
            if player.conn.bulk_waiting() >= BULK_LIMIT {
                break;
            }
            let Some((cx, cz)) = player.chunk_queue.pop_front() else { break };
            world.load_chunk(cx, cz, &mut self.ids);
            player.send(region_packet(world, Region::chunk(cx, cz)));
            tile_packets(world, &Region::chunk(cx, cz)).into_iter().for_each(|p| player.send(p));
        }
    }

    fn flush_blocks(&mut self) {
        for (index, dimension) in self.dimensions.iter_mut().enumerate() {
            let world = &dimension.world;
            for ((cx, cz), list) in dimension.changes.drain() {
                let mut packets = Vec::new();
                if let [at] = list[..] {
                    packets.push(block_packet(world, at));
                    packets.extend(tile_packet(world, at));
                } else if list.len() >= REGION_THRESHOLD {
                    let bounds = |part: fn(&Pos) -> i32| {
                        let all = list.iter().map(part);
                        (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
                    };
                    let (x, y, z) = (bounds(|p| p.0), bounds(|p| p.1), bounds(|p| p.2));
                    // Half bytes force even heights.
                    let (low, high) = (y.0 & !1, (y.1 | 1) + 1);
                    let region = Region {
                        x: x.0, y: low, z: z.0, size_x: x.1 - x.0 + 1, size_y: high - low, size_z: z.1 - z.0 + 1,
                    };
                    packets.push(region_packet(world, region));
                    packets.extend(tile_packets(world, &region));
                } else {
                    let record = |at: &Pos| {
                        let (block, meta) = world.block(*at);
                        BlockRecord::new(at.0, at.1, at.2, block, meta)
                    };
                    let records = list.iter().map(record).collect();
                    packets.push(Packet::MultiBlockChange { chunk_x: cx, chunk_z: cz, records });
                    packets.extend(list.iter().filter_map(|at| tile_packet(world, *at)));
                }
                for player in self.players.iter_mut().filter(|p| p.world == index) {
                    if player.chunks.contains(&(cx, cz)) && !player.chunk_queue.contains(&(cx, cz)) {
                        packets.iter().for_each(|p| player.send(p.clone()));
                    }
                }
            }
        }
    }

    // Players

    fn tick_player(&mut self, i: usize) {
        self.stream_chunks(i);
        self.finish_delayed_dig(i);
        if !self.players[i].is_dead() {
            self.environment(i);
            self.pick_up(i);
            self.check_window(i);
        }
        let peaceful = !self.properties.flag("spawn-monsters");
        let player = &mut self.players[i];
        player.hurt_ticks = (player.hurt_ticks - 1).max(0);
        if peaceful && !player.is_dead() && player.health < MAX_HEALTH && self.ticks % 240 == 0 {
            player.health += 1;
        }
        if player.sent_health != Some(player.health) {
            player.sent_health = Some(player.health);
            player.send(Packet::UpdateHealth { health: player.health });
        }
        player.sync_window(&mut self.dimensions[player.world].world);
        if self.ticks - player.last_sent > 20 {
            player.last_sent = self.ticks;
            player.send(Packet::KeepAlive {});
        }
        if self.players[i].touches_portal {
            self.use_portal(i);
        }
    }

    /// Damage and effects of the blocks around a player.
    // SWARM-STUB: `Entity` base tick of the physics owner covers this for every entity.
    fn environment(&mut self, i: usize) {
        let player = &mut self.players[i];
        let world = &self.dimensions[player.world].world;
        let body = player.body();
        let inner = body.grown(-0.001);
        let eye = player.eyes().map(|v| v.floor() as i32);
        let eye_block = world.block((eye[0], eye[1], eye[2])).0;
        let mut damage = Vec::new();
        if player.pos[1] < -64.0 {
            damage.push(4);
        }
        let in_water = world.any_block(&inner, |id| matches!(id, 8 | 9));
        if in_water {
            player.fall_distance = 0.0;
            player.fire = 0;
        }
        if world.any_block(&body.grown(-0.1), |id| matches!(id, 10 | 11)) {
            damage.push(4);
            player.fire = 600;
        } else if world.any_block(&inner, |id| id == 51) {
            damage.push(1);
            if !in_water {
                player.fire = 300;
            }
        }
        if player.fire > 0 {
            if player.fire % 20 == 0 {
                damage.push(1);
            }
            player.fire -= 1;
        }
        if matches!(eye_block, 8 | 9) {
            player.air -= 1;
            if player.air == -20 {
                player.air = 0;
                damage.push(2);
            }
        } else {
            player.air = MAX_AIR;
        }
        if player.sleeping.is_none() && melon_core::block::is_opaque_cube(eye_block) {
            damage.push(1);
        }
        if world.any_block(&body.grown(0.001), |id| id == 81) {
            damage.push(1);
        }
        player.touches_portal = world.any_block(&inner, |id| id == 90);
        if !player.touches_portal {
            player.portal_time = (player.portal_time - 0.05).max(0.0);
            player.portal_cooldown = (player.portal_cooldown - 1).max(0);
        }
        for amount in damage {
            self.hurt(i, amount, None);
        }
    }

    /// Deal damage in half hearts. `from` is the attacker's position.
    pub(crate) fn hurt(&mut self, i: usize, amount: i32, from: Option<[f64; 3]>) {
        if self.players[i].is_dead() || amount <= 0 {
            return;
        }
        if self.players[i].sleeping.is_some() {
            self.wake(i, false);
        }
        let player = &mut self.players[i];
        let is_new = player.hurt_ticks <= 10;
        // Within half a second only the damage above the last hit counts.
        let real = if is_new { amount } else { amount - player.last_damage };
        if real <= 0 {
            return;
        }
        player.last_damage = amount;
        if is_new {
            player.hurt_ticks = 20;
        }
        let scaled = real * (25 - player.armor_value()) + player.armor_carry;
        player.wear_armor(real);
        player.armor_carry = scaled % 25;
        player.health = (player.health as i32 - scaled / 25).max(0) as i16;
        if is_new {
            if let Some(from) = from {
                let (dx, dz) = (from[0] - player.pos[0], from[2] - player.pos[2]);
                let length = dx.hypot(dz).max(0.01);
                let m = player.motion;
                player.motion = [m[0] / 2.0 - dx / length * 0.4, (m[1] / 2.0 + 0.4).min(0.4), m[2] / 2.0 - dz / length * 0.4];
            }
            player.knocked = true;
            let id = player.id;
            self.dimensions[player.world].tracker.send_with_self(id, Packet::EntityStatus { entity_id: id, status: 2 }, &mut self.outbox);
        }
        if self.players[i].is_dead() {
            self.die(i);
        }
    }

    fn die(&mut self, i: usize) {
        self.close_window(i);
        let id = self.players[i].id;
        let status = Packet::EntityStatus { entity_id: id, status: 3 };
        self.dimensions[self.players[i].world].tracker.send_with_self(id, status, &mut self.outbox);
        for slot in 0..self.players[i].inventory.len() {
            if let Some(item) = self.players[i].inventory[slot].take() {
                self.throw(i, item, true);
            }
        }
    }

    /// Throw a stack from the player's hands: ahead, or around the player when `scatter` is set.
    pub(crate) fn throw(&mut self, i: usize, item: WireItem, scatter: bool) {
        let player = &self.players[i];
        let world = &mut self.dimensions[player.world].world;
        let mut random = || world.random.next_f32() as f64;
        let turn = std::f64::consts::TAU;
        let motion = if scatter {
            let (speed, angle) = (random() * 0.5, random() * turn);
            [-angle.sin() * speed, 0.2, angle.cos() * speed]
        } else {
            let (yaw, pitch) = ((player.yaw as f64).to_radians(), (player.pitch as f64).to_radians());
            let (angle, speed) = (random() * turn, random() * 0.02);
            [
                -yaw.sin() * pitch.cos() * 0.3 + angle.cos() * speed,
                -pitch.sin() * 0.3 + 0.1 + (random() - random()) * 0.1,
                yaw.cos() * pitch.cos() * 0.3 + angle.sin() * speed,
            ]
        };
        let [x, y, z] = player.pos;
        world.spawn_item([x, y + EYE_HEIGHT - 0.3, z], motion, item, 40, &mut self.ids);
    }

    fn pick_up(&mut self, i: usize) {
        let player = &mut self.players[i];
        let dimension = &mut self.dimensions[player.world];
        let mut reach = player.body();
        for axis in [0, 2] {
            reach.min[axis] -= 1.0;
            reach.max[axis] += 1.0;
        }
        for entity in &mut dimension.world.entities {
            let Some(item) = entity.item.as_mut().filter(|item| item.pickup_delay == 0) else { continue };
            let [x, y, z] = entity.view.pos;
            if entity.dead || !Aabb::standing(x, y - 0.125, z, 0.25, 0.25).intersects(&reach) {
                continue;
            }
            let left = player.take_in(item.stack);
            if left < item.stack.count {
                item.stack.count = left;
                let packet = Packet::CollectItem { item_entity_id: entity.view.id, collector_id: player.id };
                dimension.tracker.send(entity.view.id, packet, &mut self.outbox);
                entity.dead = left == 0;
            }
        }
    }

    /// Put the player somewhere and wait until the client confirms it.
    pub(crate) fn teleport(&mut self, i: usize, pos: [f64; 3], yaw: f32, pitch: f32) {
        let player = &mut self.players[i];
        player.pos = pos;
        (player.yaw, player.pitch) = (yaw, pitch);
        player.teleport = Some(pos);
        player.floating_ticks = 0;
        let [x, y, z] = pos;
        // To the client the fields of eyes and feet are swapped.
        player.send(Packet::PlayerPositionLook { x, y: y + EYE_HEIGHT, stance: y, z, yaw, pitch, on_ground: false });
    }

    /// Bring a dead player back, to the bed when there is one.
    pub(crate) fn respawn(&mut self, i: usize) {
        self.change_dimension(i, 0);
        let world = &mut self.dimensions[0].world;
        let player = &mut self.players[i];
        let mut place = None;
        if let Some(bed) = player.bed {
            world.load_chunk(bed.0 >> 4, bed.2 >> 4, &mut self.ids);
            place = world.bed_exit(bed).map(|(x, y, z)| [x as f64 + 0.5, y as f64 + 0.1, z as f64 + 0.5]);
            if place.is_none() {
                player.bed = None;
                player.send(Packet::GameState { reason: 0 });
            }
        }
        player.pos = place.unwrap_or_else(|| spawn_place(world, &mut self.ids));
        player.health = MAX_HEALTH;
        player.sent_health = None;
        (player.air, player.fire, player.fall_distance) = (MAX_AIR, 0, 0.0);
        (player.motion, player.hurt_ticks) = ([0.0; 3], 0);
        lift_out_of_blocks(player, world, &mut self.ids);
        self.arrive(i);
    }

    /// Take the player out of the current dimension and tell the client which one comes next.
    fn change_dimension(&mut self, i: usize, to: usize) {
        self.close_window(i);
        self.wake(i, false);
        let player = &mut self.players[i];
        self.dimensions[player.world].tracker.remove(player.id, &mut self.outbox);
        for (chunk_x, chunk_z) in player.chunks.drain() {
            player.conn.send(Packet::PreChunk { chunk_x, chunk_z, load: false });
        }
        player.chunk_queue.clear();
        player.chunk_center = None;
        player.digging = None;
        player.world = to;
        player.send(Packet::Respawn { dimension: self.dimensions[to].world.dimension });
    }

    /// Everything a client needs after `change_dimension` once the position is set.
    fn arrive(&mut self, i: usize) {
        self.deliver();
        self.stream_chunks(i);
        let (pos, yaw, pitch) = (self.players[i].pos, self.players[i].yaw, self.players[i].pitch);
        self.teleport(i, pos, yaw, pitch);
        let player = &mut self.players[i];
        let world = &mut self.dimensions[player.world].world;
        send_time(player, world);
        player.resend_window(world);
        player.sent_health = None;
    }

    fn use_portal(&mut self, i: usize) {
        if !self.properties.flag("allow-nether") {
            return;
        }
        let player = &mut self.players[i];
        if player.portal_cooldown > 0 {
            player.portal_cooldown = 10;
            return;
        }
        player.portal_time += 0.0125;
        if player.portal_time < 1.0 {
            return;
        }
        (player.portal_time, player.portal_cooldown) = (0.0, 10);
        let to = 1 - player.world;
        // One block in the nether is eight in the overworld.
        let scale = if to == 1 { 0.125 } else { 8.0 };
        let (x, z) = (player.pos[0] * scale, player.pos[2] * scale);
        self.change_dimension(i, to);
        self.players[i].pos = self.dimensions[to].world.portal_exit(x, z, &mut self.ids);
        self.arrive(i);
    }

    // Beds

    fn advance_sleep(&mut self) {
        for i in 0..self.players.len() {
            let Some(bed) = self.players[i].sleeping else { continue };
            self.players[i].sleep_ticks = (self.players[i].sleep_ticks + 1).min(100);
            let world = &self.dimensions[self.players[i].world].world;
            if world.block(bed).0 != 26 {
                self.wake(i, false);
            } else if world.is_day() {
                self.wake(i, true);
            }
        }
        let asleep = |p: &Player| p.sleeping.is_some() && p.sleep_ticks >= 100;
        if self.players.is_empty() || !self.players.iter().all(asleep) {
            return;
        }
        let world = &mut self.dimensions[0].world;
        let morning = world.level.time + 24000;
        world.level.time = morning - morning % 24000;
        world.stop_weather();
        (0..self.players.len()).for_each(|i| self.wake(i, true));
    }

    /// Get a player out of bed. `remember` makes the bed the spawn point.
    pub(crate) fn wake(&mut self, i: usize, remember: bool) {
        let Some(bed) = self.players[i].sleeping.take() else { return };
        let player = &mut self.players[i];
        let dimension = &mut self.dimensions[player.world];
        player.sleep_ticks = 0;
        if remember {
            player.bed = Some(bed);
        }
        let (block, meta) = dimension.world.block(bed);
        if block == 26 {
            // Bit 4 marks a used bed.
            dimension.world.set_block(bed, block, meta & !4);
        }
        let (x, y, z) = dimension.world.bed_exit(bed).unwrap_or((bed.0, bed.1 + 1, bed.2));
        let (id, yaw, pitch) = (player.id, player.yaw, player.pitch);
        dimension.tracker.send_with_self(id, Packet::Animation { entity_id: id, animation: 3 }, &mut self.outbox);
        self.deliver();
        self.teleport(i, [x as f64 + 0.5, y as f64 + 0.1, z as f64 + 0.5], yaw, pitch);
    }

    pub(crate) fn go_to_bed(&mut self, i: usize, head: Pos) {
        let player = &self.players[i];
        let dimension = &mut self.dimensions[player.world];
        if dimension.world.dimension != 0 {
            self.explode_bed(i, head);
            return;
        }
        let taken = self.players.iter().any(|p| p.world == player.world && p.sleeping == Some(head));
        let far = [(head.0, 0, 3.0), (head.1, 1, 2.0), (head.2, 2, 3.0)]
            .iter()
            .any(|&(at, axis, reach)| (player.pos[axis] - at as f64).abs() > reach);
        if taken {
            self.players[i].tell("This bed is occupied");
        } else if dimension.world.is_day() {
            self.players[i].tell("You can only sleep at night");
        } else if !far && player.sleeping.is_none() {
            let (block, meta) = dimension.world.block(head);
            dimension.world.set_block(head, block, meta | 4);
            let along = [(0.5, 0.9), (0.1, 0.5), (0.5, 0.1), (0.9, 0.5)][(meta & 3) as usize];
            let player = &mut self.players[i];
            player.pos = [head.0 as f64 + along.0, head.1 as f64 + 0.9375, head.2 as f64 + along.1];
            player.motion = [0.0; 3];
            player.sleeping = Some(head);
            player.sleep_ticks = 0;
            let (id, pos, yaw, pitch) = (player.id, player.pos, player.yaw, player.pitch);
            let packet = Packet::UseBed { entity_id: id, in_bed: 0, x: head.0, y: head.1 as i8, z: head.2 };
            dimension.tracker.send(id, packet.clone(), &mut self.outbox);
            self.teleport(i, pos, yaw, pitch);
            self.players[i].send(packet);
        }
    }

    /// A bed in a dimension without mornings.
    // SWARM-STUB: the explosion owner supplies destroyed blocks, fire and exact damage.
    fn explode_bed(&mut self, i: usize, head: Pos) {
        let index = self.players[i].world;
        let world = &mut self.dimensions[index].world;
        let (dx, dz) = adapter::bed_step(world.block(head).1);
        world.set_block(head, 0, 0);
        world.set_block((head.0 - dx, head.1, head.2 - dz), 0, 0);
        let center = [head.0 as f64 + 0.5, head.1 as f64 + 0.5, head.2 as f64 + 0.5];
        for other in 0..self.players.len() {
            let distance = self.players[other].distance_squared(center).sqrt() / 10.0;
            if self.players[other].world != index {
                continue;
            }
            if distance <= 1.0 {
                let force = 1.0 - distance;
                self.hurt(other, ((force * force + force) / 2.0 * 8.0 * 10.0 + 1.0) as i32, Some(center));
            }
            let [x, y, z] = center;
            self.players[other].send(Packet::Explosion { x, y, z, radius: 5.0, destroyed: Vec::new() });
        }
    }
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
fn spawn_place(world: &mut ServerWorld, ids: &mut EntityIds) -> [f64; 3] {
    let (mut x, _, mut z) = world.level.spawn;
    x += world.random.next_i32_bound(20) - 10;
    z += world.random.next_i32_bound(20) - 10;
    world.load_chunk(x >> 4, z >> 4, ids);
    [x as f64 + 0.5, world.surface(x, z) as f64, z as f64 + 0.5]
}

fn lift_out_of_blocks(player: &mut Player, world: &mut ServerWorld, ids: &mut EntityIds) {
    world.load_chunk(player.pos[0].floor() as i32 >> 4, player.pos[2].floor() as i32 >> 4, ids);
    while player.pos[1] < WORLD_HEIGHT as f64 && !world.collision_boxes(&player.body()).is_empty() {
        player.pos[1] += 1.0;
    }
}

fn send_time(player: &mut Player, world: &ServerWorld) {
    player.send(Packet::TimeUpdate { time: world.level.time });
    if world.level.raining {
        player.send(Packet::GameState { reason: 1 });
    }
}

pub(crate) fn block_packet(world: &ServerWorld, at: Pos) -> Packet {
    let (block_type, block_metadata) = world.block(at);
    Packet::BlockChange { x: at.0, y: at.1 as u8, z: at.2, block_type, block_metadata }
}

fn region_packet(world: &ServerWorld, region: Region) -> Packet {
    Packet::MapChunk {
        x: region.x,
        y: region.y as i16,
        z: region.z,
        x_size_minus1: (region.size_x - 1) as u8,
        y_size_minus1: (region.size_y - 1) as u8,
        z_size_minus1: (region.size_z - 1) as u8,
        compressed_data: compress(&world.region_payload(&region)),
    }
}

/// Only signs have content that every client sees.
fn tile_packet(world: &ServerWorld, at: Pos) -> Option<Packet> {
    match world.tiles.get(&at) {
        Some(Tile::Sign(lines)) => Some(Packet::UpdateSign { x: at.0, y: at.1 as i16, z: at.2, lines: lines.clone() }),
        _ => None,
    }
}

fn tile_packets(world: &ServerWorld, region: &Region) -> Vec<Packet> {
    let inside = |at: &Pos| {
        (region.x..region.x + region.size_x).contains(&at.0)
            && (region.y..region.y + region.size_y).contains(&at.1)
            && (region.z..region.z + region.size_z).contains(&at.2)
    };
    world.tiles.keys().filter(|at| inside(at)).filter_map(|at| tile_packet(world, *at)).collect()
}

/// Whether the ID can be handed out by a command.
pub(crate) fn is_item(id: i32) -> bool {
    items::exists(id)
}
