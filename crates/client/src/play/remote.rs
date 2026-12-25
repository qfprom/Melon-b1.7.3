//! A server's world: a [`Session`] on the core's [`NetClient`].
//!
//! The server decides, and the core's world with its `remote` flag set mirrors it: entities glide to where
//! they are reported, and everything the player does shows at once and is taken back when the server does
//! not agree.

use super::events::convert;
use super::hands::{self, Hands};
use super::local::map_view;
use super::records::SharedRecords;
use crate::entity_render::hand::MapView;
use crate::gui::{Stack, Window};
use crate::input::MoveInput;
use crate::options::Options;
use crate::plug::*;
use melon_core::entity::{living, mobs, objects, player, using, Entity, EntityKind};
use melon_core::events::Event;
use melon_core::explosion::{break_blocks, Explosion};
use melon_core::item::ItemStack;
use melon_core::net::adapter::ClientWorld;
use melon_core::net::client::{Body, ClientEvent, NetClient, News, RemoteEntity};
use melon_core::net::entity::EntityKind as Report;
use melon_core::net::region::{Region, WORLD_HEIGHT};
use melon_core::net::window::WindowKind;
use melon_core::net::wire::{MetaValue, WireItem};
use melon_core::packets::Packet;
use melon_core::stats;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;
use melon_core::BlockPos;
use std::collections::HashMap;
use std::net::ToSocketAddrs;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

type At = (i32, i32, i32);

const TICK: Duration = Duration::from_millis(50);
const STEPS_PER_FRAME: u32 = 10;
/// A server never says how hard it is. Beta assumes the worst.
const DIFFICULTY: u8 = 3;
/// Entities that come back per tick.
const RETURNS_PER_TICK: usize = 10;
const LIGHT_BATCHES_PER_TICK: usize = 20;
const MAP: i16 = 358;
const FISHING_ROD: i32 = 346;
const MOVING_BLOCK: u8 = 36;

/// Statistics that the client counts itself. The server reports the others.
fn is_own_stat(id: i32) -> bool {
    matches!(id, 1000..=1004 | 1100 | 2000..=2011) || id == stats::OPEN_INVENTORY
}

fn wire(stack: ItemStack) -> WireItem {
    WireItem::new(stack.id, stack.count, stack.damage)
}

fn core(item: WireItem) -> ItemStack {
    ItemStack::new(item.id, item.count, item.damage)
}

fn shown(item: Option<WireItem>) -> Option<Stack> {
    hands::shown(item.map(core))
}

/// An empty world as the server will fill it.
fn blank_world(seed: i64, dimension: i32) -> World {
    let mut world = World::with_seed(seed);
    (world.remote, world.difficulty) = (true, DIFFICULTY);
    world.set_dimension(dimension);
    world
}

/// Who reads the connection.
enum Reader {
    /// The screen that waits for the player's place in the world.
    Screen,
    /// The world, after its entities. `ticked` tells whether the player had his turn.
    World { ticked: bool },
}

/// The world as packets change it.
struct Land<'a> {
    world: &'a mut World,
    /// Entities whose chunk went away. They leave the world for a moment.
    unloaded: &'a mut Vec<i32>,
}

impl Land<'_> {
    fn chunk_changed(&mut self, cx: i32, cz: i32) {
        self.world.events.push(Event::ChunkUnloaded { cx, cz });
    }
}

/// Signs, chests and so on have data beside the block. Give it to a new one, and drop that of an old one.
fn fix_tile(world: &mut World, (x, y, z): At) {
    let id = world.block_id(x, y, z);
    if id == MOVING_BLOCK {
        return; // The piston sees to it.
    }
    let wanted = TileEntity::for_block(id);
    let kind = |t: &TileEntity| std::mem::discriminant(t);
    if world.tile_entity(x, y, z).map(kind) == wanted.as_ref().map(kind) {
        return;
    }
    match wanted {
        Some(tile) => world.set_tile_entity(x, y, z, tile),
        None => drop(world.remove_tile_entity(x, y, z)),
    }
}

/// The same for a box of blocks in one chunk, both corners included.
fn fix_tiles(world: &mut World, (cx, cz): (i32, i32), low: At, high: At) {
    let inside = |&(x, y, z): &At| {
        (low.0..=high.0).contains(&x) && (low.1..=high.1).contains(&y) && (low.2..=high.2).contains(&z)
    };
    let mut places: Vec<At> = world.tile_entities.in_chunk(cx, cz).into_iter().map(|(at, _)| at).filter(inside).collect();
    let has_tile: [bool; 256] = std::array::from_fn(|id| TileEntity::for_block(id as u8).is_some());
    let Some(chunk) = world.get_chunk(cx, cz) else { return };
    // Blocks are stored by x, then z, then y.
    let cells = chunk.blocks.iter().enumerate().filter(|(_, &id)| has_tile[id as usize]);
    places.extend(cells.map(|(i, _)| (cx * 16 + (i >> 11) as i32, i as i32 & 127, cz * 16 + (i >> 7 & 15) as i32)).filter(inside));
    for at in places {
        fix_tile(world, at);
    }
}

impl ClientWorld for Land<'_> {
    fn prepare_chunk(&mut self, cx: i32, cz: i32, load: bool) {
        if load {
            return self.world.prepare_chunk(cx, cz, true);
        }
        let there = |e: &Entity| (e.x.floor() as i32 >> 4, e.z.floor() as i32 >> 4) == (cx, cz);
        self.unloaded.extend(self.world.entities.iter().filter(|e| there(e) && !is_local(e)).map(|e| e.id));
        self.world.tile_entities.take_chunk(cx, cz);
        self.world.prepare_chunk(cx, cz, false);
        self.chunk_changed(cx, cz);
    }

    fn apply_region(&mut self, r: &Region, raw: &[u8]) {
        self.world.apply_region(r, raw);
        let (y0, y1) = (r.y.max(0), (r.y + r.size_y).min(WORLD_HEIGHT) - 1);
        if y0 > y1 {
            return;
        }
        // Only what is there: a server may name any place at all.
        for (cx, cz) in r.chunks() {
            if !self.world.has_chunk(cx, cz) {
                continue;
            }
            let (x, z) = (cx * 16, cz * 16);
            let (x0, z0) = (r.x.max(x), r.z.max(z));
            let (x1, z1) = (r.x.saturating_add(r.size_x - 1).min(x + 15), r.z.saturating_add(r.size_z - 1).min(z + 15));
            fix_tiles(self.world, (cx, cz), (x0, y0, z0), (x1, y1, z1));
            self.world.events.push(Event::AreaDirty { x0, y0, z0, x1, y1, z1 });
        }
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32, block: u8, meta: u8) {
        // What the block itself changes next to it is a guess of ours again, but this one is not.
        if self.world.set_block_raw(x, y, z, block, meta) {
            self.world.guesses.pop();
            self.world.mark_block_changed(x, y, z);
        }
        fix_tile(self.world, (x, y, z));
    }

    fn block(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        ClientWorld::block(self.world, x, y, z)
    }

    fn act_on_block(&mut self, (x, y, z): At, a: u8, b: u8) {
        self.world.block_action(x, y, z, a.into(), b.into());
    }

    fn explode(&mut self, packet: &Packet) -> bool {
        let Packet::Explosion { x, y, z, radius, destroyed } = packet else { return false };
        let center = [x, y, z].map(|v| *v as i32);
        let cell = |&(dx, dy, dz): &(i8, i8, i8)| {
            let [x, y, z] = [(0, dx), (1, dy), (2, dz)].map(|(i, d)| center[i].wrapping_add(d.into()));
            BlockPos::new(x, y, z)
        };
        let cells = destroyed.iter().map(cell).collect();
        break_blocks(self.world, &Explosion { x: *x, y: *y, z: *z, size: *radius, cells }, true);
        true
    }

    fn take_guesses(&mut self) -> Vec<(At, (u8, u8))> {
        let guesses = std::mem::take(&mut self.world.guesses);
        for (at, _) in &guesses {
            fix_tile(self.world, *at);
        }
        guesses
    }

    fn reset(&mut self, dimension: i8) {
        // Maps belong to the connection, and the seed stays.
        let (maps, land) = (std::mem::take(&mut self.world.maps), self.world.distant_land.take());
        *self.world = blank_world(self.world.seed, dimension.into());
        (self.world.maps, self.world.distant_land) = (maps, land);
        self.unloaded.clear();
    }
}

fn is_local(e: &Entity) -> bool {
    matches!(&e.kind, EntityKind::Player(p) if p.local)
}

pub struct Remote {
    net: NetClient,
    world: World,
    hands: Hands,
    username: String,
    /// Spawn number of every entity that the world got from the server.
    known: HashMap<i32, u32>,
    /// Entities that left the world while the server still has them.
    waiting: Vec<Entity>,
    unloaded: Vec<i32>,
    /// The player has a place in the world.
    placed: bool,
}

