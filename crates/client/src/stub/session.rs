//! Worlds on top of the old `melon_core::game::Game`, single player and over the network.

use crate::audio::blocks::block_sound;
use crate::input::{MoveInput, ViewAngles};
use crate::options::Options;
use crate::plug::*;
use melon_core::game::{Game, Input};
use melon_core::items::{ItemEntity, ItemStack};
use melon_core::packets::Packet;
use melon_core::world::{inflate_zlib, Chunk, World};
use std::collections::HashSet;
use std::io;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

const EYE_HEIGHT: f64 = 1.62;
const PROTOCOL: i32 = 14;
const LOAD_RADIUS: i32 = 8;
const REACH: f64 = 4.0;
const CHUNK_BYTES: usize = 16 * 128 * 16 * 5 / 2;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The old game measures yaw from north, Beta from south.
const LEGACY_YAW: f32 = 180.0;

enum Update {
    Progress(Progress),
    Game(Box<Game>, PathBuf),
    Joined(Box<Game>, TcpStream),
    Failed(String, String),
}

struct ThreadLoader(Receiver<Update>);

impl Loader for ThreadLoader {
    fn poll(&mut self) -> LoadStep {
        let mut latest = None;
        loop {
            match self.0.try_recv() {
                Ok(Update::Progress(p)) => latest = Some(p),
                Ok(Update::Game(game, dir)) => return LoadStep::Ready(Box::new(LegacySession::local(*game, dir))),
                Ok(Update::Joined(game, stream)) => match LegacySession::remote(*game, stream) {
                    Ok(session) => return LoadStep::Ready(Box::new(session)),
                    Err(e) => return LoadStep::Failed { title: "Failed to connect to the server".into(), reason: e.to_string() },
                },
                Ok(Update::Failed(title, reason)) => return LoadStep::Failed { title, reason },
                Err(TryRecvError::Empty) => {
                    return LoadStep::Working(latest.unwrap_or(Progress { percent: -1, ..Default::default() }))
                }
                Err(TryRecvError::Disconnected) => {
                    return LoadStep::Failed { title: "Could not load the world".into(), reason: "the loader stopped".into() }
                }
            }
        }
    }
}

pub struct Worlds {
    /// Holds one folder per world.
    pub saves: PathBuf,
}

impl SessionFactory for Worlds {
    fn start(&mut self, request: &StartRequest, username: &str) -> Box<dyn Loader> {
        let (tx, rx) = mpsc::channel();
        match request.clone() {
            StartRequest::Local { folder, seed, .. } => {
                let dir = self.saves.join(folder);
                thread::spawn(move || load_local(dir, seed, &tx));
            }
            StartRequest::Remote { host, port } => {
                let username = username.to_string();
                thread::spawn(move || {
                    let _ = tx.send(match join(&host, port, &username) {
                        Ok(stream) => Update::Joined(Box::new(empty_game()), stream),
                        Err(e) => Update::Failed("Failed to connect to the server".into(), e),
                    });
                });
            }
        }
        Box::new(ThreadLoader(rx))
    }
}

fn load_local(dir: PathBuf, seed: i64, out: &Sender<Update>) {
    let exists = dir.join("level.dat").exists();
    let title = if exists { "Loading level" } else { "Generating level" };
    let report = |stage: &str, percent| {
        let _ = out.send(Update::Progress(Progress { title: title.into(), stage: stage.into(), percent }));
    };
    report("Building terrain", 0);
    let mut game = if exists {
        match Game::load_from(&dir) {
            Ok(game) => game,
            Err(e) => {
                let _ = out.send(Update::Failed("Could not load the world".into(), e.to_string()));
                return;
            }
        }
    } else {
        Game::new(seed)
    };
    let (cx, cz) = (game.spawn_x >> 4, game.spawn_z >> 4);
    let mut done = 0;
    for x in cx - LOAD_RADIUS..=cx + LOAD_RADIUS {
        for z in cz - LOAD_RADIUS..=cz + LOAD_RADIUS {
            report("Building terrain", done * 100 / 289);
            done += 1;
            game.ensure_chunks_around(x, z, 0);
        }
    }
    report("Simulating world for a bit", -1);
    let _ = out.send(Update::Game(Box::new(game), dir));
}

