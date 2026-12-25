//! Headless client: login, the world and entities as the server reports them, windows, and everything that the
//! player does. It draws nothing and moves nobody.
//!
//! The application calls [`NetClient::tick`] once per game tick, after it moved its player. It owns the player's
//! body and passes it in; the server may put it somewhere else. Changes to the world that the player causes go
//! through [`NetClient::predict`], so that they vanish again when the server does not confirm them.
//!
//! Only servers in offline mode are supported. A server that asks for authentication is refused.

use super::adapter::ClientWorld;
use super::connection::{CloseReason, Connection};
use super::entity::EntityKind;
use super::region::{self, Region};
use super::window::{Slot, Window, WindowKind};
use super::wire::{MetaValue, Metadata, WireItem};
use crate::packets::{Packet, Side, PROTOCOL_VERSION};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Eyes above the feet of a standing player.
pub const EYE_HEIGHT: f64 = 1.62_f32 as f64;
/// Main inventory, then boots to helmet.
pub const INVENTORY_SIZE: usize = 40;
const HOTBAR: usize = 9;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Ticks that the server has to confirm a predicted block.
const PREDICTION_TICKS: u32 = 80;
/// Spawn point until the server names one.
const DEFAULT_SPAWN: (i32, i32, i32) = (8, 64, 8);
const KEEP_ALIVE_TICKS: u32 = 20;

/// The local player as the application moves it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub x: f64,
    pub feet: f64,
    /// Eye position. It differs from `feet` plus `height` while the player climbs a step.
    pub eyes: f64,
    /// Eyes above the feet, [`EYE_HEIGHT`] for a player who stands on his own.
    pub height: f64,
    pub z: f64,
    pub motion: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub sneaking: bool,
    /// The player had his turn in this tick. The game reports him within it, so someone new or dead is silent.
    pub ticked: bool,
}

impl Body {
    pub fn standing(x: f64, feet: f64, z: f64) -> Self {
        Self {
            x, feet, eyes: feet + EYE_HEIGHT, height: EYE_HEIGHT, z, motion: [0.0; 3], yaw: 0.0, pitch: 0.0, on_ground: false, sneaking: false,
            ticked: true,
        }
    }
}

/// What the server said about an entity since the last [`NetClient::take_news`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct News {
    /// Reported place, and where it looks unless the server left that out.
    pub place: Option<([f64; 3], Option<(f32, f32)>)>,
    pub motion: Option<[f64; 3]>,
    pub metadata: bool,
    pub equipment: bool,
}

/// An entity that the server told us about.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteEntity {
    pub id: i32,
    /// Counts the spawns. The server may use an ID again.
    pub serial: u32,
    news: News,
    pub kind: EntityKind,
    /// Where it came in, in 1/32 block.
    pub start: [i32; 3],
    /// Position in 1/32 block. Relative moves add to this one, never to `pos`.
    pub reported: [i32; 3],
    pub pos: [f64; 3],
    /// Values of the last tick, for drawing between ticks.
    pub last_pos: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub last_yaw: f32,
    pub last_pitch: f32,
    /// Last velocity from the server. The owner of the entity's physics uses it between reports.
    pub motion: [f64; 3],
    pub metadata: BTreeMap<u8, MetaValue>,
    /// Held item, then boots to helmet.
    pub equipment: [Option<WireItem>; 5],
    pub vehicle: Option<i32>,
    target: [f64; 3],
    target_yaw: f32,
    target_pitch: f32,
    steps: u32,
}

impl RemoteEntity {
    fn new(id: i32, kind: EntityKind, reported: [i32; 3], yaw: f32, pitch: f32) -> Self {
        let pos = reported.map(|v| v as f64 / 32.0);
        Self {
            id, serial: 0, news: News { equipment: true, ..News::default() }, kind, start: reported, reported, pos, last_pos: pos, yaw, pitch, last_yaw: yaw, last_pitch: pitch, motion: [0.0; 3],
            metadata: BTreeMap::new(), equipment: [None; 5], vehicle: None, target: pos, target_yaw: yaw,
            target_pitch: pitch, steps: 0,
        }
    }

    /// Start to glide to a reported place. Creatures take 3 ticks, minecarts 5 and boats 7. The rest jumps.
    fn glide(&mut self, target: [f64; 3], yaw: f32, pitch: f32) {
        (self.target, self.target_yaw, self.target_pitch) = (target, yaw, pitch);
        self.steps = match self.kind {
            EntityKind::Player { .. } | EntityKind::Mob(_) | EntityKind::FishingHook => 3,
            EntityKind::Minecart(_) => 5,
            EntityKind::Boat => 7,
            _ => {
                (self.pos, self.yaw, self.pitch) = (target, yaw % 360.0, pitch % 360.0);
                0
            }
        };
    }

    fn tick(&mut self) {
        (self.last_pos, self.last_yaw, self.last_pitch) = (self.pos, self.yaw, self.pitch);
        if self.steps == 0 {
            return;
        }
        let steps = self.steps as f64;
        for (pos, target) in self.pos.iter_mut().zip(self.target) {
            *pos += (target - *pos) / steps;
        }
        let turn = (self.target_yaw as f64 - self.yaw as f64 + 180.0).rem_euclid(360.0) - 180.0;
        self.yaw = (self.yaw as f64 + turn / steps) as f32 % 360.0;
        self.pitch = (self.pitch as f64 + (self.target_pitch as f64 - self.pitch as f64) / steps) as f32 % 360.0;
        self.steps -= 1;
    }

    /// One of the state bits: 0 burning, 1 sneaking, 2 riding.
    pub fn flag(&self, bit: u8) -> bool {
        matches!(self.metadata.get(&0), Some(MetaValue::Byte(b)) if b >> bit & 1 == 1)
    }