impl Remote {
    fn new(net: NetClient, username: &str, records: SharedRecords) -> Self {
        Self {
            net, world: blank_world(0, 0), hands: Hands::new(records), username: username.into(), known: HashMap::new(),
            waiting: Vec::new(), unloaded: Vec::new(), placed: false,
        }
    }

    fn id(&self) -> i32 {
        self.net.entity_id
    }

    /// The local player, also for the moment between his death and his next life.
    fn e(&self) -> Option<&Entity> {
        self.world.entity_or_departed(self.id())
    }

    fn with_player<R>(&mut self, f: impl FnOnce(&mut Entity, &mut World) -> R) -> Option<R> {
        let id = self.id();
        self.world.with_entity(id, f)
    }

    /// A new body at the default spawn point. The server moves it from there.
    fn embody(&mut self) {
        let id = self.id();
        let old = self.world.forget_entity(id);
        let mut e = player::new_player(&self.username);
        e.id = id;
        let p = e.player_mut();
        p.local = true;
        p.dimension = self.net.dimension.into();
        p.inventory.selected = self.net.held_slot();
        if let Some(old) = old {
            (p.controls, p.digging) = (old.player().controls, old.player().digging);
        }
        let (x, y, z) = self.net.spawn;
        e.place(f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5, 0.0, 0.0);
        e.rise_clear(&self.world);
        e.yaw = -180.0;
        self.world.spawn_numbered(e);
    }

    // --- one tick ---

    /// Everything that Beta does in a tick with a server's world, in its order.
    fn step(&mut self) {
        if self.net.is_waiting() {
            // The screen comes before the world, and there may be no world yet.
            self.talk(Reader::Screen);
            if !self.net.has_world() {
                return;
            }
        }
        if self.world.weather.flash > 0 {
            self.world.weather.flash -= 1;
        }
        for id in std::mem::take(&mut self.unloaded) {
            self.waiting.extend(self.world.forget_entity(id));
        }
        let ticked = self.world.has_turn(self.id());
        self.world.update_entities();
        self.await_guesses();
        self.recall();

        self.world.time = self.world.time.wrapping_add(1);
        self.world.refresh_sky_darkening();
        self.talk(Reader::World { ticked });

        if let Some((x, y, z)) = self.e().map(|e| (e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32)) {
            self.world.display_ticks(x, y, z);
        }
        for _ in 0..LIGHT_BATCHES_PER_TICK {
            if !self.world.update_lighting() {
                break;
            }
        }
        self.follow();
    }

    /// Entities that left the world by themselves or with their chunk come back for as long as the server has them.
    fn recall(&mut self) {
        let (net, known) = (&self.net, &self.known);
        let left = std::mem::take(&mut self.world.left);
        self.waiting.extend(left.into_iter().filter(|e| !is_local(e)));
        self.waiting.retain(|e| net.entity(e.id).is_some_and(|r| known.get(&e.id) == Some(&r.serial)));
        let now = self.waiting.len().min(RETURNS_PER_TICK);
        for e in self.waiting.drain(..now) {
            self.world.bring_back(e);
        }
    }

    /// Report the player and take in the server's news.
    fn talk(&mut self, reader: Reader) {
        let body = self.e().map_or_else(|| Body::standing(0.0, 0.0, 0.0), body);
        let mut body = Body { ticked: matches!(reader, Reader::World { ticked: true }), ..body };
        let before = body;
        // What he did in this tick counts, even if a new world or a new life comes now.
        let id = self.id();
        self.hands.tally(&mut self.world, id, is_own_stat);
        let mut land = Land { world: &mut self.world, unloaded: &mut self.unloaded };
        let mut events = match reader {
            Reader::Screen => self.net.wait(&mut land, &mut body),
            Reader::World { .. } => self.net.tick(&mut land, &mut body),
        };
        // Who came with a new world comes after the player, and what was said before is about the old one.
        let is_start = |e: &ClientEvent| matches!(e, ClientEvent::Joined { .. } | ClientEvent::Respawned { world_changed: true, .. });
        let start = events.iter().rposition(is_start).map_or(0, |i| i + 1);
        let news = events.split_off(start);
        let is_weather = |e: &ClientEvent| matches!(e, ClientEvent::Rain(_) | ClientEvent::Effect(Packet::Lightning { .. }));
        events.into_iter().filter(|e| !is_weather(e)).for_each(|event| self.hear(event, &body));
        self.meet();
        news.into_iter().for_each(|event| self.hear(event, &body));
        if body.motion != before.motion {
            let id = self.id();
            if let Some(e) = self.world.entity_mut(id) {
                [e.motion_x, e.motion_y, e.motion_z] = body.motion;
            }
        }
        self.part();
        self.ride();
        self.receive_inventory();
        self.world.time = self.net.time;
        self.world.spawn = self.net.spawn;
        self.await_guesses();
    }

    fn hear(&mut self, event: ClientEvent, body: &Body) {
        let id = self.id();
        let out = &mut self.hands.out;
        match event {
            ClientEvent::Joined { seed, .. } => {
                self.world.learn_seed(seed);
                self.known.clear();
                self.waiting.clear();
                if self.placed {
                    out.extend([WorldEvent::WorldChanged, WorldEvent::Open(Screen::Downloading)]);
                }
                self.embody();
                self.hands.count(stats::JOIN_MULTIPLAYER, 1);
            }
            ClientEvent::Placed { first } => {
                if let Some(e) = self.world.entity_mut(id) {
                    // The picture still slides there from where he was, until his next turn.
                    let drawn_from = e.drawn_from;
                    e.place_exactly(body.x, body.eyes, body.z, body.yaw, body.pitch);
                    e.drawn_from = drawn_from;
                    (e.motion_x, e.motion_y, e.motion_z) = (0.0, 0.0, 0.0);
                }
                if first && std::mem::replace(&mut self.placed, true) {
                    out.push(WorldEvent::CloseScreen);
                }
            }
            ClientEvent::Respawned { world_changed, .. } => {
                if world_changed {
                    self.known.clear();
                    self.waiting.clear();
                    out.extend([WorldEvent::WorldChanged, WorldEvent::Open(Screen::Downloading)]);
                } else {
                    out.extend([WorldEvent::NewPlayer, WorldEvent::CloseScreen]);
                }
                self.embody();
            }
            ClientEvent::Chat(text) => out.push(WorldEvent::Chat(text)),
            ClientEvent::Health { before, now } => {
                if let Some(e) = self.world.entity_mut(id) {
                    set_health(e, before.is_none(), now);
                }
            }
            ClientEvent::WindowOpened { kind, title } => {
                out.push(WorldEvent::Open(Screen::Container { kind: container(kind), title }));
            }
            ClientEvent::WindowClosed => out.push(WorldEvent::CloseScreen),
            // Getting on or off moves him, so it has its place among the reports of where he is.
            ClientEvent::Riding { vehicle } => self.seat(id, vehicle),
            ClientEvent::Sleeping { bed } => {
                self.with_player(|e, w| player::lie_down(e, w, bed));
            }
            ClientEvent::BedMissing => out.push(WorldEvent::Translated("tile.bed.notValid".into())),
            ClientEvent::Rain(on) => {
                let (weather, strength) = (&mut self.world.weather, if on { 1.0 } else { 0.0 });
                weather.raining = on;
                (weather.rain_strength, weather.prev_rain_strength) = (strength, strength);
            }
            ClientEvent::Sign { at: (x, y, z), lines } => {
                if let Some(TileEntity::Sign(sign)) = self.world.tile_entity_mut(x, y, z) {
                    self.hands.sign_changed((x, y, z), &lines);
                    sign.lines = lines;
                }
            }
            ClientEvent::Learned(values) => {
                if let Some(e) = self.world.entity_mut(id) {
                    values.iter().for_each(|(index, value)| learn(e, *index, value));
                }
            }
            ClientEvent::Pulled { to: [x, y, z], look } => {
                if let Some(e) = self.world.entity_mut(id) {
                    let (yaw, pitch) = look.unwrap_or((e.yaw, e.pitch));
                    e.living.lerp = melon_core::entity::Lerp { steps: 3, x, y, z, yaw: yaw.into(), pitch: pitch.into() };
                    // The game takes him for one of the others, whose place is at their feet.
                    e.y_offset = 0.0;
                }
            }
            ClientEvent::Collected { item, by } => self.show_pickup(&item, by),
            ClientEvent::Effect(packet) => self.show(packet),
            ClientEvent::Disconnected { reason, kicked } => out.push(WorldEvent::Disconnected { reason, kicked }),
        }
    }