/// A world that waits for chunks from a server.
fn empty_game() -> Game {
    let mut game = Game::new(0);
    game.world = World::new();
    game.inventory.slots.iter_mut().for_each(|slot| *slot = None);
    game
}

fn join(host: &str, port: u16, username: &str) -> Result<TcpStream, String> {
    let address = (host, port).to_socket_addrs().map_err(|_| format!("Unknown host '{host}'"))?.next();
    let address = address.ok_or_else(|| format!("Unknown host '{host}'"))?;
    let mut stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|e| e.to_string())?;
    let timeouts = |s: &TcpStream, t| s.set_read_timeout(t).and_then(|_| s.set_write_timeout(Some(CONNECT_TIMEOUT)));
    timeouts(&stream, Some(CONNECT_TIMEOUT)).map_err(|e| e.to_string())?;
    let send = |s: &mut TcpStream, p: Packet| p.write_to(s).map_err(|e| e.to_string());
    send(&mut stream, Packet::Handshake { username_or_hash: username.into() })?;
    match Packet::read_from(&mut stream).map_err(|e| e.to_string())? {
        Packet::Handshake { username_or_hash } if username_or_hash != "-" => {
            // SWARM-STUB: the network module owns session verification.
            return Err("This server verifies accounts, which is not supported yet".into());
        }
        Packet::Disconnect { reason } => return Err(reason),
        _ => {}
    }
    send(&mut stream, Packet::Login { protocol_version: PROTOCOL, username: username.into(), map_seed: 0, dimension: 0 })?;
    timeouts(&stream, None).map_err(|e| e.to_string())?;
    Ok(stream)
}

/// A server connection. A thread reads packets; the game thread writes them.
struct Link {
    stream: TcpStream,
    packets: Receiver<Result<Packet, String>>,
    placed: bool,
}

impl Link {
    fn new(stream: TcpStream) -> io::Result<Self> {
        let mut reader = stream.try_clone()?;
        let (tx, packets) = mpsc::channel();
        thread::spawn(move || loop {
            let packet = Packet::read_from(&mut reader).map_err(|e| e.to_string());
            let failed = packet.is_err();
            if tx.send(packet).is_err() || failed {
                return;
            }
        });
        Ok(Link { stream, packets, placed: false })
    }

    fn send(&mut self, packet: Packet) {
        // A broken connection is reported by the reader.
        let _ = packet.write_to(&mut self.stream);
    }
}

enum Place {
    Local { dir: PathBuf, wanted: Sender<(i32, i32)>, chunks: Receiver<Chunk>, asked: HashSet<(i32, i32)> },
    Remote(Link),
}

pub struct LegacySession {
    game: Game,
    place: Place,
    angles: ViewAngles,
    prev_pos: [f64; 3],
    events: Vec<WorldEvent>,
    chat_seen: usize,
    walked: f64,
    next_step: i32,
}

impl LegacySession {
    fn local(game: Game, dir: PathBuf) -> Self {
        let seed = game.seed;
        let (wanted, requests) = mpsc::channel::<(i32, i32)>();
        let (out, chunks) = mpsc::channel();
        thread::spawn(move || {
            for (x, z) in requests {
                if out.send(Game::generate_chunk_static(seed, x, z)).is_err() {
                    return;
                }
            }
        });
        Self::new(game, Place::Local { dir, wanted, chunks, asked: HashSet::new() })
    }

    fn remote(game: Game, stream: TcpStream) -> io::Result<Self> {
        Ok(Self::new(game, Place::Remote(Link::new(stream)?)))
    }