    fn learn(&mut self, metadata: Metadata) {
        self.news.metadata = true;
        self.metadata.extend(metadata);
    }
}

/// News for the application, in the order in which it arrived.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// Login went through. The world was reset for the dimension.
    Joined { seed: i64, dimension: i8 },
    /// The server put the player somewhere. The first one ends the loading screen.
    Placed { first: bool },
    /// A new body: after death, or in another dimension when `world_changed`.
    Respawned { dimension: i8, world_changed: bool },
    Chat(String),
    /// Health went from `before` to `now`. The first report after a respawn has no `before`.
    Health { before: Option<i32>, now: i32 },
    WindowOpened { kind: WindowKind, title: String },
    /// The server closed the window.
    WindowClosed,
    /// The player got onto an entity or off it. After getting off, the body belongs on top of the old vehicle.
    Riding { vehicle: Option<i32> },
    /// The player lies down on this block.
    Sleeping { bed: (i32, i32, i32) },
    /// The bed is blocked or gone.
    BedMissing,
    Rain(bool),
    Sign { at: (i32, i32, i32), lines: [String; 4] },
    /// Watched values of the player himself, such as whether he burns.
    Learned(Metadata),
    /// The server moves the player like any other entity, step by step. Without a look he keeps his own.
    Pulled { to: [f64; 3], look: Option<(f32, f32)> },
    /// Someone picked up an entity, which is gone now. It may have come in the same tick.
    Collected { item: Box<RemoteEntity>, by: i32 },
    /// Something that is only seen or heard: animations, status, sounds, block actions, explosions, lightning, map
    /// data and statistics. The state here is already up to date.
    Effect(Packet),
    /// The end. `reason` is the server's text or a language key of the game.
    Disconnected { reason: String, kicked: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Waiting for the answer to the handshake or the login.
    Login,
    /// Logged in, no position yet.
    Loading,
    Playing,
    Over,
}

struct Prediction {
    at: (i32, i32, i32),
    ticks_left: u32,
    /// What to put back.
    before: (u8, u8),
}

#[derive(Debug, Clone)]
struct OpenWindow {
    id: i8,
    kind: WindowKind,
    /// Slots in front of the inventory.
    own: Vec<Slot>,
    progress: [i16; 3],
    next_action: i16,
}

impl OpenWindow {
    fn new(id: i8, kind: WindowKind) -> Self {
        Self { id, kind, own: vec![None; kind.own_slots()], progress: [0; 3], next_action: 0 }
    }
}

/// What the server knows about our position.
struct Sent {
    pos: [f64; 4],
    look: [f32; 2],
    sneaking: bool,
    slot: usize,
}

pub struct NetClient {
    conn: Connection,
    name: String,
    stage: Stage,
    events: Vec<ClientEvent>,
    pub entity_id: i32,
    pub dimension: i8,
    pub time: i64,
    pub spawn: (i32, i32, i32),
    pub raining: bool,
    pub health: Option<i32>,
    /// Entity that the player rides.
    pub vehicle: Option<i32>,
    /// Where the server has the player, for moves that count from there. In 1/32 blocks.
    reported: [i32; 3],
    entities: HashMap<i32, RemoteEntity>,
    spawned: u32,
    /// Hotbar slots whose stack the server made larger.
    grown: Vec<usize>,
    inventory: [Slot; INVENTORY_SIZE],
    cursor: Slot,
    held: usize,
    own_window: OpenWindow,
    open: Option<OpenWindow>,
    /// The inventory's screen is open, whatever window is in front.
    shows_own: bool,
    predictions: Vec<Prediction>,
    sent: Sent,
    waiting: u32,
}