    /// Something that is only seen or heard.
    fn show(&mut self, packet: Packet) {
        let world = &mut self.world;
        match packet {
            Packet::Animation { entity_id, animation } => {
                if (entity_id, animation) == (self.net.entity_id, 1) {
                    // Every swing of his is reported, this one too.
                    self.net.swing_arm();
                }
                world.with_entity(entity_id, |e, w| match animation {
                    1 if e.is_player() => player::swing_arm(e),
                    2 if e.is_living() => living::flash(e),
                    2 => objects::rock(e),
                    3 if e.is_player() => player::wake_up(e, w, false, false),
                    _ => {}
                });
            }
            Packet::EntityStatus { entity_id, status } => {
                world.with_entity(entity_id, |e, w| e.behavior().on_status(e, w, status));
            }
            Packet::UseBed { entity_id, x, y, z, .. } => {
                world.with_entity(entity_id, |e, w| if e.is_player() {
                    let _ = player::lie_down(e, w, (x, y.into(), z));
                });
            }
            Packet::SoundEffect { effect, x, y, z, data } => world.play_aux(effect, x, y.into(), z, data),
            // `Land` did block actions and explosions as they came.
            Packet::Lightning { kind: 1, x, y, z, .. } => {
                let [x, y, z] = [x, y, z].map(|v| f64::from(v) / 32.0);
                world.strike_lightning(x, y, z);
            }
            Packet::MapData { item_id: MAP, map_id, data } => {
                world.maps.received(map_id).apply_packet(&data);
            }
            Packet::Statistic { statistic, amount } if stats::exists(statistic) && !is_own_stat(statistic) => self.hands.count(statistic, amount.into()),
            _ => {}
        }
    }

    /// The item flies to whoever took it. One that came in the same tick never got into the world.
    fn show_pickup(&mut self, item: &RemoteEntity, by: i32) {
        let world = &mut self.world;
        let by = if world.entity(by).is_some() { by } else { self.net.entity_id };
        let here = if self.known.get(&item.id) == Some(&item.serial) {
            world.entity(item.id).or_else(|| self.waiting.iter().find(|e| e.id == item.id)).cloned()
        } else {
            arrival(item).map(|mut e| {
                let [x, y, z] = item.pos;
                e.set_position(x, y, z);
                e
            })
        };
        let Some(e) = here else { return };
        let pitch = ((world.rand.next_f32() - world.rand.next_f32()) * 0.7 + 1.0) * 2.0;
        world.play_sound(e.x, e.y - f64::from(e.y_offset), e.z, "random.pop", 0.2, pitch);
        world.events.push(Event::PickedUp {
            // Only a server counts what was picked up.
            id: item.id, by, count: 0, at: [e.x, e.y, e.z], motion: [e.motion_x, e.motion_y, e.motion_z], turn: [e.yaw, e.pitch],
            kind: Box::new(e.kind),
        });
    }

    // --- entities ---

    /// Bring in new entities, and pass on what the server said about the others.
    fn meet(&mut self) {
        let mut ids: Vec<_> = self.net.entities().map(|r| (r.serial, r.id)).collect();
        ids.sort_unstable();
        for (serial, id) in ids {
            let Some(news) = self.net.take_news(id) else { continue };
            let Some(r) = self.net.entity(id) else { continue };
            if self.known.insert(id, serial) != Some(serial) {
                self.world.forget_entity(id);
                self.waiting.retain(|e| e.id != id);
                let Some(mut e) = arrival(r) else { continue };
                if let (EntityKind::Arrow(a), Report::Arrow { owner }) = (&mut e.kind, &r.kind) {
                    a.shooter = Some(*owner).filter(|&o| o == self.net.entity_id || self.net.entity(o).is_some());
                }
                self.world.spawn_numbered(e);
            }
            if let Some(e) = self.waiting.iter_mut().find(|e| e.id == id) {
                inform(e, &self.world, r, news);
            } else {
                self.world.with_entity(id, |e, w| inform(e, w, r, news));
            }
        }
    }

    /// Let go of entities that the server took away.
    fn part(&mut self) {
        let net = &self.net;
        let gone: Vec<_> = self.known.keys().filter(|&&id| net.entity(id).is_none()).copied().collect();
        for id in gone {
            self.known.remove(&id);
            self.waiting.retain(|e| e.id != id);
            self.world.remove_entity(id);
        }
    }

    /// Put everyone into the vehicle where the server has them.
    fn ride(&mut self) {
        let riders: Vec<_> = self.net.entities().map(|r| (r.id, r.vehicle)).chain([(self.net.entity_id, self.net.vehicle)]).collect();
        for (id, vehicle) in riders {
            self.seat(id, vehicle);
        }
    }

    fn seat(&mut self, id: i32, vehicle: Option<i32>) {
        let Some(now) = self.world.entity(id).map(|e| e.vehicle) else { return };
        let there = vehicle.is_none_or(|v| self.world.entity(v).is_some_and(|v| !v.dead));
        if now != vehicle && there {
            self.world.with_entity(id, |e, w| e.mount(w, vehicle));
        }
    }

    // --- items and blocks ---

    /// The server's word on the inventory.
    fn receive_inventory(&mut self) {
        let items = *self.net.inventory();
        let grown = self.net.take_grown();
        let id = self.id();
        let Some(e) = self.world.entity_mut(id) else { return };
        let inventory = &mut e.player_mut().inventory;
        let (main, armor) = items.split_at(inventory.slots.len());
        for (i, item) in main.iter().enumerate() {
            let item = item.map(core);
            if grown.contains(&i) {
                inventory.pop[i] = 5;
            } else if inventory.slots[i] != item {
                inventory.pop[i] = 0;
            }
            inventory.slots[i] = item;
        }
        for (slot, item) in inventory.armor.iter_mut().zip(armor) {
            *slot = item.map(core);
        }
    }

    /// What our own use of an item did to the inventory, until the server says otherwise.
    fn send_inventory(&mut self) {
        let Some(e) = self.world.entity(self.net.entity_id) else { return };
        let inventory = &e.player().inventory;
        let items = inventory.slots.iter().chain(&inventory.armor);
        for (slot, item) in self.net.inventory_mut().iter_mut().zip(items) {
            *slot = item.filter(|i| i.count > 0).map(wire);
        }
    }

    /// Blocks that the client changed by itself turn back unless the server confirms them.
    fn await_guesses(&mut self) {
        for (at, before) in std::mem::take(&mut self.world.guesses) {
            fix_tile(&mut self.world, at);
            self.net.await_block(at, before);
        }
    }

    /// After anything the player did.
    fn follow(&mut self) {
        self.await_guesses();
        self.send_inventory();
        let id = self.id();
        self.hands.follow_if(&mut self.world, id, is_own_stat);
    }

    /// Tell the server about the slot in hand before using what is in it.
    fn ready(&mut self) {
        if let Some(slot) = self.world.entity(self.id()).map(|e| e.player().inventory.selected) {
            self.net.select_slot(slot);
        }
    }
}

fn body(e: &Entity) -> Body {
    Body {
        x: e.x, feet: e.aabb.min_y, eyes: e.y, height: e.y_offset.into(), z: e.z, motion: [e.motion_x, e.motion_y, e.motion_z],
        yaw: e.yaw, pitch: e.pitch, on_ground: e.on_ground, sneaking: e.is_sneaking(), ticked: true,
    }
}

/// The server's word on the player's health. The first one after a new life just counts.
fn set_health(e: &mut Entity, first: bool, now: i32) {
    let lost = e.living.health - now;
    if first {
        e.living.health = now;
    } else if lost <= 0 {
        e.living.health = now;
        if lost < 0 {
            e.hurt_resist = 10;
        }
    } else {
        e.living.last_damage = lost;
        e.living.prev_health = e.living.health;
        e.hurt_resist = 20;
        e.living.health -= lost;
        (e.living.hurt_time, e.living.max_hurt_time) = (10, 10);
    }
}

fn container(kind: WindowKind) -> ContainerKind {
    match kind {
        WindowKind::Player => ContainerKind::Inventory,
        WindowKind::Workbench => ContainerKind::Workbench,
        WindowKind::Chest(rows) => ContainerKind::Chest(rows.into()),
        WindowKind::Furnace => ContainerKind::Furnace,
        WindowKind::Dispenser => ContainerKind::Dispenser,
    }
}