    fn new(game: Game, place: Place) -> Self {
        let p = &game.player;
        let (yaw, pitch) = (p.yaw - LEGACY_YAW, p.pitch);
        let angles = ViewAngles { yaw, pitch, prev_yaw: yaw, prev_pitch: pitch };
        let prev_pos = [p.x, p.y + EYE_HEIGHT, p.z];
        let chat_seen = game.chat.len();
        LegacySession { game, place, angles, prev_pos, events: Vec::new(), chat_seen, walked: 0.0, next_step: 1 }
    }

    fn eye(&self) -> [f64; 3] {
        [self.game.player.x, self.game.player.y + EYE_HEIGHT, self.game.player.z]
    }

    fn send(&mut self, packet: Packet) {
        if let Place::Remote(link) = &mut self.place {
            link.send(packet);
        }
    }

    fn changed(&mut self, x: i32, y: i32, z: i32) {
        self.events.push(WorldEvent::BlockChanged { x, y, z });
    }

    /// Ask for missing chunks and take over finished ones.
    fn stream_chunks(&mut self, radius: i32) {
        let Place::Local { wanted, chunks, asked, .. } = &mut self.place else { return };
        for key in self.game.wanted_chunks(radius) {
            if asked.insert(key) {
                let _ = wanted.send(key);
            }
        }
        for chunk in chunks.try_iter().take(4) {
            let (x, z) = (chunk.x, chunk.z);
            asked.remove(&(x, z));
            if !self.game.world.has_chunk(x, z) {
                self.game.world.put_chunk(chunk);
                // The edges of the four neighbours were drawn against nothing.
                for (cx, cz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    self.events.push(WorldEvent::BlockChanged { x: cx * 16 + 8, y: 0, z: cz * 16 + 8 });
                }
            }
        }
    }

    fn receive(&mut self) {
        loop {
            let Place::Remote(link) = &mut self.place else { return };
            match link.packets.try_recv() {
                Ok(Ok(packet)) => self.handle(packet),
                Ok(Err(reason)) => return self.events.push(WorldEvent::Disconnected(reason)),
                Err(_) => return,
            }
        }
    }

    fn handle(&mut self, packet: Packet) {
        match packet {
            Packet::MapChunk { x, z, compressed_data, .. } => {
                let mut chunk = Chunk::new(x >> 4, z >> 4);
                let loaded = inflate_zlib(&compressed_data, CHUNK_BYTES).and_then(|raw| chunk.apply_raw_payload(&raw));
                if loaded.is_ok() {
                    self.game.world.put_chunk(chunk);
                    self.changed(x, 0, z);
                    self.changed(x + 15, 0, z + 15);
                }
            }
            Packet::PreChunk { chunk_x, chunk_z, load: false } => drop(self.game.world.remove_chunk(chunk_x, chunk_z)),
            Packet::BlockChange { x, y, z, block_type, block_metadata } => {
                let y = y as u8 as i32;
                self.game.world.set_block(x, y, z, block_type as u8, block_metadata as u8);
                self.changed(x, y, z);
            }
            Packet::PlayerPositionLook { x, y, z, yaw, pitch, on_ground, .. } => {
                let p = &mut self.game.player;
                (p.x, p.y, p.z) = (x, y, z);
                (p.vx, p.vy, p.vz) = (0.0, 0.0, 0.0);
                self.angles = ViewAngles { yaw, pitch, prev_yaw: yaw, prev_pitch: pitch };
                self.prev_pos = self.eye();
                self.send(Packet::PlayerPositionLook { x, y, stance: y + EYE_HEIGHT, z, yaw, pitch, on_ground });
                if let Place::Remote(link) = &mut self.place {
                    link.placed = true;
                }
            }
            Packet::KeepAlive => self.send(Packet::KeepAlive),
            Packet::TimeUpdate { time } => self.game.world_time = time,
            Packet::UpdateHealth { health } => self.game.player.health = health as i32,
            Packet::Chat { message } => self.events.push(WorldEvent::Chat(message)),
            Packet::Disconnect { reason } => self.events.push(WorldEvent::Disconnected(reason)),
            _ => {}
        }
    }