impl NetClient {
    /// Open the connection and introduce the player.
    pub fn connect(address: impl ToSocketAddrs, name: &str) -> io::Result<Self> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, "unknown host");
        for address in address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                Ok(stream) => return Self::start(stream, name),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Same on a stream that is connected already.
    pub fn start(stream: TcpStream, name: &str) -> io::Result<Self> {
        let mut conn = Connection::new(stream, Side::Client)?;
        conn.send(Packet::Handshake { username_or_hash: name.to_owned() });
        conn.pump();
        Ok(Self {
            conn,
            name: name.to_owned(),
            stage: Stage::Login,
            events: Vec::new(),
            entity_id: 0,
            dimension: 0,
            time: 0,
            spawn: DEFAULT_SPAWN,
            raining: false,
            health: None,
            vehicle: None,
            reported: [0; 3],
            entities: HashMap::new(),
            spawned: 0,
            grown: Vec::new(),
            inventory: [None; INVENTORY_SIZE],
            cursor: None,
            held: 0,
            own_window: OpenWindow::new(0, WindowKind::Player),
            open: None,
            shows_own: false,
            predictions: Vec::new(),
            sent: Sent { pos: [0.0; 4], look: [0.0; 2], sneaking: false, slot: 0 },
            waiting: 0,
        })
    }

    /// The player has a place in the world and may act.
    pub fn is_playing(&self) -> bool {
        self.stage == Stage::Playing
    }

    pub fn is_over(&self) -> bool {
        self.stage == Stage::Over
    }

    pub fn entities(&self) -> impl Iterator<Item = &RemoteEntity> {
        self.entities.values()
    }

    pub fn entity(&self, id: i32) -> Option<&RemoteEntity> {
        self.entities.get(&id)
    }

    /// For an application that keeps its own copy of the entities.
    pub fn take_news(&mut self, id: i32) -> Option<News> {
        self.entities.get_mut(&id).map(|e| std::mem::take(&mut e.news))
    }

    /// Hotbar slots whose stack grew since the last call. They pop for a moment.
    pub fn take_grown(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.grown)
    }

    /// Hotbar, the other 27 slots, then boots to helmet.
    pub fn inventory(&self) -> &[Slot; INVENTORY_SIZE] {
        &self.inventory
    }

    pub fn held_slot(&self) -> usize {
        self.held
    }

    pub fn held_item(&self) -> Slot {
        self.inventory[self.held]
    }

    /// Predict a change of the held item, such as wear or a placed block. The server's next report overrules it.
    pub fn set_held_item(&mut self, item: Slot) {
        self.inventory[self.held] = item.filter(|i| i.count > 0);
    }

    /// The window that the screen shows: the open container, or else the player's own.
    pub fn window(&self) -> Window {
        if self.shows_own { self.assemble(&self.own_window) } else { self.in_front() }
    }

    fn in_front(&self) -> Window {
        self.assemble(self.open.as_ref().unwrap_or(&self.own_window))
    }

    /// The player opened the inventory's screen. A portal closes the screen of a container without a word about its
    /// window, which then stays in front: it takes the clicks, and the server hears that they went to the inventory.
    /// This is a mistake of the game, and it lasts until the inventory is closed.
    pub fn open_inventory(&mut self) {
        self.shows_own = true;
    }

    pub fn has_open_window(&self) -> bool {
        self.open.is_some()
    }

    /// Furnace bars: cook time, burn time left, burn time of the fuel.
    pub fn progress(&self) -> [i16; 3] {
        self.open.as_ref().map_or([0; 3], |w| w.progress)
    }

    // One tick

    /// Report the player's step, then take in what the server sent.
    pub fn tick(&mut self, world: &mut impl ClientWorld, body: &mut Body) -> Vec<ClientEvent> {
        if matches!(self.stage, Stage::Loading | Stage::Playing) {
            if body.ticked {
                self.report_body(body);
            }
            self.entities.values_mut().for_each(RemoteEntity::tick);
            self.time = self.time.wrapping_add(1);
        }
        let events = self.exchange(world, body);
        self.expire_predictions(world);
        events
    }

    /// The player has no place in the world yet, so the game shows a screen that waits for one.
    pub fn is_waiting(&self) -> bool {
        matches!(self.stage, Stage::Login | Stage::Loading)
    }

    /// Is there a world, whether or not the player has a place in it?
    pub fn has_world(&self) -> bool {
        matches!(self.stage, Stage::Loading | Stage::Playing)
    }

    /// What the waiting screen does in each tick, before the world has its [`NetClient::tick`]: it shows the server
    /// that somebody is there, and it takes in what came. So two rounds of packets fit into one tick, and a silent
    /// server is given up in half the time.
    pub fn wait(&mut self, world: &mut impl ClientWorld, body: &mut Body) -> Vec<ClientEvent> {
        if self.stage == Stage::Loading {
            self.waiting += 1;
            if self.waiting % KEEP_ALIVE_TICKS == 0 {
                self.conn.send(Packet::KeepAlive {});
            }
        }
        self.exchange(world, body)
    }

    /// Send what is due and take in one round of packets.
    fn exchange(&mut self, world: &mut impl ClientWorld, body: &mut Body) -> Vec<ClientEvent> {
        self.conn.pump();
        for packet in self.conn.tick() {
            if self.stage == Stage::Over {
                break;
            }
            self.receive(packet, world, body);
        }
        self.conn.pump();
        if self.conn.is_over() && self.stage != Stage::Over {
            let reason = self.conn.closed().map_or(String::new(), ToString::to_string);
            self.end(reason, false);
        }
        std::mem::take(&mut self.events)
    }

    /// Say goodbye and close.
    pub fn disconnect(&mut self) {
        if self.stage != Stage::Over {
            self.conn.finish(Packet::Disconnect { reason: "Quitting".into() });
            self.conn.linger();
            self.stage = Stage::Over;
        }
    }

    fn end(&mut self, reason: String, kicked: bool) {
        self.stage = Stage::Over;
        self.conn.close(CloseReason::Closed);
        self.events.push(ClientEvent::Disconnected { reason, kicked });
    }

    /// Tell the server about a new hotbar slot. The game does this at the start of each tick, before the player's
    /// input, and before most actions.
    pub fn sync_slot(&mut self) {
        if self.sent.slot != self.held {
            self.sent.slot = self.held;
            self.conn.send(Packet::HoldingChange { slot_id: self.held as i16 });
        }
    }

    fn report_body(&mut self, b: &Body) {
        if b.sneaking != self.sent.sneaking {
            self.sent.sneaking = b.sneaking;
            let action = if b.sneaking { 1 } else { 2 };
            self.conn.send(Packet::EntityAction { entity_id: self.entity_id, action });
        }
        let pos = [b.x, b.feet, b.eyes, b.z];
        let look = [b.yaw, b.pitch];
        let (moved, turned) = (pos != self.sent.pos, look != self.sent.look);
        let on_ground = b.on_ground;
        let packet = if self.vehicle.is_some() {
            // The rider only reports the push along x and z. The game mixes up the two forms as well: the one with the
            // look goes out while the look stays the same.
            let [x, _, z] = b.motion;
            if turned {
                Packet::PlayerPosition { x, y: -999.0, stance: -999.0, z, on_ground }
            } else {
                Packet::PlayerPositionLook { x, y: -999.0, stance: -999.0, z, yaw: b.yaw, pitch: b.pitch, on_ground }
            }
        } else {
            let [x, y, stance, z] = pos;
            match (moved, turned) {
                (true, true) => Packet::PlayerPositionLook { x, y, stance, z, yaw: b.yaw, pitch: b.pitch, on_ground },
                (true, false) => Packet::PlayerPosition { x, y, stance, z, on_ground },
                (false, true) => Packet::PlayerLook { yaw: b.yaw, pitch: b.pitch, on_ground },
                (false, false) => Packet::PlayerOnGround { on_ground },
            }
        };
        if moved && self.vehicle.is_none() {
            self.sent.pos = pos;
        }
        self.sent.look = look;
        self.conn.send(packet);
    }

    // World changes made by the player

    /// Change a block right away. It reverts after 80 ticks unless the server reports the block.
    pub fn predict(&mut self, world: &mut impl ClientWorld, at: (i32, i32, i32), block: u8, meta: u8) {
        let before = world.block(at.0, at.1, at.2);
        if before != (block, meta) {
            world.set_block(at.0, at.1, at.2, block, meta);
            self.predictions.push(Prediction { at, ticks_left: PREDICTION_TICKS, before });
        }
    }

    fn await_guesses(&mut self, world: &mut impl ClientWorld) {
        for (at, before) in world.take_guesses() {
            self.await_block(at, before);
        }
    }

    /// The server's word on a box of blocks ends the predictions in it. Both corners belong to the box.
    fn confirm(&mut self, low: (i32, i32, i32), high: (i32, i32, i32)) {
        let within = |v: i32, a: i32, b: i32| (a..=b).contains(&v);
        self.predictions.retain(|p| {
            !(within(p.at.0, low.0, high.0) && within(p.at.1, low.1, high.1) && within(p.at.2, low.2, high.2))
        });
    }

    /// What a block changes when it turns back is a guess again, and that one counts from this tick on.
    fn expire_predictions(&mut self, world: &mut impl ClientWorld) {
        let mut i = 0;
        while let Some(p) = self.predictions.get_mut(i) {
            p.ticks_left -= 1;
            if p.ticks_left > 0 {
                i += 1;
                continue;
            }
            let Prediction { at, before, .. } = self.predictions.remove(i);
            world.set_block(at.0, at.1, at.2, before.0, before.1);
            self.await_guesses(world);
        }
    }

    // Actions

    fn act(&mut self, packet: Packet) {
        if self.stage == Stage::Playing {
            self.conn.send(packet);
        }
    }

    /// For actions with the held item: the server has to know the slot first. The start of digging is no such action
    /// in the game either; a new slot reaches the server on the next tick then.
    fn act_with_item(&mut self, packet: Packet) {
        if self.stage == Stage::Playing {
            self.sync_slot();
            self.conn.send(packet);
        }
    }

    pub fn select_slot(&mut self, slot: usize) {
        self.held = slot.min(HOTBAR - 1);
    }

    /// A line of chat or a command that starts with a slash. The protocol cuts off at 100 units, like the chat screen.
    pub fn chat(&mut self, text: &str) {
        let message = super::wire::text_from_units(super::wire::units(text).take(100));
        self.act(Packet::Chat { message });
    }

    pub fn swing_arm(&mut self) {
        self.act(Packet::Animation { entity_id: self.entity_id, animation: 1 });
    }

    // The three below serve an application that digs and uses items on its own world ([`crate::digging`]).

    /// The inventory for local predictions. The server's next report overrules them.
    pub fn inventory_mut(&mut self) -> &mut [Slot; INVENTORY_SIZE] {
        &mut self.inventory
    }

    /// The application changed this block itself. Restore `before` unless the server confirms the change in time.
    pub fn await_block(&mut self, at: (i32, i32, i32), before: (u8, u8)) {
        self.predictions.push(Prediction { at, ticks_left: PREDICTION_TICKS, before });
    }

    /// Report digging: 0 when it starts, 2 when the block broke.
    pub fn dig_packet(&mut self, status: u8, (x, y, z): (i32, i32, i32), face: u8) {
        self.act(Packet::PlayerDigging { status, x, y: y as u8, z, face });
    }

    /// Use the held item on a block, or activate the block. The caller predicts the outcome.
    pub fn use_on_block(&mut self, (x, y, z): (i32, i32, i32), face: u8) {
        self.act_with_item(Packet::PlayerBlockPlacement { x, y: y as u8, z, direction: face, item: self.held_item() });
    }

    /// Use the held item in the air: eat, throw, draw a bow.
    pub fn use_item(&mut self) {
        let item = self.held_item();
        self.act_with_item(Packet::PlayerBlockPlacement { x: -1, y: 255, z: -1, direction: 255, item });
    }

    /// Throw one of the held item. The server reports the rest of the stack.
    pub fn drop_item(&mut self) {
        self.act(Packet::PlayerDigging { status: 4, x: 0, y: 0, z: 0, face: 0 });
    }

    pub fn attack(&mut self, target_id: i32) {
        self.act_with_item(Packet::UseEntity { user_id: self.entity_id, target_id, attack: 1 });
    }

    /// Right click on an entity.
    pub fn interact(&mut self, target_id: i32) {
        self.act_with_item(Packet::UseEntity { user_id: self.entity_id, target_id, attack: 0 });
    }

    pub fn leave_bed(&mut self) {
        self.act(Packet::EntityAction { entity_id: self.entity_id, action: 3 });
    }

    /// Ask for a new life after death.
    pub fn respawn(&mut self) {
        self.act(Packet::Respawn { dimension: self.dimension });
    }

    pub fn write_sign(&mut self, (x, y, z): (i32, i32, i32), lines: [String; 4]) {
        self.act(Packet::UpdateSign { x, y: y as i16, z, lines });
    }

    // Windows

    fn assemble(&self, open: &OpenWindow) -> Window {
        let mut window = Window::new(open.kind);
        window.cursor = self.cursor;
        window.slots[..open.own.len()].copy_from_slice(&open.own);
        for slot in open.own.len()..open.kind.len() {
            window.slots[slot] = open.kind.inventory_index(slot).and_then(|i| self.inventory[i]);
        }
        if open.kind == WindowKind::Player {
            // Window order is helmet first.
            (0..4).for_each(|i| window.slots[5 + i] = self.inventory[39 - i]);
        }
        window
    }

    fn front(&mut self) -> &mut OpenWindow {
        self.open.as_mut().unwrap_or(&mut self.own_window)
    }

    fn store(&mut self, window: &Window) {
        for slot in 0..window.kind.len() {
            self.store_slot(window.kind, slot, window.slots[slot]);
        }
        self.cursor = window.cursor;
        let own = window.kind.own_slots();
        self.front().own.copy_from_slice(&window.slots[..own]);
    }

    /// Write through to the inventory when the slot belongs to it.
    fn store_slot(&mut self, kind: WindowKind, slot: usize, item: Slot) {
        if let Some(i) = kind.inventory_index(slot) {
            self.inventory[i] = item;
        } else if kind == WindowKind::Player && (5..9).contains(&slot) {
            self.inventory[44 - slot] = item;
        }
    }

    /// Click into the window in front. The result shows at once, and the server checks it.
    /// Returns how many stacks this threw out of the window. `new_map` numbers a map that the click makes.
    pub fn click(&mut self, slot: i16, button: i8, shift: bool, new_map: impl FnMut() -> i16) -> usize {
        if self.stage != Stage::Playing {
            return 0;
        }
        let mut window = self.in_front();
        let shows_own = self.shows_own;
        let front = self.front();
        front.next_action = front.next_action.wrapping_add(1);
        let (window_id, action) = (if shows_own { 0 } else { front.id }, front.next_action);
        let item = window.click(slot, button, shift, new_map);
        self.store(&window);
        self.conn.send(Packet::WindowClick { window_id, slot, button, action, shift, item });
        window.dropped.len()
    }

    /// Close the window in front. The cursor and the crafting grid fall out on the server, which then reports the
    /// empty grid of the own window. Until then the grid keeps its content here, as in the game.
    pub fn close_window(&mut self) {
        self.cursor = None;
        let window_id = self.front().id;
        self.open = None;
        self.shows_own = false;
        self.act(Packet::CloseWindow { window_id });
    }

    /// Take over slots from the server. `None` for the window when it is not one that we show.
    fn window_by_id(&mut self, id: i8) -> Option<&mut OpenWindow> {
        if id == 0 { Some(&mut self.own_window) } else { self.open.as_mut().filter(|w| w.id == id) }
    }

    fn receive_slots(&mut self, id: i8, first: usize, items: &[Slot]) {
        let Some(open) = self.window_by_id(id) else { return };
        let mut open = open.clone();
        for (slot, item) in (first..open.kind.len()).zip(items) {
            if let Some(own) = open.own.get_mut(slot) {
                *own = open.kind.kept(*item);
            }
            self.store_slot(open.kind, slot, *item);
        }
        if open.kind.grid().any(|cell| cell >= first && cell < first + items.len()) {
            let mut window = self.assemble(&open);
            window.update_result();
            open.own[0] = window.slots[0];
        }
        if let Some(target) = self.window_by_id(id) {
            *target = open;
        }
    }

    // Packets from the server

    fn receive(&mut self, packet: Packet, world: &mut impl ClientWorld, body: &mut Body) {
        if self.stage == Stage::Login {
            return self.receive_login(packet, world);
        }
        match packet {
            Packet::Disconnect { reason } => self.end(reason, true),
            Packet::Chat { message } => self.events.push(ClientEvent::Chat(message)),
            Packet::TimeUpdate { time } => self.time = time,
            Packet::SpawnPosition { x, y, z } => self.spawn = (x, y, z),
            Packet::UpdateHealth { health } => {
                let now = health as i32;
                let before = self.health.replace(now);
                self.events.push(ClientEvent::Health { before, now });
            }
            Packet::Respawn { dimension } => self.reborn(dimension, world),
            Packet::Login { protocol_version, map_seed, dimension, .. } => self.log_in(protocol_version, map_seed, dimension, world),
            Packet::PlayerOnGround { .. } | Packet::PlayerPosition { .. } | Packet::PlayerLook { .. }
            | Packet::PlayerPositionLook { .. } => self.receive_place(packet, body),
            // The game knows no other kind than 0.
            Packet::UseBed { in_bed: 1.. | ..=-1, .. } => {}
            Packet::UseBed { entity_id, x, y, z, .. } => {
                if entity_id == self.entity_id {
                    self.events.push(ClientEvent::Sleeping { bed: (x, y as i32, z) });
                } else {
                    self.events.push(ClientEvent::Effect(packet));
                }
            }
            Packet::GameState { reason } => match reason {
                0 => self.events.push(ClientEvent::BedMissing),
                1 | 2 => {
                    self.raining = reason == 1;
                    self.events.push(ClientEvent::Rain(self.raining));
                }
                _ => {}
            },
            Packet::PreChunk { .. } | Packet::MapChunk { .. } | Packet::MultiBlockChange { .. }
            | Packet::BlockChange { .. } | Packet::Explosion { .. } => self.receive_blocks(packet, world),
            Packet::OpenWindow { .. } | Packet::CloseWindow { .. } | Packet::SetSlot { .. } | Packet::WindowItems { .. }
            | Packet::WindowProgress { .. } | Packet::Transaction { .. } => self.receive_window(packet),
            Packet::BlockAction { x, y, z, a, b } => {
                // Blocks that come later in the same tick must find the piston at work.
                world.act_on_block((x, y as i32, z), a, b);
                self.await_guesses(world);
                self.events.push(ClientEvent::Effect(packet));
            }
            Packet::UpdateSign { x, y, z, lines } => {
                self.events.push(ClientEvent::Sign { at: (x, y as i32, z), lines });
            }
            Packet::Animation { .. } | Packet::SoundEffect { .. } | Packet::Lightning { .. }
            | Packet::MapData { .. } | Packet::Statistic { .. } => self.events.push(ClientEvent::Effect(packet)),
            _ => self.receive_entity(packet, body),
        }
    }

    fn receive_login(&mut self, packet: Packet, world: &mut impl ClientWorld) {
        match packet {
            Packet::Handshake { username_or_hash } if username_or_hash == "-" => {
                self.conn.send(Packet::Login {
                    protocol_version: PROTOCOL_VERSION, username: self.name.clone(), map_seed: 0, dimension: 0,
                });
            }
            Packet::Handshake { .. } => {
                self.end("The server asks for authentication, which this client does not support".into(), false);
            }
            Packet::Login { protocol_version, map_seed, dimension, .. } => {
                self.log_in(protocol_version, map_seed, dimension, world);
            }
            Packet::Disconnect { reason } => self.end(reason, true),
            _ => {}
        }
    }

    /// The server lets the player in, or puts him into another world with another number while he plays. Then he keeps
    /// what he has.
    fn log_in(&mut self, entity_id: i32, seed: i64, dimension: i8, world: &mut impl ClientWorld) {
        self.entity_id = entity_id;
        self.vehicle = None;
        self.sent.slot = 0;
        self.enter_world(dimension, world);
        self.events.push(ClientEvent::Joined { seed, dimension });
    }

    fn enter_world(&mut self, dimension: i8, world: &mut impl ClientWorld) {
        self.dimension = dimension;
        self.stage = Stage::Loading;
        self.waiting = 0;
        self.entities.clear();
        self.predictions.clear();
        self.raining = false;
        self.time = 0;
        self.spawn = DEFAULT_SPAWN;
        world.reset(dimension);
    }

    /// The game gives the player a new body on every respawn: empty inventory, fresh windows.
    fn reborn(&mut self, dimension: i8, world: &mut impl ClientWorld) {
        let world_changed = dimension != self.dimension;
        if world_changed {
            self.enter_world(dimension, world);
        }
        // The game forgets the spawn point on every respawn.
        self.spawn = DEFAULT_SPAWN;
        self.inventory = [None; INVENTORY_SIZE];
        self.cursor = None;
        self.held = 0;
        self.own_window = OpenWindow::new(0, WindowKind::Player);
        self.open = None;
        self.shows_own = false;
        self.health = None;
        self.vehicle = None;
        self.reported = [0; 3];
        self.sent.pos = [0.0; 4];
        self.sent.look = [0.0; 2];
        self.sent.sneaking = false;
        self.events.push(ClientEvent::Respawned { dimension, world_changed });
    }

    /// Obey a correction and confirm it with the place where the player stands now.
    fn receive_place(&mut self, packet: Packet, b: &mut Body) {
        match packet {
            // `y` holds the eyes in this direction.
            Packet::PlayerPosition { x, y, z, .. } => (b.x, b.eyes, b.z) = (x, y, z),
            Packet::PlayerPositionLook { x, y, z, yaw, pitch, .. } => {
                (b.x, b.eyes, b.z, b.yaw, b.pitch) = (x, y, z, yaw, pitch);
            }
            Packet::PlayerLook { yaw, pitch, .. } => (b.yaw, b.pitch) = (yaw, pitch),
            _ => {}
        }
        b.feet = b.eyes - b.height;
        b.motion = [0.0; 3];
        let (x, y, stance, z, yaw, pitch) = (b.x, b.feet, b.eyes, b.z, b.yaw, b.pitch);
        self.conn.send(match packet {
            Packet::PlayerPositionLook { on_ground, .. } => {
                Packet::PlayerPositionLook { x, y, stance, z, yaw, pitch, on_ground }
            }
            Packet::PlayerPosition { on_ground, .. } => Packet::PlayerPosition { x, y, stance, z, on_ground },
            other => other,
        });
        let first = self.stage == Stage::Loading;
        self.stage = Stage::Playing;
        self.events.push(ClientEvent::Placed { first });
    }

    fn receive_blocks(&mut self, packet: Packet, world: &mut impl ClientWorld) {
        match packet {
            Packet::PreChunk { chunk_x, chunk_z, load } => world.prepare_chunk(chunk_x, chunk_z, load),
            Packet::MapChunk { x, y, z, x_size_minus1, y_size_minus1, z_size_minus1, compressed_data } => {
                let [sx, sy, sz] = [x_size_minus1, y_size_minus1, z_size_minus1].map(|v| v as i32 + 1);
                let region = Region { x, y: y as i32, z, size_x: sx, size_y: sy, size_z: sz };
                self.confirm((x, y as i32, z), (x.wrapping_add(sx - 1), y as i32 + sy - 1, z.wrapping_add(sz - 1)));
                match region::decompress(&compressed_data, region.raw_len()) {
                    Ok(raw) => world.apply_region(&region, &raw),
                    Err(e) => self.end(format!("disconnect.genericReason: {e}"), false),
                }
            }
            Packet::MultiBlockChange { chunk_x, chunk_z, records } => {
                for r in records {
                    let (x, y, z) = r.position();
                    let at = (chunk_x.wrapping_mul(16).wrapping_add(x), y, chunk_z.wrapping_mul(16).wrapping_add(z));
                    // The other way round than for a single block, so what the block makes of itself stays for good.
                    world.set_block(at.0, at.1, at.2, r.block, r.meta);
                    self.await_guesses(world);
                    self.confirm(at, at);
                }
            }
            Packet::BlockChange { x, y, z, block_type, block_metadata } => {
                let at = (x, y as i32, z);
                self.confirm(at, at);
                world.set_block(x, y as i32, z, block_type, block_metadata);
                self.await_guesses(world);
            }
            Packet::Explosion { x, y, z, ref destroyed, .. } => {
                // The blocks count as predicted: the server confirms them one by one.
                if world.explode(&packet) {
                    self.await_guesses(world);
                } else {
                    let center = [x, y, z].map(|v| v as i32);
                    for &(dx, dy, dz) in destroyed {
                        let at = (center[0].wrapping_add(dx as i32), center[1].wrapping_add(dy as i32), center[2].wrapping_add(dz as i32));
                        self.predict(world, at, 0, 0);
                    }
                }
                self.events.push(ClientEvent::Effect(packet));
            }
            _ => {}
        }
    }

    fn receive_window(&mut self, packet: Packet) {
        match packet {
            Packet::OpenWindow { window_id, kind, title, slots } => {
                if let Some(kind) = WindowKind::from_wire(kind, slots) {
                    self.open = Some(OpenWindow::new(window_id, kind));
                    self.shows_own = false;
                    self.events.push(ClientEvent::WindowOpened { kind, title });
                }
            }
            Packet::CloseWindow { .. } => {
                // The game answers this one like a close of its own.
                self.close_window();
                self.events.push(ClientEvent::WindowClosed);
            }
            Packet::SetSlot { window_id: -1, item, .. } => self.cursor = item,
            Packet::SetSlot { window_id, slot, item } => {
                // Changes of the own window outside the hotbar only count while no other window covers it.
                let hidden = window_id == 0 && self.open.is_some() && !(36..45).contains(&slot);
                if let (false, Ok(slot)) = (hidden, usize::try_from(slot)) {
                    if let (0, 36..=44, Some(new)) = (window_id, slot, item) {
                        if self.inventory[slot - 36].is_none_or(|old| old.count < new.count) {
                            self.grown.push(slot - 36);
                        }
                    }
                    self.receive_slots(window_id, slot, &[item]);
                }
            }
            Packet::WindowItems { window_id, items } => self.receive_slots(window_id, 0, &items),
            Packet::WindowProgress { window_id, bar, value } => {
                if let (Some(w), 0..=2) = (self.open.as_mut().filter(|w| w.id == window_id), bar) {
                    w.progress[bar as usize] = value;
                }
            }
            Packet::Transaction { window_id, action, accepted } => {
                if !accepted && self.window_by_id(window_id).is_some() {
                    self.conn.send(Packet::Transaction { window_id, action, accepted: true });
                }
            }
            _ => {}
        }
    }

    fn set_vehicle(&mut self, rider: i32, vehicle: Option<i32>) {
        if rider == self.entity_id {
            if self.vehicle != vehicle {
                self.vehicle = vehicle;
                self.events.push(ClientEvent::Riding { vehicle });
            }
        } else if let Some(e) = self.entities.get_mut(&rider) {
            e.vehicle = vehicle;
        }
    }

    fn riders(&self, vehicle: i32) -> Vec<i32> {
        let own = (self.vehicle == Some(vehicle)).then_some(self.entity_id);
        own.into_iter().chain(self.entities.values().filter(|e| e.vehicle == Some(vehicle)).map(|e| e.id)).collect()
    }

    /// A vehicle carries one rider. To attach a rider to its own vehicle again means to get off.
    fn attach(&mut self, rider: i32, vehicle: Option<i32>) {
        if rider != self.entity_id && !self.entities.contains_key(&rider) {
            return;
        }
        let riders = vehicle.map_or(Vec::new(), |v| self.riders(v));
        let again = riders.contains(&rider);
        riders.into_iter().for_each(|r| self.set_vehicle(r, None));
        self.set_vehicle(rider, vehicle.filter(|_| !again));
    }

    fn forget(&mut self, id: i32) {
        if self.entities.remove(&id).is_some() {
            self.riders(id).into_iter().for_each(|r| self.set_vehicle(r, None));
        }
    }

    fn receive_entity(&mut self, packet: Packet, body: &mut Body) {
        const UNIT: f64 = 1.0 / 32.0;
        let degrees = |v: i8| (v as i32 * 360) as f32 / 256.0;
        if let Some(mut entity) = spawned(&packet) {
            if entity.id == self.entity_id {
                // In the game it stands there until it is removed, for everything else about this number goes to the player.
                return;
            }
            self.spawned += 1;
            entity.serial = self.spawned;
            if matches!(packet, Packet::SpawnObject { .. }) && entity.motion != [0.0; 3] {
                entity.news.motion = Some(entity.motion);
            }
            self.entities.insert(entity.id, entity);
            return;
        }
        let own = self.entity_id;
        match packet {
            Packet::EntityVelocity { entity_id, vx, vy, vz } => {
                let motion = [vx, vy, vz].map(|v| v as f64 / 8000.0);
                if entity_id == own {
                    body.motion = motion;
                } else if let Some(e) = self.entities.get_mut(&entity_id) {
                    e.motion = motion;
                    e.news.motion = Some(motion);
                }
            }
            Packet::DestroyEntity { entity_id } => self.forget(entity_id),
            Packet::Entity { entity_id } | Packet::EntityMove { entity_id, .. } | Packet::EntityLook { entity_id, .. } | Packet::EntityMoveLook { entity_id, .. } => {
                let (step, look) = match packet {
                    Packet::EntityMove { dx, dy, dz, .. } => ([dx, dy, dz], None),
                    Packet::EntityMoveLook { dx, dy, dz, yaw, pitch, .. } => ([dx, dy, dz], Some((yaw, pitch))),
                    Packet::EntityLook { yaw, pitch, .. } => ([0; 3], Some((yaw, pitch))),
                    _ => ([0; 3], None),
                };
                if entity_id == own {
                    (0..3).for_each(|i| self.reported[i] = self.reported[i].wrapping_add(step[i] as i32));
                    let to = self.reported.map(|v| v as f64 * UNIT);
                    return self.events.push(ClientEvent::Pulled { to, look: look.map(|(y, p)| (degrees(y), degrees(p))) });
                }
                let Some(e) = self.entities.get_mut(&entity_id) else { return };
                (0..3).for_each(|i| e.reported[i] = e.reported[i].wrapping_add(step[i] as i32));
                // Without a look, a turn that is under way stops where it is.
                let look = look.map(|(y, p)| (degrees(y), degrees(p)));
                let (yaw, pitch) = look.unwrap_or((e.yaw, e.pitch));
                let place = e.reported.map(|v| v as f64 * UNIT);
                e.news.place = Some((place, look));
                e.glide(place, yaw, pitch);
            }
            Packet::EntityTeleport { entity_id, x, y, z, yaw, pitch } if entity_id == own => {
                self.reported = [x, y, z];
                let [x, y, z] = self.reported.map(|v| v as f64 * UNIT);
                self.events.push(ClientEvent::Pulled { to: [x, y + 1.0 / 64.0, z], look: Some((degrees(yaw), degrees(pitch))) });
            }
            Packet::EntityTeleport { entity_id, x, y, z, yaw, pitch } => {
                let Some(e) = self.entities.get_mut(&entity_id) else { return };
                e.reported = [x, y, z];
                let [x, y, z] = e.reported.map(|v| v as f64 * UNIT);
                let (place, yaw, pitch) = ([x, y + 1.0 / 64.0, z], degrees(yaw), degrees(pitch));
                e.news.place = Some((place, Some((yaw, pitch))));
                e.glide(place, yaw, pitch);
            }
            Packet::EntityMetadata { entity_id, metadata } => {
                if entity_id == own {
                    self.events.push(ClientEvent::Learned(metadata));
                } else if let Some(e) = self.entities.get_mut(&entity_id) {
                    e.learn(metadata);
                }
            }
            Packet::EntityEquipment { entity_id, slot, item_id, damage } => {
                if let (Some(e), 0..=4) = (self.entities.get_mut(&entity_id), slot) {
                    e.news.equipment = true;
                    e.equipment[slot as usize] = (item_id >= 0).then(|| WireItem::new(item_id, 1, damage));
                }
            }
            Packet::AttachEntity { entity_id, vehicle_id } => {
                let known = vehicle_id == own || self.entities.contains_key(&vehicle_id);
                self.attach(entity_id, known.then_some(vehicle_id));
            }
            Packet::CollectItem { item_entity_id, collector_id } => {
                if let Some(item) = self.entities.get(&item_entity_id) {
                    self.events.push(ClientEvent::Collected { item: Box::new(item.clone()), by: collector_id });
                    self.forget(item_entity_id);
                }
            }
            Packet::EntityStatus { .. } => self.events.push(ClientEvent::Effect(packet)),
            _ => {}
        }
    }
}