/// An entity that the server just told us about, where it came in.
fn arrival(r: &RemoteEntity) -> Option<Entity> {
    let [x, y, z] = r.start.map(|v| f64::from(v) / 32.0);
    let mut e = match &r.kind {
        Report::Player { name } => {
            let mut e = player::new_player(name);
            // Beta keeps the position of other players at their feet.
            (e.y_offset, e.step_height, e.no_clip, e.living.puppet) = (0.0, 0.0, true, true);
            e.place_exactly(x, y, z, r.yaw, r.pitch);
            // Beta forgets to divide by 32 here, so until his first turn he flies in from far away.
            e.drawn_from = r.start.map(f64::from);
            e
        }
        Report::Mob(kind) => {
            let mut e = mobs::new_by_network_id(*kind)?;
            e.living.puppet = true;
            e.place_exactly(x, y, z, r.yaw, r.pitch);
            // Mobs fly in from the middle of the world, as most things do.
            e.drawn_from = [0.0; 3];
            e
        }
        Report::Item(item) => objects::dropped_item(x, y, z, core(*item)),
        Report::Minecart(kind) => objects::minecart(x, y, z, (*kind).into()),
        Report::Boat => objects::boat(x, y, z),
        Report::PrimedTnt => objects::primed_tnt(x, y, z),
        Report::FallingBlock(block) => objects::falling_block(x, y, z, *block),
        Report::Arrow { .. } => objects::arrow(x, y, z),
        Report::Snowball => objects::thrown_snowball(x, y, z),
        Report::Egg => objects::thrown_egg(x, y, z),
        Report::Fireball { acceleration: [ax, ay, az], .. } => objects::fireball(x, y, z, melon_core::Vec3d::new(*ax, *ay, *az)),
        Report::FishingHook => objects::reported_hook(x, y, z),
        Report::Painting { title, x, y, z, direction } => {
            objects::painting_with(objects::painting::art_by_name(title).unwrap_or(0), *x, *y, *z, *direction)
        }
    };
    let is_object = !e.is_living() && !matches!(r.kind, Report::Painting { .. } | Report::Item(_));
    if is_object {
        (e.yaw, e.pitch) = (0.0, 0.0);
    }
    if matches!(r.kind, Report::Item(_)) {
        [e.motion_x, e.motion_y, e.motion_z] = r.motion;
    }
    e.id = r.id;
    Some(e)
}

/// Pass on what the server said about an entity since the last tick.
fn inform(e: &mut Entity, world: &World, r: &RemoteEntity, news: News) {
    if let Some([x, y, z]) = news.motion {
        objects::motion_from_server(e, x, y, z);
    }
    if let Some(([x, y, z], look)) = news.place {
        let (yaw, pitch) = look.unwrap_or((e.yaw, e.pitch));
        if e.is_living() {
            e.living.lerp = melon_core::entity::Lerp { steps: 3, x, y, z, yaw: yaw.into(), pitch: pitch.into() };
        } else {
            objects::move_from_server(e, world, x, y, z, yaw, pitch, 3);
        }
    }
    if news.metadata {
        r.metadata.iter().for_each(|(&index, value)| learn(e, index, value));
    }
    if news.equipment {
        if let EntityKind::Player(p) = &mut e.kind {
            let selected = p.inventory.selected;
            p.inventory.slots[selected] = r.equipment[0].map(core);
            for (slot, item) in p.inventory.armor.iter_mut().zip(&r.equipment[1..]) {
                *slot = item.map(core);
            }
        }
    }
}

/// One watched value of an entity.
fn learn(e: &mut Entity, index: u8, value: &MetaValue) {
    match (index, value, &mut e.kind) {
        (0, MetaValue::Byte(b), _) => e.flags = *b as u8,
        (16, MetaValue::Byte(b), EntityKind::Creeper(c)) => c.state = (*b).into(),
        (17, MetaValue::Byte(b), EntityKind::Creeper(c)) => c.powered = *b == 1,
        (16, MetaValue::Byte(b), EntityKind::Slime(s)) => s.size = (*b).into(),
        (16, MetaValue::Byte(b), EntityKind::Ghast(g)) => g.charging = *b == 1,
        (16, MetaValue::Byte(b), EntityKind::Pig(p)) => p.saddled = b & 1 != 0,
        (16, MetaValue::Byte(b), EntityKind::Sheep(s)) => (s.color, s.sheared) = (*b as u8 & 15, b & 16 != 0),
        (16, MetaValue::Byte(b), EntityKind::Wolf(w)) => (w.sitting, w.angry, w.tamed) = (b & 1 != 0, b & 2 != 0, b & 4 != 0),
        (17, MetaValue::Text(name), EntityKind::Wolf(w)) => w.owner = name.clone(),
        (18, MetaValue::Int(health), EntityKind::Wolf(w)) => w.shown_health = *health,
        _ => {}
    }
}

impl Remote {
    /// Eating heals only when the server says so. Everything else about it happens at once.
    fn without_healing<R>(&mut self, act: impl FnOnce(&mut World, i32) -> R) -> R {
        let id = self.id();
        let before = self.world.entity(id).map(|e| (e.living.health, e.hurt_resist));
        let result = act(&mut self.world, id);
        if let (Some(before), Some(e)) = (before, self.world.entity_mut(id)) {
            (e.living.health, e.hurt_resist) = before;
        }
        result
    }
}

impl Session for Remote {
    fn is_remote(&self) -> bool {
        true
    }
    fn world(&self) -> &World {
        &self.world
    }
    fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    fn player(&self) -> PlayerView {
        self.e().map_or_else(PlayerView::default, |e| hands::view(&self.world, e))
    }
    fn turn(&mut self, yaw: f32, pitch: f32) {
        self.with_player(|e, _| e.turn(yaw, pitch));
    }

    fn tick(&mut self, input: MoveInput, _options: &Options, _show: Show) {
        self.with_player(|e, _| e.player_mut().controls = hands::controls(input));
        self.step();
        if hands::in_portal(&self.world, self.id()) {
            self.hands.out.push(WorldEvent::CloseScreen);
        }
    }

    fn drain_events(&mut self, out: &mut Vec<WorldEvent>) {
        // The old world is gone when it changed, so that comes first.
        let world: Vec<_> = self.world.drain_events().into_iter().filter_map(convert).collect();
        if self.hands.out.contains(&WorldEvent::WorldChanged) {
            out.append(&mut self.hands.out);
            out.extend(world);
        } else {
            out.extend(world);
            out.append(&mut self.hands.out);
        }
    }

    fn pick(&mut self, partial: f32) -> Option<Pick> {
        let id = self.id();
        hands::pick(&mut self.world, id, partial)
    }
    fn held(&self) -> Option<(i32, i32)> {
        self.e()?.player().held().map(|s| (s.id.into(), s.count.into()))
    }
    fn swing(&mut self) {
        hands::swing(&mut self.world, self.net.entity_id);
        self.net.swing_arm();
    }
    fn attack(&mut self, entity: i32) {
        self.ready();
        self.net.attack(entity);
        self.with_player(|e, w| player::attack(e, w, entity));
        self.follow();
    }
    fn interact(&mut self, entity: i32) {
        self.ready();
        self.net.interact(entity);
        self.with_player(|e, w| player::interact(e, w, entity));
        self.follow();
    }
    fn use_on_block(&mut self, x: i32, y: i32, z: i32, face: i32) -> bool {
        self.ready();
        self.net.use_on_block((x, y, z), face as u8);
        let used = self.without_healing(|w, id| using::use_block(w, id, (x, y, z), face as u8));
        self.follow();
        used
    }
    fn use_item(&mut self) -> bool {
        self.ready();
        self.net.use_item();
        if self.held().is_some_and(|(id, _)| id == FISHING_ROD) {
            // The rod swings the arm by itself, and in the game each swing is reported.
            self.net.swing_arm();
        }
        let used = self.without_healing(using::use_item);
        self.follow();
        used
    }

    fn block_id(&self, x: i32, y: i32, z: i32) -> u8 {
        self.world.block_id(x, y, z)
    }
    fn dig_speed(&self, x: i32, y: i32, z: i32) -> f32 {
        hands::dig_speed(&self.world, self.id(), self.block_id(x, y, z))
    }
    fn report_slot(&mut self) {
        self.ready();
        self.net.sync_slot();
    }
    fn hit_block(&mut self, x: i32, y: i32, z: i32, face: i32) {
        self.net.dig_packet(0, (x, y, z), face as u8);
    }
    fn click_block(&mut self, x: i32, y: i32, z: i32) {
        self.without_healing(|w, id| hands::click_block(w, id, (x, y, z)));
        self.follow();
    }
    fn break_block(&mut self, x: i32, y: i32, z: i32, face: i32, dug: bool) {
        if dug {
            self.net.dig_packet(2, (x, y, z), face as u8);
        }
        self.with_player(|e, w| player::break_block(e, w, (x, y, z)));
        self.follow();
    }