    fn step_sounds(&mut self, from: [f64; 3]) {
        let to = self.eye();
        self.walked += ((to[0] - from[0]).powi(2) + (to[2] - from[2]).powi(2)).sqrt() * 0.6;
        if self.walked <= self.next_step as f64 || !self.game.player.on_ground {
            return;
        }
        let (x, z) = (to[0].floor() as i32, to[2].floor() as i32);
        let y = (self.game.player.y - 0.2).floor() as i32;
        let id = self.block_id(x, y, z);
        if id == 0 {
            return;
        }
        self.next_step += 1;
        if (8..=11).contains(&id) {
            return;
        }
        let sound = block_sound(if self.block_id(x, y + 1, z) == 78 { 78 } else { id });
        let (name, volume, pitch) = (sound.step_name.to_string(), sound.volume * 0.15, sound.pitch);
        self.events.push(WorldEvent::Sound { name, x: to[0], y: self.game.player.y, z: to[2], volume, pitch });
    }

    fn take_from_hand(&mut self) {
        let slot = &mut self.game.inventory.slots[self.game.inventory.selected];
        if let Some(stack) = slot {
            stack.count -= 1;
            if stack.count == 0 {
                *slot = None;
            }
        }
    }
}

impl Session for LegacySession {
    fn is_remote(&self) -> bool {
        matches!(self.place, Place::Remote(_))
    }

    fn world(&self) -> &World {
        &self.game.world
    }

    fn world_mut(&mut self) -> &mut World {
        &mut self.game.world
    }

    fn player(&self) -> PlayerView {
        let health = self.game.player.health;
        PlayerView { pos: self.eye(), prev_pos: self.prev_pos, angles: self.angles, health, sleeping: false, in_wall: false }
    }

    fn turn(&mut self, yaw: f32, pitch: f32) {
        self.angles.turn(yaw, pitch);
    }

    fn tick(&mut self, input: MoveInput, _options: &Options) {
        self.receive();
        self.prev_pos = self.eye();
        (self.angles.prev_yaw, self.angles.prev_pitch) = (self.angles.yaw, self.angles.pitch);
        let (px, pz) = (self.game.player.x.floor() as i32 >> 4, self.game.player.z.floor() as i32 >> 4);
        let ready = match &self.place {
            Place::Local { .. } => true,
            Place::Remote(link) => link.placed,
        };
        if ready && self.game.world.has_chunk(px, pz) {
            let from = self.eye();
            self.game.step_player(Input {
                forward: input.forward > 0.0,
                back: input.forward < 0.0,
                left: input.strafe > 0.0,
                right: input.strafe < 0.0,
                jump: input.jump,
                sneak: input.sneak,
                yaw: self.angles.yaw + LEGACY_YAW,
                pitch: self.angles.pitch,
            });
            self.step_sounds(from);
        }
        if self.is_remote() {
            self.game.mobs.clear();
            if ready {
                let p = &self.game.player;
                let (x, y, z, on_ground) = (p.x, p.y, p.z, p.on_ground);
                let (yaw, pitch) = (self.angles.yaw, self.angles.pitch);
                self.send(Packet::PlayerPositionLook { x, y, stance: y + EYE_HEIGHT, z, yaw, pitch, on_ground });
            }
        } else {
            self.stream_chunks(LOAD_RADIUS);
        }
    }

    fn drain_events(&mut self, out: &mut Vec<WorldEvent>) {
        out.append(&mut self.events);
        out.extend(self.game.chat.iter().skip(self.chat_seen).cloned().map(WorldEvent::Chat));
        self.chat_seen = self.game.chat.len();
    }