/// The entity in a spawn packet.
fn spawned(packet: &Packet) -> Option<RemoteEntity> {
    let degrees = |v: i8| (v as i32 * 360) as f32 / 256.0;
    let speed = |v: [i16; 3]| v.map(|v| v as f64 / 8000.0);
    Some(match packet {
        Packet::SpawnPlayer { entity_id, name, x, y, z, yaw, pitch, held_item } => {
            let kind = EntityKind::Player { name: name.clone() };
            let mut e = RemoteEntity::new(*entity_id, kind, [*x, *y, *z], degrees(*yaw), degrees(*pitch));
            e.equipment[0] = (*held_item != 0).then(|| WireItem::new(*held_item, 1, 0));
            e
        }
        Packet::SpawnItem { entity_id, item_id, count, damage, x, y, z, vx, vy, vz } => {
            let kind = EntityKind::Item(WireItem::new(*item_id, *count, *damage));
            let mut e = RemoteEntity::new(*entity_id, kind, [*x, *y, *z], 0.0, 0.0);
            e.motion = [*vx, *vy, *vz].map(|v| v as f64 / 128.0);
            e
        }
        Packet::SpawnMob { entity_id, kind, x, y, z, yaw, pitch, metadata } => {
            let kind = EntityKind::Mob(*kind as u8);
            let mut e = RemoteEntity::new(*entity_id, kind, [*x, *y, *z], degrees(*yaw), degrees(*pitch));
            e.learn(metadata.clone());
            e
        }
        Packet::SpawnPainting { entity_id, title, x, y, z, direction } => {
            let kind = EntityKind::Painting { title: title.clone(), x: *x, y: *y, z: *z, direction: *direction };
            RemoteEntity::new(*entity_id, kind, [*x, *y, *z].map(|v| v.wrapping_mul(32)), 0.0, 0.0)
        }
        Packet::SpawnObject { entity_id, kind, x, y, z, thrown: (owner, velocity) } => {
            let kind = match kind {
                1 => EntityKind::Boat,
                10..=12 => EntityKind::Minecart(*kind as u8 - 10),
                50 => EntityKind::PrimedTnt,
                60 => EntityKind::Arrow { owner: *owner },
                61 => EntityKind::Snowball,
                62 => EntityKind::Egg,
                63 => EntityKind::Fireball { owner: *owner, acceleration: speed(*velocity) },
                70 => EntityKind::FallingBlock(12),
                71 => EntityKind::FallingBlock(13),
                90 => EntityKind::FishingHook,
                _ => return None,
            };
            let is_fireball = matches!(kind, EntityKind::Fireball { .. });
            let mut e = RemoteEntity::new(*entity_id, kind, [*x, *y, *z], 0.0, 0.0);
            if *owner > 0 && !is_fireball {
                e.motion = speed(*velocity);
            }
            e
        }
        _ => return None,
    })
}