    fn select_slot(&mut self, slot: i32) {
        self.with_player(|e, _| e.player_mut().inventory.selected = slot as usize);
    }
    fn scroll_slot(&mut self, amount: i32) {
        self.with_player(|e, _| e.player_mut().inventory.scroll(amount));
    }
    fn pick_block(&mut self, x: i32, y: i32, z: i32) {
        let item = super::picked_item(self.block_id(x, y, z));
        self.with_player(|e, _| e.player_mut().inventory.select_item(item));
    }
    fn drop_item(&mut self) {
        self.net.drop_item();
    }

    fn respawn(&mut self, _show: Show) {
        self.net.respawn();
    }
    fn chat(&mut self, text: &str) {
        self.net.chat(text);
    }

    fn close(&mut self, _show: Show) -> Result<(), Unsaved> {
        self.net.disconnect();
        self.hands.records.borrow_mut().save();
        Ok(())
    }

    fn player_entity(&self) -> Option<&Entity> {
        self.e()
    }
    fn window(&self) -> Window {
        let window = self.net.window();
        let mut slots: Vec<_> = window.slots.iter().map(|s| shown(*s)).collect();
        if let Some(e) = self.e() {
            let own = window.kind.own_slots();
            for (i, stack) in slots.iter_mut().enumerate().skip(own) {
                if let Some(stack) = stack {
                    stack.pop = e.player().inventory.pop[(i - own + 9) % 36].into();
                }
            }
        }
        let [cook, burn, burn_max] = self.net.progress().map(i32::from);
        Window { slots, cursor: shown(window.cursor), burn, burn_max, cook, ..Window::default() }
    }
    fn click_window(&mut self, slot: i32, button: i32, shift: bool) {
        // Beta's client counts the maps of its connection by itself, from 0, whatever the server calls them.
        let (x, z) = self.e().map_or((0.0, 0.0), |e| (e.x, e.z));
        let World { maps, dimension, .. } = &mut self.world;
        for _ in 0..self.net.click(slot as i16, button as i8, shift, || maps.craft(x, z, *dimension)) {
            self.hands.count(stats::DROP, 1);
        }
        self.receive_inventory();
    }
    fn leave_window(&mut self) {
        self.net.close_window();
        self.receive_inventory();
    }
    /// A window that gives way to another screen is not reported, and the server's own close is answered already.
    fn close_window(&mut self) {}
    fn opened_inventory(&mut self) {
        self.net.open_inventory();
        self.hands.count(stats::OPEN_INVENTORY, 1);
    }
    fn sign_text(&self) -> Option<[String; 4]> {
        self.hands.sign_text()
    }
    fn type_sign(&mut self, lines: [String; 4]) {
        self.hands.type_sign(&mut self.world, lines);
    }
    fn finish_sign(&mut self, lines: [String; 4]) {
        self.type_sign(lines.clone());
        if let Some(at) = self.hands.finish_sign() {
            self.net.write_sign(at, lines);
        }
    }
    fn leave_bed(&mut self) {
        self.net.leave_bed();
    }
    fn map(&self, stack: &ItemStack) -> Option<(MapView, &[u8])> {
        self.world.maps.maps.get(&stack.damage).map(|m| map_view(stack.damage, m))
    }
    fn number_map(&mut self, stack: &mut ItemStack, slot: usize) {
        if self.world.maps.is_known(stack.damage) {
            return;
        }
        let before = *stack;
        let (x, _, z) = self.world.spawn;
        self.world.maps.of(stack, (x, z), self.world.dimension);
        let damage = stack.damage;
        self.with_player(|e, _| {
            // The stack of the inventory is the one that is drawn, unless it was replaced a moment ago.
            if let Some(own) = e.player_mut().inventory.slots[slot].as_mut().filter(|s| **s == before) {
                own.damage = damage;
            }
        });
        self.send_inventory();
    }
    fn left_by_menu(&mut self) {
        self.hands.count(stats::LEAVE_GAME, 1);
    }
    fn stats(&self) -> HashMap<i32, i32> {
        self.hands.records.borrow().all()
    }
}

// --- joining ---

/// Connects on another thread, then logs in and waits for the player's place in the world.
pub struct RemoteLoader {
    dial: Receiver<Result<NetClient, String>>,
    session: Option<Box<Remote>>,
    username: String,
    records: SharedRecords,
    next_tick: Instant,
}

/// What Beta shows when the connection fails.
fn dial(host: &str, port: u16, username: &str) -> Result<NetClient, String> {
    let addresses: Vec<_> = (host, port).to_socket_addrs().map_err(|_| format!("Unknown host '{host}'"))?.collect();
    NetClient::connect(&addresses[..], username).map_err(|e| match e.kind() {
        std::io::ErrorKind::ConnectionRefused => "Connection refused: connect".into(),
        std::io::ErrorKind::TimedOut => "Connection timed out: connect".into(),
        _ => e.to_string(),
    })
}

impl RemoteLoader {
    pub fn start(host: &str, port: u16, username: &str, records: SharedRecords) -> Self {
        let (tell, news) = channel();
        let (host, name) = (host.to_owned(), username.to_owned());
        std::thread::spawn(move || drop(tell.send(dial(&host, port, &name))));
        Self { dial: news, session: None, username: username.into(), records, next_tick: Instant::now() }
    }

    fn failed(reason: String) -> LoadStep {
        LoadStep::Failed { title: "connect.failed".into(), reason }
    }
}