    fn pick(&self, partial: f32) -> Option<Pick> {
        let (to, from) = (self.eye(), self.prev_pos);
        let eye: [f64; 3] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * partial as f64);
        let (yaw, pitch) = ((self.angles.yaw as f64).to_radians(), (self.angles.pitch as f64).to_radians());
        let direction = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
        let block = ray_blocks(&self.game.world, eye, direction, REACH);
        let limit = block.map_or(3.0, |(_, distance)| distance.min(3.0));
        let mob = self.game.mobs.iter().filter_map(|m| Some((m.id, ray_box(eye, direction, [m.x, m.y, m.z])?)));
        let mob = mob.filter(|m| m.1 < limit).min_by(|a, b| a.1.total_cmp(&b.1));
        mob.map(|(id, _)| Pick::Entity(id as i32)).or(block.map(|(pick, _)| pick))
    }

    fn held(&self) -> Option<(i32, i32)> {
        self.game.inventory.selected_stack().map(|s| (s.id as i32, s.count as i32))
    }

    fn swing(&mut self) {}

    fn attack(&mut self, _entity: i32) {
        self.game.attack_nearby_mob();
    }

    fn interact(&mut self, _entity: i32) {}

    fn use_on_block(&mut self, x: i32, y: i32, z: i32, face: i32) -> bool {
        let held = self.game.inventory.selected_stack();
        let (item_id, amount, damage) = held.map_or((-1, 0, 0), |s| (s.id as i16, s.count as i8, s.damage as i16));
        self.send(Packet::PlayerBlockPlacement { x, y: y as i8, z, direction: face as i8, item_id, amount, damage });
        if self.game.interact_block(x, y, z) {
            return true;
        }
        let Some(block) = held.filter(|s| s.id < 256) else { return false };
        let (dx, dy, dz) = face_offset(face);
        let (x, y, z) = (x + dx, y + dy, z + dz);
        if !self.game.place_block(x, y, z, block.id as u8) {
            return false;
        }
        self.take_from_hand();
        self.changed(x, y, z);
        let cue = crate::audio::blocks::breaking(block.id as u8, x, y, z);
        let [x, y, z] = cue.pos;
        self.events.push(WorldEvent::Sound { name: cue.name.into(), x, y, z, volume: cue.volume, pitch: cue.pitch });
        true
    }

    fn use_item(&mut self) -> bool {
        self.game.use_selected()
    }

    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.game.world.get_block(x, y, z).unwrap_or(0)
    }

    fn dig_speed(&self, x: i32, y: i32, z: i32) -> f32 {
        let id = self.block_id(x, y, z);
        if melon_core::blocks::def(id).hardness < 0.0 {
            return 0.0;
        }
        self.game.mine_progress_per_tick(id)
    }

    fn hit_block(&mut self, x: i32, y: i32, z: i32, face: i32) {
        self.send(Packet::PlayerDigging { status: 0, x, y: y as i8, z, face: face as i8 });
    }

    fn click_block(&mut self, _: i32, _: i32, _: i32) {}

    fn break_block(&mut self, x: i32, y: i32, z: i32, face: i32, dug: bool) {
        if dug {
            self.send(Packet::PlayerDigging { status: 2, x, y: y as i8, z, face: face as i8 });
        }
        let meta = self.game.world.get_block_meta(x, y, z).unwrap_or(0) as i32;
        if let Some(id) = self.game.break_block(x, y, z) {
            self.events.push(WorldEvent::Effect { id: 2001, x, y, z, data: id as i32 + meta * 256 });
            self.changed(x, y, z);
        }
    }

    fn select_slot(&mut self, slot: i32) {
        self.game.inventory.selected = slot.clamp(0, 8) as usize;
        self.send(Packet::HoldingChange { slot_id: slot as i16 });
    }

    fn scroll_slot(&mut self, amount: i32) {
        self.select_slot((self.game.inventory.selected as i32 - amount.signum()).rem_euclid(9));
    }

    fn pick_block(&mut self, x: i32, y: i32, z: i32) {
        let id = self.block_id(x, y, z) as u16;
        if let Some(slot) = self.game.inventory.slots.iter().take(9).position(|s| s.is_some_and(|s| s.id == id)) {
            self.select_slot(slot as i32);
        }
    }

    fn drop_item(&mut self) {
        let Some(stack) = self.game.inventory.selected_stack() else { return };
        self.take_from_hand();
        let id = self.game.item_entities.len() as u32 + 1000;
        let [x, y, z] = self.eye();
        let stack = ItemStack::new(stack.id, 1, stack.damage);
        self.game.item_entities.push(ItemEntity { id, x, y: y - 0.3, z, vx: 0.0, vy: 0.1, vz: 0.0, stack, age: 0 });
    }

    fn respawn(&mut self) {
        self.game.respawn();
        self.prev_pos = self.eye();
    }

    fn chat(&mut self, text: &str) {
        if self.is_remote() {
            self.send(Packet::Chat { message: text.into() });
        } else {
            self.game.send_chat(text);
        }
    }

    fn close(&mut self) {
        match &mut self.place {
            Place::Local { dir, .. } => {
                let saved = std::fs::create_dir_all(&*dir).map_err(|e| e.to_string());
                if let Err(e) = saved.and_then(|_| self.game.save_to(dir).map_err(|e| e.to_string())) {
                    eprintln!("could not save the world: {e}");
                }
            }
            Place::Remote(link) => {
                link.send(Packet::Disconnect { reason: "Quitting".into() });
                let _ = link.stream.shutdown(Shutdown::Both);
            }
        }
    }
}