impl Loader for RemoteLoader {
    fn poll(&mut self) -> LoadStep {
        let working = |joining| LoadStep::Working(Progress { percent: -1, joining: Some(joining), ..Progress::default() });
        let Some(session) = &mut self.session else {
            return match self.dial.try_recv() {
                Ok(Ok(net)) => {
                    self.session = Some(Box::new(Remote::new(net, &self.username, self.records.clone())));
                    self.next_tick = Instant::now();
                    working(Joining::LoggingIn(String::new()))
                }
                Ok(Err(reason)) => Self::failed(reason),
                Err(TryRecvError::Empty) => working(Joining::Connecting),
                Err(TryRecvError::Disconnected) => Self::failed("The connection thread stopped".into()),
            };
        };
        let mut steps = 0;
        while Instant::now() >= self.next_tick {
            if steps == STEPS_PER_FRAME {
                // Too slow to catch up: forget the ticks that are missing, as the game's timer does.
                self.next_tick = Instant::now();
                break;
            }
            steps += 1;
            self.next_tick += TICK;
            session.step();
            let over = session.hands.out.iter().find_map(|e| match e {
                WorldEvent::Disconnected { reason, kicked } => Some((reason.clone(), *kicked)),
                _ => None,
            });
            if let Some((reason, kicked)) = over {
                let title = if kicked { "disconnect.disconnected" } else { "disconnect.lost" };
                return LoadStep::Failed { title: title.into(), reason };
            }
            if session.placed {
                break;
            }
        }
        match self.session.take() {
            Some(session) if session.placed => LoadStep::Ready(session),
            session => {
                let joined = session.as_ref().is_some_and(|s| s.e().is_some());
                self.session = session;
                working(if joined { Joining::Downloading } else { Joining::LoggingIn(String::new()) })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::records::Records;
    use super::*;
    use melon_core::net::codec::StreamDecoder;
    use melon_core::net::connection::PACKETS_PER_TICK;
    use melon_core::net::region::compress;
    use melon_core::packets::Side;
    use std::cell::RefCell;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::rc::Rc;

    const OWN: i32 = 7;

    /// A number that is no statistic would get into the file, where it makes the checksum wrong for good.
    #[test]
    fn a_server_cannot_make_up_statistics() {
        let mut table = Table::joined();
        let mined_stone = 16777216 + 1;
        table.play([mined_stone, 16777216 + 255, 123, -1].map(|statistic| Packet::Statistic { statistic, amount: 2 }).into());
        // The client counts the login by itself.
        let all = table.client.hands.records.borrow().all();
        assert_eq!(all.get(&mined_stone), Some(&2));
        assert!(all.keys().all(|&id| stats::exists(id)), "{all:?}");
    }

    /// A client on a loopback connection whose other end is the test.
    struct Table {
        client: Remote,
        server: TcpStream,
    }

    impl Table {
        fn joined() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let net = NetClient::connect(listener.local_addr().unwrap(), "Player").unwrap();
            let client = Remote::new(net, "Player", Rc::new(RefCell::new(Records::in_memory())));
            let mut table = Self { client, server: listener.accept().unwrap().0 };
            table.play(vec![Packet::Handshake { username_or_hash: "-".into() }]);
            table.play(vec![Packet::Login { protocol_version: OWN, username: String::new(), map_seed: 0, dimension: 0 }]);
            assert!(table.client.e().is_some());
            table
        }

        /// Everything arrives within one tick.
        fn play(&mut self, packets: Vec<Packet>) {
            let mut bytes = Vec::new();
            for packet in packets {
                packet.encode(&mut bytes).unwrap();
            }
            self.server.write_all(&bytes).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            self.client.step();
        }

        fn place(&mut self, x: f64, feet: f64, z: f64) {
            let eyes = feet + 1.62;
            self.play(vec![Packet::PlayerPositionLook { x, y: eyes, stance: feet, z, yaw: 0.0, pitch: 0.0, on_ground: false }]);
        }

        /// What the client sent since the last call.
        fn told(&mut self) -> Vec<Packet> {
            std::thread::sleep(Duration::from_millis(50));
            self.server.set_nonblocking(true).unwrap();
            let (mut decoder, mut part) = (StreamDecoder::new(Side::Server), [0; 4096]);
            while let Ok(n @ 1..) = self.server.read(&mut part) {
                decoder.feed(&part[..n]);
            }
            self.server.set_nonblocking(false).unwrap();
            std::iter::from_fn(|| decoder.next_packet().unwrap()).collect()
        }

        /// One tick as the game runs it. Does it close the open screen?
        fn closes_screen(&mut self) -> bool {
            self.client.tick(MoveInput::default(), &Options::default(), &mut |_| {});
            let mut out = Vec::new();
            self.client.drain_events(&mut out);
            out.contains(&WorldEvent::CloseScreen)
        }

        fn over(&self) -> bool {
            self.client.hands.out.iter().any(|e| matches!(e, WorldEvent::Disconnected { .. }))
        }
    }

    fn item(entity_id: i32) -> Packet {
        Packet::SpawnItem { entity_id, item_id: 4, count: 1, damage: 0, x: 0, y: 80 * 32, z: 0, vx: 0, vy: 0, vz: 0 }
    }

    fn player(entity_id: i32) -> Packet {
        Packet::SpawnPlayer { entity_id, name: "Other".into(), x: 0, y: 80 * 32, z: 0, yaw: 0, pitch: 0, held_item: 0 }
    }

    fn map(x: i32, y: i16, z: i32, size: u8, block: u8) -> Packet {
        let side = size as usize + 1;
        let mut raw = vec![0; side * side * side * 5 / 2];
        raw[..side * side * side].fill(block);
        Packet::MapChunk { x, y, z, x_size_minus1: size, y_size_minus1: size, z_size_minus1: size, compressed_data: compress(&raw) }
    }

    #[test]
    fn an_item_that_came_and_went_in_one_tick_is_seen_and_heard() {
        let mut t = Table::joined();
        t.play(vec![item(50), Packet::CollectItem { item_entity_id: 50, collector_id: 99 }]);
        let mut out = Vec::new();
        t.client.drain_events(&mut out);
        assert!(out.iter().any(|e| matches!(e, WorldEvent::PickedUp(p) if p.id == 50 && p.by == OWN)));
        assert!(out.iter().any(|e| matches!(e, WorldEvent::Sound { name, .. } if name == "random.pop")));
        assert!(t.client.world.entity(50).is_none());
    }

    #[test]
    fn a_server_counts_its_entities_from_zero() {
        let mut t = Table::joined();
        t.play(vec![item(0)]);
        assert!(matches!(t.client.world.entity(0).map(|e| &e.kind), Some(EntityKind::Item(_))));
        // Its chunk comes and goes, and it returns under its number.
        t.play(vec![Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }, Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: false }]);
        t.client.step();
        t.client.step();
        assert!(t.client.world.entity(0).is_some());
        t.play(vec![Packet::DestroyEntity { entity_id: 0 }]);
        assert!(t.client.world.entities.iter().all(is_local));
    }

    #[test]
    fn nobody_takes_the_number_of_the_player() {
        let mut t = Table::joined();
        let double = Packet::SpawnPlayer { entity_id: OWN, name: "Double".into(), x: 0, y: 80 * 32, z: 0, yaw: 0, pitch: 0, held_item: 4 };
        t.play(vec![double, Packet::EntityEquipment { entity_id: OWN, slot: 0, item_id: 4, damage: 0 }]);
        t.play(vec![item(OWN)]);
        let e = t.client.e().unwrap();
        assert!(is_local(e) && e.player().name == "Player" && e.player().held().is_none());
        assert_eq!(t.client.world.entities.len(), 1);
        // To be destroyed or picked up does nothing to him either.
        t.play(vec![Packet::CollectItem { item_entity_id: OWN, collector_id: OWN }, Packet::DestroyEntity { entity_id: OWN }]);
        assert!(t.client.e().is_some_and(is_local));
    }

    #[test]
    fn pistons_know_six_sides() {
        let mut t = Table::joined();
        t.play(vec![Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }, map(0, 0, 0, 15, 0)]);
        for piston in [29, 33] {
            for (action, side) in (0..=1).flat_map(|a| [6, 7, 14, 255].map(|s| (a, s))) {
                t.play(vec![
                    Packet::BlockChange { x: 5, y: 5, z: 5, block_type: piston, block_metadata: 1 },
                    Packet::BlockAction { x: 5, y: 5, z: 5, a: action, b: side },
                ]);
                t.client.step();
                assert_eq!(t.client.world.block_id(5, 5, 5), piston, "{action} {side}");
                assert_eq!(t.client.world.tile_entities.all_moving().count(), 0, "{piston} {action} {side}");
            }
        }
    }

    #[test]
    fn riders_sit_whether_or_not_their_vehicle_is_known() {
        let mut t = Table::joined();
        let sits = |t: &Table| crate::figures::creature(t.client.world.entity(51).unwrap(), &t.client.world).unwrap().riding;
        t.play(vec![player(51)]);
        assert!(!sits(&t));
        t.play(vec![Packet::EntityMetadata { entity_id: 51, metadata: vec![(0, MetaValue::Byte(4))] }]);
        assert!(sits(&t));
    }

    #[test]
    fn what_comes_with_a_new_world_is_not_lost() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        t.play(vec![item(50)]);
        t.client.with_player(|e, _| e.player_mut().stats.add(player::Stat::Jumps, 3));
        t.play(vec![
            Packet::GameState { reason: 1 },
            Packet::Respawn { dimension: -1 },
            player(51),
            Packet::EntityEquipment { entity_id: 51, slot: 0, item_id: 276, damage: 0 },
            Packet::EntityMetadata { entity_id: 51, metadata: vec![(0, MetaValue::Byte(2))] },
            Packet::SpawnMob { entity_id: 52, kind: 90, x: 0, y: 80 * 32, z: 0, yaw: 0, pitch: 0, metadata: vec![(16, MetaValue::Byte(1))] },
        ]);
        t.client.step();
        let world = &t.client.world;
        // The player is there before anyone else.
        assert_eq!(world.entities.iter().map(|e| e.id).collect::<Vec<_>>(), [OWN, 51, 52]);
        let other = world.entity(51).unwrap();
        assert!(other.is_sneaking());
        assert_eq!(other.player().held().map(|s| s.id), Some(276));
        assert!(matches!(&world.entity(52).unwrap().kind, EntityKind::Pig(p) if p.saddled));
        assert!(!world.weather.raining);
        assert_eq!(t.client.stats().get(&2010), Some(&3));
    }

    #[test]
    fn who_gets_off_stays_where_the_server_puts_him() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        let cart = Packet::SpawnObject { entity_id: 60, kind: 10, x: 8 * 32, y: 70 * 32, z: 8 * 32, thrown: (0, [0; 3]) };
        let ride = |vehicle_id| Packet::AttachEntity { entity_id: OWN, vehicle_id };
        let to = |x: f64| Packet::PlayerPositionLook { x, y: 91.62, stance: 90.0, z: 30.5, yaw: 0.0, pitch: 0.0, on_ground: false };
        let place = |t: &Table| { let e = t.client.e().unwrap(); (e.vehicle, e.x, e.z) };
        t.play(vec![cart, ride(60)]);
        assert_eq!(t.client.e().unwrap().vehicle, Some(60));
        t.play(vec![ride(-1), to(30.5)]);
        assert_eq!(place(&t), (None, 30.5, 30.5));
        // The other way round he stands on the cart.
        t.play(vec![ride(60)]);
        t.play(vec![to(40.5), ride(-1)]);
        let cart = t.client.world.entity(60).map(|c| (c.x, c.z)).unwrap();
        assert_eq!(place(&t), (None, cart.0, cart.1));
        // A cart that goes away lets him off in the same manner.
        t.play(vec![ride(60)]);
        t.play(vec![Packet::DestroyEntity { entity_id: 60 }, to(50.5)]);
        assert_eq!(place(&t), (None, 50.5, 30.5));
    }

    #[test]
    fn the_fishing_rod_swings_for_everyone() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        for (item, swings) in [(346, true), (261, false)] {
            t.play(vec![Packet::SetSlot { window_id: 0, slot: 36, item: Some(WireItem::new(item, 1, 0)) }]);
            t.told();
            t.client.use_item();
            t.client.step();
            let told = t.told();
            let used = told.iter().position(|p| matches!(p, Packet::PlayerBlockPlacement { .. })).unwrap();
            let swung = matches!(told[used + 1], Packet::Animation { entity_id: OWN, animation: 1 });
            assert_eq!(swung, swings, "{item}: {told:?}");
        }
    }

    #[test]
    fn the_inventory_opens_over_a_window_that_a_portal_covered() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        let stone = Some(WireItem::new(1, 5, 0));
        t.play(vec![
            Packet::SetSlot { window_id: 0, slot: 36, item: Some(WireItem::new(4, 2, 0)) },
            Packet::OpenWindow { window_id: 5, kind: 0, title: "Chest".into(), slots: 27 },
            Packet::SetSlot { window_id: 5, slot: 1, item: stone },
        ]);
        // The portal closes the screen and tells nobody.
        t.client.close_window();
        t.told();
        t.client.opened_inventory();
        let window = t.client.window();
        assert_eq!((window.slots.len(), window.slots[1]), (45, None));
        assert_eq!(window.slots[36].as_ref().map(|s| s.id), Some(4));
        // Beta still clicks into the chest, but says that it was the inventory.
        t.client.click_window(1, 0, false);
        t.client.step();
        assert!(t.told().iter().any(|p| matches!(p, Packet::WindowClick { window_id: 0, slot: 1, item, .. } if *item == stone)));
        assert_eq!(t.client.window().cursor.as_ref().map(|s| s.id), Some(1));
        // Closing the inventory closes the chest, and then all is well.
        t.client.leave_window();
        t.client.step();
        assert!(t.told().contains(&Packet::CloseWindow { window_id: 5 }));
        t.client.opened_inventory();
        t.client.click_window(36, 0, false);
        assert_eq!(t.client.window().cursor.as_ref().map(|s| s.id), Some(4));
        t.client.step();
        assert!(t.told().iter().any(|p| matches!(p, Packet::WindowClick { window_id: 0, slot: 36, .. })));
    }

    #[test]
    fn a_servers_world_waits_for_no_block() {
        let mut t = Table::joined();
        t.play((-1..=1).flat_map(|x| (-1..=1).map(move |z| Packet::PreChunk { chunk_x: x, chunk_z: z, load: true })).collect());
        t.client.world.schedule_tick(5, 5, 5, 8, 5);
        assert_eq!(t.client.world.scheduled_ticks().len(), 0);
    }

    #[test]
    fn the_player_can_be_moved_like_everyone_else() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        t.told();
        // Beta answers a swing with a swing.
        t.play(vec![Packet::Animation { entity_id: OWN, animation: 1 }]);
        assert!(t.client.e().unwrap().player().swinging);
        t.client.step();
        assert!(t.told().contains(&Packet::Animation { entity_id: OWN, animation: 1 }));
        // His eyes sink to his feet, as for all others, and there they stay.
        t.play(vec![Packet::EntityTeleport { entity_id: OWN, x: 320, y: 72 * 32, z: 320, yaw: 0, pitch: 0 }]);
        (0..3).for_each(|_| t.client.step());
        let e = t.client.e().unwrap();
        assert_eq!((e.x, e.z, e.y - e.aabb.min_y), (10.0, 10.0, 0.0));
        t.told();
        t.play(vec![Packet::PlayerPositionLook { x: 8.5, y: 80.0, stance: 0.0, z: 8.5, yaw: 0.0, pitch: 0.0, on_ground: false }]);
        assert!(t.told().iter().any(|p| matches!(p, Packet::PlayerPositionLook { y, stance, .. } if *y == 80.0 && *stance == 80.0)));
        // The empty report glides to the last place as well.
        t.play(vec![Packet::EntityTeleport { entity_id: OWN, x: 320, y: 72 * 32, z: 320, yaw: 0, pitch: 0 }]);
        (0..3).for_each(|_| t.client.step());
        t.place(20.5, 70.0, 20.5);
        t.play(vec![Packet::Entity { entity_id: OWN }, player(51)]);
        assert_eq!(t.client.e().unwrap().living.lerp.steps, 3);
        t.play(vec![Packet::Entity { entity_id: 51 }]);
        assert_eq!(t.client.world.entity(51).unwrap().living.lerp.steps, 3);
    }

    #[test]
    fn a_second_login_starts_over() {
        const NEW: i32 = 9;
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        t.play(vec![item(50), Packet::SetSlot { window_id: 0, slot: 36, item: Some(WireItem::new(4, 2, 0)) }]);
        t.client.hands.out.clear();
        t.play(vec![Packet::Login { protocol_version: NEW, username: String::new(), map_seed: 5, dimension: -1 }, item(OWN)]);
        assert_eq!((t.client.id(), t.client.world.dimension, t.client.world.seed), (NEW, -1, 5));
        let e = t.client.e().unwrap();
        assert!(is_local(e) && e.player().held().is_some_and(|s| s.id == 4));
        assert_eq!(t.client.world.entities.iter().map(|e| e.id).collect::<Vec<_>>(), [NEW, OWN]);
        assert!(t.client.hands.out.contains(&WorldEvent::Open(Screen::Downloading)));
        assert!(!t.client.hands.out.contains(&WorldEvent::CloseScreen));
        t.place(8.5, 70.0, 8.5);
        assert!(t.client.hands.out.contains(&WorldEvent::CloseScreen));
    }

    #[test]
    fn blocks_hold_64_of_a_kind() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        let many = Some(WireItem::new(4, 100, 0));
        for (kind, slots, limit) in [(0, 27, 64), (1, 9, 100), (2, 3, 64), (3, 9, 64)] {
            t.play(vec![
                Packet::OpenWindow { window_id: 5, kind, title: String::new(), slots },
                Packet::SetSlot { window_id: 5, slot: 1, item: many },
                Packet::SetSlot { window_id: 0, slot: 36, item: many },
            ]);
            let window = t.client.window();
            let own = window.slots.len() - 36;
            assert_eq!((window.slots[1].unwrap().count, window.slots[own + 27].unwrap().count), (limit, 100), "{kind}");
        }
    }

    #[test]
    fn the_last_words_arrive() {
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        t.told();
        // The client leaves in the middle of a flood that it has not read.
        let mut flood = t.server.try_clone().unwrap();
        let mut bytes = Vec::new();
        (0..60_000).for_each(|_| Packet::Chat { message: "x".repeat(50) }.encode(&mut bytes).unwrap());
        let writer = std::thread::spawn(move || drop(flood.write_all(&bytes)));
        std::thread::sleep(Duration::from_millis(200));
        let Table { mut client, mut server } = t;
        client.chat("bye");
        let _ = client.close(&mut |_| {});
        drop(client);
        std::thread::sleep(Duration::from_millis(500));
        let (mut decoder, mut part, mut told) = (StreamDecoder::new(Side::Server), [0; 4096], Vec::new());
        server.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        while let Ok(n @ 1..) = server.read(&mut part) {
            decoder.feed(&part[..n]);
            told.extend(std::iter::from_fn(|| decoder.next_packet().unwrap()));
        }
        writer.join().unwrap();
        assert!(told.contains(&Packet::Chat { message: "bye".into() }), "{told:?}");
        assert_eq!(told.last(), Some(&Packet::Disconnect { reason: "Quitting".into() }));
    }

    #[test]
    fn beds_and_riders_that_make_no_sense_change_nothing() {
        let mut t = Table::joined();
        let bed = |in_bed| Packet::UseBed { entity_id: OWN, in_bed, x: 0, y: 64, z: 0 };
        t.play(vec![item(50), bed(1), Packet::AttachEntity { entity_id: 98, vehicle_id: 50 }]);
        assert!(!t.client.e().unwrap().player().sleeping);
        assert_eq!(t.client.world.entity(50).unwrap().rider, None);
        t.play(vec![bed(0)]);
        assert!(t.client.e().unwrap().player().sleeping);
    }

    #[test]
    fn announcing_a_chunk_again_blanks_it() {
        let mut t = Table::joined();
        let load = Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true };
        t.play(vec![load.clone(), map(0, 0, 0, 15, 54)]);
        assert_eq!(t.client.world.get_block(3, 4, 5), Some(54));
        assert!(t.client.world.tile_entities.get(&(3, 4, 5)).is_some());
        t.play(vec![load]);
        assert_eq!(t.client.world.get_block(3, 4, 5), Some(0));
        assert!(t.client.world.tile_entities.is_empty());
    }

    #[test]
    fn entities_move_where_no_chunk_is() {
        let mut t = Table::joined();
        let start = t.client.e().unwrap().y;
        t.play(vec![item(50)]);
        for _ in 0..10 {
            t.client.step();
        }
        assert!(t.client.world.entity(50).unwrap().y < 80.0);
        // The player falls while the terrain comes, until the server says where he is.
        assert!(t.client.e().unwrap().y < start && !t.client.placed);
        t.play(vec![Packet::PlayerPositionLook { x: 8.5, y: 71.62, stance: 70.0, z: 8.5, yaw: 0.0, pitch: 0.0, on_ground: false }]);
        let e = t.client.e().unwrap();
        assert!(t.client.placed && (e.x, e.z) == (8.5, 8.5) && (e.y - 71.62).abs() < 0.01, "{} {} {}", e.x, e.y, e.z);
        // Its chunk goes away, and it is back in the next tick but one at the latest.
        t.play(vec![Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }, Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: false }]);
        t.client.step();
        t.client.step();
        assert!(t.client.world.entity(50).is_some());
    }

    #[test]
    fn the_server_writes_on_the_sign_that_the_player_writes() {
        let mut t = Table::joined();
        let sign = |text: &str| Packet::UpdateSign { x: 3, y: 70, z: 4, lines: [text.into(), String::new(), String::new(), String::new()] };
        t.play(vec![
            Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true },
            Packet::BlockChange { x: 3, y: 70, z: 4, block_type: 63, block_metadata: 0 },
        ]);
        t.place(8.5, 70.0, 8.5);
        assert!(t.client.sign_text().is_none());
        t.client.with_player(|e, _| e.player_mut().editing_sign = Some((3, 70, 4)));
        t.client.follow();
        t.client.type_sign(["mine".into(), "too".into(), String::new(), String::new()]);
        t.play(vec![sign("yours")]);
        let lines = t.client.sign_text().unwrap();
        assert_eq!(lines, ["yours", "", "", ""]);
        t.told();
        t.client.finish_sign(lines);
        t.client.step();
        assert!(t.told().contains(&sign("yours")));
        assert!(t.client.sign_text().is_none());
    }

    #[test]
    fn no_place_is_too_far_away() {
        let mut t = Table::joined();
        let ends = [i32::MIN, i32::MIN + 5, i32::MIN >> 4, -1, i32::MAX >> 4, i32::MAX - 5, i32::MAX];
        let began = Instant::now();
        for a in ends {
            for b in ends {
                t.play(vec![
                    Packet::PreChunk { chunk_x: a, chunk_z: b, load: true },
                    map(a, 0, b, 15, 54),
                    map(a, i16::MIN, b, 7, 54),
                    map(a, i16::MAX, b, 7, 54),
                    Packet::MultiBlockChange { chunk_x: a, chunk_z: b, records: vec![] },
                    Packet::BlockChange { x: a, y: 255, z: b, block_type: 54, block_metadata: 0 },
                    Packet::BlockChange { x: a, y: 1, z: b, block_type: 50, block_metadata: 0 },
                    Packet::UpdateSign { x: a, y: 1, z: b, lines: Default::default() },
                    Packet::PreChunk { chunk_x: a, chunk_z: b, load: false },
                ]);
                t.client.hands.out.iter().for_each(|e| if let WorldEvent::Disconnected { reason, .. } = e { panic!("{reason}") });
            }
        }
        assert!(began.elapsed() < Duration::from_secs(60), "{:?}", began.elapsed());
    }

    #[test]
    fn the_player_reports_his_fall_before_he_has_a_place() {
        let mut t = Table::joined();
        // His first turn is skipped, for he came into a chunk that is not there. That was in the tick of the login,
        // whose packet came before the world's turn. In the second he hangs still.
        assert!(!t.told().iter().any(|p| matches!(p, Packet::PlayerPosition { .. } | Packet::PlayerPositionLook { .. })));
        t.client.step();
        assert!(matches!(t.told()[..], [Packet::PlayerPositionLook { x: 8.5, y: 65.0, z: 8.5, .. }]));
        for _ in 0..40 {
            t.client.step();
        }
        let told = t.told();
        assert_eq!(told.iter().filter(|p| matches!(p, Packet::KeepAlive {})).count(), 2);
        let heights: Vec<f64> = told
            .iter()
            .filter_map(|p| match p {
                Packet::PlayerPosition { y, stance, .. } | Packet::PlayerPositionLook { y, stance, .. } => {
                    assert!((stance - y - 1.62).abs() < 1e-6);
                    Some(*y)
                }
                _ => None,
            })
            .collect();
        assert_eq!(heights.len(), 40, "{told:?}");
        assert!(heights.windows(2).all(|h| h[1] < h[0]), "{heights:?}");
        // The answer to the first place, and no more signs of life from then on.
        t.place(8.5, 70.0, 8.5);
        assert!(t.told().iter().any(|p| matches!(p, Packet::PlayerPositionLook { x, y, .. } if *x == 8.5 && (y - 70.0).abs() < 1e-6)));
        for _ in 0..40 {
            t.client.step();
        }
        assert!(!t.told().contains(&Packet::KeepAlive {}));
        // The dead say nothing once they are gone.
        t.play(vec![Packet::UpdateHealth { health: 0 }]);
        for _ in 0..30 {
            t.client.step();
        }
        t.told();
        for _ in 0..30 {
            t.client.step();
        }
        assert_eq!(t.told(), vec![]);
    }

    #[test]
    fn a_portal_closes_the_screen_in_every_tick() {
        const PORTAL: u8 = 90;
        let mut t = Table::joined();
        t.play(vec![Packet::PreChunk { chunk_x: 0, chunk_z: 0, load: true }, map(0, 0, 0, 15, 1), map(0, 16, 0, 15, PORTAL)]);
        // A portal does nothing in the first second of a life, nor to someone who never left it.
        t.place(8.5, 40.0, 8.5);
        for _ in 0..25 {
            t.place(8.5, 40.0, 8.5);
        }
        assert!(!t.closes_screen());
        t.place(8.5, 16.0, 8.5);
        t.closes_screen();
        // Filling up takes 80 ticks. The server decides about the journey, and until then it goes on.
        for tick in 0..120 {
            assert!(t.closes_screen(), "tick {tick}");
        }
        assert_eq!(t.client.e().unwrap().player().portal.charge, 1.0);
        t.place(8.5, 40.0, 8.5);
        t.closes_screen();
        assert!(!t.closes_screen());
    }

    #[test]
    fn a_tick_takes_101_packets() {
        let counts = |t: &mut Table| {
            let before = t.client.hands.out.len();
            t.play((0..450).map(|n| Packet::Chat { message: n.to_string() }).collect());
            [(); 5].map(|()| {
                let heard = t.client.hands.out[before..].iter().filter(|e| matches!(e, WorldEvent::Chat(_))).count();
                t.client.step();
                heard
            })
        };
        // While the terrain is downloaded, the screen and the world both read.
        let mut t = Table::joined();
        assert_eq!((PACKETS_PER_TICK, counts(&mut t)), (101, [202, 404, 450, 450, 450]));
        t.place(8.5, 70.0, 8.5);
        assert_eq!(counts(&mut t), [101, 202, 303, 404, 450]);
    }

    #[test]
    fn silence_ends_the_connection_sooner_while_waiting() {
        let last = |t: &mut Table| (1..=1300).find(|_| {
            t.client.step();
            t.over()
        });
        // 1201 readings without a packet. The tick of the last packet had one of them already.
        let mut t = Table::joined();
        assert_eq!(last(&mut t), Some(600));
        let mut t = Table::joined();
        t.place(8.5, 70.0, 8.5);
        assert_eq!(last(&mut t), Some(1200));
    }

    #[test]
    fn a_slow_loader_forgets_ticks_instead_of_catching_up() {
        let Table { client, server: _server } = Table::joined();
        let before = client.net.time;
        let began = Instant::now();
        let mut loader = RemoteLoader {
            dial: channel().1, session: Some(Box::new(client)), username: "Player".into(),
            records: Rc::new(RefCell::new(Records::in_memory())), next_tick: began - Duration::from_secs(5),
        };
        assert!(matches!(loader.poll(), LoadStep::Working(_)));
        // The clock counts the ticks. 100 were due.
        assert_eq!(loader.session.as_ref().unwrap().net.time - before, 10);
        assert!(loader.next_tick >= began);
    }

    #[test]
    fn an_endless_list_of_entity_values_ends_the_connection() {
        let mut t = Table::joined();
        let values = |count| vec![(0, MetaValue::Byte(0)); count];
        t.play(vec![Packet::EntityMetadata { entity_id: 50, metadata: values(256) }]);
        assert!(!t.over());
        t.play(vec![Packet::EntityMetadata { entity_id: 50, metadata: values(257) }]);
        assert!(t.over());
    }
}