fn face_offset(face: i32) -> (i32, i32, i32) {
    [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)][face.clamp(0, 5) as usize]
}

/// First solid cell on a ray, as full cubes, with its distance.
fn ray_blocks(world: &World, eye: [f64; 3], direction: [f64; 3], reach: f64) -> Option<(Pick, f64)> {
    let mut cell = eye.map(|v| v.floor() as i32);
    let step = direction.map(|d| if d < 0.0 { -1 } else { 1 });
    let mut next: [f64; 3] =
        std::array::from_fn(|i| ((cell[i] + (step[i] > 0) as i32) as f64 - eye[i]) / direction[i]).map(|t: f64| if t.is_nan() { f64::MAX } else { t.abs() });
    loop {
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
        let distance = next[axis];
        if distance > reach {
            return None;
        }
        cell[axis] += step[axis];
        next[axis] += (1.0 / direction[axis]).abs();
        let id = world.get_block(cell[0], cell[1], cell[2]).unwrap_or(0);
        if id != 0 && !(8..=11).contains(&id) {
            // Entering along +y hits the bottom face, and so on.
            let face = [[5, 4], [1, 0], [3, 2]][axis][(step[axis] > 0) as usize];
            return Some((Pick::Block { x: cell[0], y: cell[1], z: cell[2], face }, distance));
        }
    }
}

/// Distance to a box 0.6 wide and 1.8 high standing at `feet`.
fn ray_box(eye: [f64; 3], direction: [f64; 3], feet: [f64; 3]) -> Option<f64> {
    let low = [feet[0] - 0.3, feet[1], feet[2] - 0.3];
    let high = [feet[0] + 0.3, feet[1] + 1.8, feet[2] + 0.3];
    let (mut near, mut far) = (0.0f64, f64::MAX);
    for i in 0..3 {
        let (a, b) = ((low[i] - eye[i]) / direction[i], (high[i] - eye[i]) / direction[i]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_report_the_entered_face() {
        let mut world = World::new();
        world.set_block(0, 10, 0, 1, 0);
        let hit = |eye, dir| ray_blocks(&world, eye, dir, 4.0).map(|(p, _)| p);
        let face = |face| Some(Pick::Block { x: 0, y: 10, z: 0, face });
        assert_eq!(hit([0.5, 13.0, 0.5], [0.0, -1.0, 0.0]), face(1));
        assert_eq!(hit([0.5, 8.0, 0.5], [0.0, 1.0, 0.0]), face(0));
        assert_eq!(hit([3.0, 10.5, 0.5], [-1.0, 0.0, 0.0]), face(5));
        assert_eq!(hit([0.5, 10.5, -2.0], [0.0, 0.0, 1.0]), face(2));
        assert_eq!(hit([9.0, 10.5, 0.5], [-1.0, 0.0, 0.0]), None);
    }
}
