//! What a player's packets do.

use crate::player::Digging;
use crate::server::Server;
use crate::worlds::{block_packet, Pos};
use melon_core::entity::{any_block, living, obstacles, player as body, using, Entity, FLAG_SNEAKING};
use melon_core::events::Event;
use melon_core::log_info;
use melon_core::net::chat::{is_allowed, SECTION};
use melon_core::net::wire::{units, WireItem};
use melon_core::packets::Packet;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;

const MAX_COORDINATE: f64 = 3.2e7;
/// The longest way that one movement packet may go.
const MAX_STEP: f64 = 10.0;
const TOO_QUICK: &str = "You moved too quickly :( (Hacking?)";
/// How far a body may stick into a block before it counts.
const SKIN: f64 = 0.0625;

/// Movement packet with the parts that it carries.
struct Move {
    /// x, feet, eyes, z.
    place: Option<[f64; 4]>,
    look: Option<(f32, f32)>,
    on_ground: bool,
}

/// What the server thinks of a step.
enum Verdict {
    Fine,
    /// Something else moved the player meanwhile.
    Overtaken,
    /// The step ends here, off the ground, without a fall.
    Floating,
    /// Go back and look this way.
    Back([f64; 3]),
    Kick(&'static str),
}

/// The block next to `at` on the given face.
fn beside((x, y, z): Pos, face: u8) -> Pos {
    let (dx, dy, dz) = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)][face as usize % 6];
    (x.wrapping_add(dx), y.wrapping_add(dy), z.wrapping_add(dz))
}

fn is_clear(e: &Entity, world: &World) -> bool {
    obstacles(world, e, &e.aabb.contract(SKIN, SKIN, SKIN)).is_empty()
}

/// Let the player's own tick run, then replay the step that the client reports and compare.
fn take_step(e: &mut Entity, world: &mut World, step: &Move, portals: bool, may_fly: bool) -> Verdict {
    let start = [e.x, e.y, e.z];
    let mut goal = start;
    if let Some([x, y, stance, z]) = step.place {
        if !(0.1..=1.65).contains(&(stance - y)) {
            log_info!("server", "{} had an illegal stance: {}", e.player().name, stance - y);
            return Verdict::Kick("Illegal stance");
        }
        if x.abs() > MAX_COORDINATE || z.abs() > MAX_COORDINATE {
            return Verdict::Kick("Illegal position");
        }
        goal = [x, y, z];
    }
    let (yaw, pitch) = step.look.unwrap_or((e.yaw, e.pitch));
    let before = (e.vehicle, e.is_sleeping());
    body::tick_served(e, world, portals);
    if (e.vehicle, e.is_sleeping()) != before || e.player().wants_travel {
        return Verdict::Overtaken;
    }
    e.place_exactly(start[0], start[1], start[2], yaw, pitch);
    let wanted: [f64; 3] = std::array::from_fn(|k| goal[k] - start[k]);
    if wanted.iter().map(|d| d * d).sum::<f64>() > MAX_STEP * MAX_STEP {
        log_info!("server", "{} moved too quickly!", e.player().name);
        return Verdict::Kick(TOO_QUICK);
    }
    let was_clear = is_clear(e, world);
    e.move_entity(world, wanted[0], wanted[1], wanted[2]);
    // The height is not compared: jumps and steps differ too much between the two ends.
    let strayed = (goal[0] - e.x).powi(2) + (goal[2] - e.z).powi(2) > 0.0625;
    if strayed {
        log_info!("server", "{} moved wrongly!", e.player().name);
    }
    e.place_exactly(goal[0], goal[1], goal[2], yaw, pitch);
    if was_clear && (strayed || !is_clear(e, world)) {
        return Verdict::Back(start);
    }
    let below = e.aabb.expand(SKIN, SKIN, SKIN).stretch(0.0, -0.55, 0.0);
    let floats = !may_fly && !any_block(world, &below, |id, _, _| id != 0);
    e.on_ground = step.on_ground;
    e.track_fall(world, wanted[1]);
    if !floats { Verdict::Fine } else if wanted[1] >= -0.03125 { Verdict::Floating } else { Verdict::Overtaken }
}

impl Server {
    pub(crate) fn handle(&mut self, i: usize, packet: Packet) {
        let is_dead = self.is_dead(i);
        match packet {
            Packet::PlayerOnGround { on_ground } => self.movement(i, Move { place: None, look: None, on_ground }),
            Packet::PlayerPosition { x, y, stance, z, on_ground } => {
                self.movement(i, Move { place: Some([x, y, stance, z]), look: None, on_ground })
            }
            Packet::PlayerLook { yaw, pitch, on_ground } => {
                self.movement(i, Move { place: None, look: Some((yaw, pitch)), on_ground })
            }
            Packet::PlayerPositionLook { x, y, stance, z, yaw, pitch, on_ground } => {
                self.movement(i, Move { place: Some([x, y, stance, z]), look: Some((yaw, pitch)), on_ground })
            }
            Packet::Chat { message } => self.chat(i, &message),
            Packet::Respawn { .. } if is_dead => self.respawn(i),
            Packet::Disconnect { .. } => self.players[i].leaving = Some("lost connection: Quitting".into()),
            Packet::Transaction { window_id, action, .. } => {
                let refused = &mut self.players[i].refused;
                if *refused == Some((window_id, action)) {
                    *refused = None;
                }
            }
            Packet::CloseWindow { .. } => self.close_window(i),
            Packet::HoldingChange { slot_id } => match slot_id {
                0..=8 => {
                    self.act(i, |e, _| e.player_mut().inventory.selected = slot_id as usize);
                }
                _ => log_info!("server", "{} tried to set an invalid carried item", self.players[i].name),
            },
            // Nothing below works for the dead.
            _ if is_dead => {}
            Packet::PlayerDigging { status, x, y, z, face } => self.dig(i, status, (x, y as i32, z), face),
            Packet::PlayerBlockPlacement { x, y, z, direction, item } => self.place(i, (x, y as i32, z), direction, item),
            Packet::UseEntity { target_id, attack, .. } => self.use_entity(i, target_id, attack == 1),
            Packet::Animation { animation: 1, .. } => {
                self.act(i, |e, world| {
                    if !e.player().swinging {
                        body::swing_arm(e);
                        world.events.push(Event::EntityAnimation { id: e.id, animation: 1 });
                    }
                });
            }
            Packet::EntityAction { action, .. } => match action {
                1 | 2 => {
                    self.act(i, |e, _| e.set_flag(FLAG_SNEAKING, action == 1));
                }
                3 => {
                    self.act(i, |e, world| if e.is_sleeping() { body::wake_up(e, world, false, true) });
                }
                _ => {}
            },
            Packet::WindowClick { window_id, slot, button, action, shift, item } => {
                self.click(i, window_id, slot, button, action, shift, item)
            }
            Packet::UpdateSign { x, y, z, lines } => self.write_sign(i, (x, y as i32, z), lines),
            // KeepAlive, a repeated login and the unused input packet.
            _ => {}
        }
    }

    // Movement

    fn movement(&mut self, i: usize, mut step: Move) {
        let numbers = step.place.into_iter().flatten().chain(step.look.into_iter().flat_map(|(a, b)| [a as f64, b as f64]));
        if !numbers.into_iter().all(f64::is_finite) {
            self.kick(i, "Illegal position");
            return;
        }
        let seat = &mut self.players[i];
        if let Some(goal) = seat.teleport {
            let arrived = step.place.is_some_and(|[x, y, _, z]| x == goal[0] && z == goal[2] && (y - goal[1]).powi(2) < 0.01);
            if !arrived {
                return;
            }
            seat.teleport = None;
        }
        // A rider reports where he steers in the place of a position.
        let steering = step.place.take_if(|p| p[1] == -999.0 && p[2] == -999.0);
        if steering.is_some_and(|p| p[0].hypot(p[3]) > MAX_STEP) {
            // The search for walls on the way would never end.
            log_info!("server", "{} steered too quickly!", self.players[i].name);
            self.kick(i, TOO_QUICK);
            return;
        }
        let portals = self.properties.flag("allow-nether");
        let may_fly = self.properties.flag("allow-flight");
        let Some((vehicle, asleep)) = self.entity(i).map(|e| (e.vehicle, e.is_sleeping())) else { return };
        if let Some(vehicle) = vehicle {
            self.ride(i, vehicle, steering.map_or((0.0, 0.0), |p| (p[0], p[3])), &step, portals);
        } else if asleep {
            self.act(i, |e, world| {
                let (x, y, z) = (e.x, e.y, e.z);
                body::tick_served(e, world, portals);
                if e.is_sleeping() {
                    e.place_exactly(x, y, z, e.yaw, e.pitch);
                }
            });
        } else {
            let verdict = self.act(i, |e, world| take_step(e, world, &step, portals, may_fly));
            let seat = &mut self.players[i];
            match verdict {
                None | Some(Verdict::Overtaken) => {}
                Some(Verdict::Fine) => seat.floating_ticks = 0,
                Some(Verdict::Floating) => {
                    seat.floating_ticks += 1;
                    if seat.floating_ticks > 80 {
                        log_info!("server", "{} was kicked for floating too long!", seat.name);
                        self.kick(i, "Flying is not enabled on this server");
                        return;
                    }
                }
                Some(Verdict::Back(to)) => {
                    let (yaw, pitch) = self.entity(i).map_or((0.0, 0.0), |e| (e.yaw, e.pitch));
                    self.teleport(i, to, yaw, pitch);
                }
                Some(Verdict::Kick(reason)) => {
                    self.kick(i, reason);
                    return;
                }
            }
        }
        // File the body under the chunk it is in now.
        let id = self.players[i].id;
        self.act_in_world(i, |world| world.tick_entity(id, false));
        self.update_view(i);
        self.after_move(i);
    }

    /// The vehicle moves in its rider's tick.
    fn ride(&mut self, i: usize, vehicle: i32, (dx, dz): (f64, f64), step: &Move, portals: bool) {
        let id = self.players[i].id;
        let sit = move |e: &mut Entity, world: &mut World| {
            if let Some(v) = e.vehicle.and_then(|v| world.entity(v)) {
                v.behavior().seat_rider(v, e);
            }
        };
        self.act_in_world(i, |world| {
            world.with_entity(id, |e, world| {
                sit(e, world);
                let (yaw, pitch) = step.look.unwrap_or((e.yaw, e.pitch));
                let (x, y, z) = (e.x, e.y, e.z);
                e.on_ground = step.on_ground;
                body::tick_served(e, world, portals);
                if e.vehicle.is_none() {
                    return;
                }
                e.move_entity(world, dx, 0.0, dz);
                e.place_exactly(x, y, z, yaw, pitch);
                (e.motion_x, e.motion_z) = (dx, dz);
            });
            if world.entity(id).is_some_and(|e| e.vehicle == Some(vehicle)) {
                world.tick_entity(vehicle, true);
                world.with_entity(id, sit);
            }
        });
    }

    // Blocks

    /// Whether the player may change blocks this close to the spawn.
    fn may_build(&self, i: usize, at: Pos) -> bool {
        let player = &self.players[i];
        let world = self.worlds.world(player.world);
        let (x, _, z) = world.spawn;
        let distance = (at.0 as i64 - x as i64).abs().max((at.2 as i64 - z as i64).abs());
        world.dimension != 0 || distance > self.properties.number("spawn-protection") || self.ops.contains(&player.name)
    }

    fn resend(&mut self, i: usize, at: Pos) {
        let player = &mut self.players[i];
        if (0..128).contains(&at.1) {
            player.send(block_packet(self.worlds.world(player.world), at));
        }
    }

    fn block(&self, i: usize, at: Pos) -> u8 {
        self.worlds.world(self.players[i].world).block_id(at.0, at.1, at.2)
    }

    /// Share of the block that one tick of digging takes off.
    fn dig_strength(&self, i: usize, at: Pos) -> f32 {
        let id = self.block(i, at);
        self.entity(i).map_or(0.0, |e| body::dig_strength(e, self.worlds.world(self.players[i].world), id))
    }

    fn dig(&mut self, i: usize, status: u8, at: Pos, face: u8) {
        if status == 4 {
            self.act(i, body::throw_held_item);
            return;
        }
        if self.players[i].block_distance_squared(at) > 36.0 || !(0..128).contains(&at.1) {
            return;
        }
        match status {
            0 if !self.may_build(i, at) => self.resend(i, at),
            0 => {
                let id = self.block(i, at);
                self.act(i, |e, world| body::start_digging(e, world, at, face));
                let left = self.block(i, at);
                if left != 0 {
                    self.players[i].digging = Some(Digging { at, started: self.ticks, waiting: false });
                } else if id != 0 {
                    self.resend(i, at);
                }
            }
            2 => {
                let speed = self.dig_strength(i, at);
                let ticks = self.ticks;
                if let Some(digging) = self.players[i].digging.as_mut().filter(|d| d.at == at) {
                    // The client may be a little ahead of us.
                    if speed * (ticks - digging.started + 1) as f32 >= 0.7 {
                        self.break_block(i, at);
                    } else {
                        digging.waiting = true;
                    }
                }
                if self.block(i, at) != 0 {
                    self.resend(i, at);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn finish_delayed_dig(&mut self, i: usize) {
        let Some(digging) = self.players[i].digging.as_ref().filter(|d| d.waiting) else { return };
        let (at, age) = (digging.at, self.ticks - digging.started + 1);
        if self.block(i, at) == 0 {
            self.players[i].digging = None;
        } else if self.dig_strength(i, at) * age as f32 >= 1.0 {
            self.break_block(i, at);
        }
    }

    fn break_block(&mut self, i: usize, at: Pos) {
        self.players[i].digging = None;
        self.act(i, |e, world| body::break_block(e, world, at));
        self.resend(i, at);
    }

    fn held(&self, i: usize) -> Option<WireItem> {
        self.entity(i).and_then(|e| e.player().held()).map(Into::into)
    }

    fn place(&mut self, i: usize, at: Pos, face: u8, client_item: Option<WireItem>) {
        let id = self.players[i].id;
        if face == 255 {
            if self.held(i).is_none() {
                return;
            }
            self.act_in_world(i, |world| using::use_item(world, id));
        } else if face < 6 {
            let near = self.players[i].block_distance_squared(at) < 64.0;
            if near && self.players[i].teleport.is_none() && self.may_build(i, at) {
                self.act_in_world(i, |world| using::use_block(world, id, at, face));
            }
            self.resend(i, at);
            self.resend(i, beside(at, face));
        }
        // The client did the same to its own inventory, so only a difference in the hand is worth a packet.
        self.sync_window(i, true);
        let held = self.held(i);
        if held != client_item {
            let Some(e) = self.entity(i) else { return };
            let selected = e.player().inventory.selected;
            let own = e.player().window.as_ref().map_or(9, |w| w.slots.own_slots());
            let player = &mut self.players[i];
            player.send(Packet::SetSlot { window_id: player.window, slot: (own + 27 + selected) as i16, item: held });
        }
    }

    fn write_sign(&mut self, i: usize, at: Pos, lines: [String; 4]) {
        let name = self.players[i].name.clone();
        self.act_in_world(i, |world| {
            if !world.has_chunk(at.0 >> 4, at.2 >> 4) {
                return;
            }
            let Some(TileEntity::Sign(sign)) = world.tile_entity_mut(at.0, at.1, at.2) else { return };
            if !sign.editable {
                log_info!("server", "Player {name} just tried to change non-editable sign");
                return;
            }
            sign.lines = lines.map(|line| if line.chars().all(is_allowed) { line } else { "!?".into() });
            if let Some(chunk) = world.chunks.get_mut(&(at.0 >> 4, at.2 >> 4)) {
                chunk.modified = true;
            }
            // A changed block brings its text along.
            world.mark_block_changed(at.0, at.1, at.2);
        });
        self.act(i, |e, _| e.player_mut().editing_sign = None);
    }

    // Entities

    fn use_entity(&mut self, i: usize, target: i32, attack: bool) {
        self.act(i, |e, world| {
            let near = world.entity(target).is_some_and(|t| e.distance_sq(t.x, t.y, t.z) < 36.0);
            if target == e.id || !near || !living::can_see(e, world, target) {
                return;
            }
            if attack {
                body::attack(e, world, target);
            } else {
                body::interact(e, world, target);
            }
        });
    }

    // Windows

    /// The client closed its window. What lay in it loosely drops.
    fn close_window(&mut self, i: usize) {
        let id = self.players[i].id;
        let index = self.players[i].world;
        self.worlds.with(index, |world| world.with_entity(id, |e, world| using::close_window(world, e)));
        self.follow_window(i, true);
        self.settle(index, Some(i));
    }

    #[allow(clippy::too_many_arguments)]
    fn click(&mut self, i: usize, id: i8, slot: i16, button: i8, action: i16, shift: bool, proof: Option<WireItem>) {
        let slots = self.entity(i).and_then(|e| e.player().window.as_ref()).map_or(0, |w| w.slots.slot_count() as i16);
        let player_window = self.players[i].window;
        if player_window != id || self.players[i].refused.is_some_and(|(window, _)| window == id) {
            return;
        }
        if !(0..slots).contains(&slot) && slot != -999 {
            return;
        }
        let result = self.act(i, |e, world| using::click_window(world, e, slot as i32, button as u8, shift)).flatten();
        let accepted = result.map(WireItem::from) == proof;
        self.players[i].send(Packet::Transaction { window_id: id, action, accepted });
        if accepted {
            // The client predicted the same, so it needs no slot updates.
            self.sync_window(i, true);
        } else {
            self.players[i].refused = Some((id, action));
            let seat = &mut self.players[i];
            self.worlds.with(seat.world, |world| world.with_entity(seat.id, |e, world| seat.send_window(e, world)));
        }
    }

    // Chat

    fn chat(&mut self, i: usize, message: &str) {
        if units(message).count() > 100 {
            self.kick(i, "Chat message too long");
            return;
        }
        let message = message.trim();
        if !message.chars().all(is_allowed) {
            self.kick(i, "Illegal characters in chat");
            return;
        }
        if message.starts_with('/') {
            self.slash_command(i, message);
        } else if !message.is_empty() {
            let line = format!("<{}> {message}", self.players[i].name);
            log_info!("server", "{line}");
            self.broadcast(&line);
        }
    }

    fn slash_command(&mut self, i: usize, message: &str) {
        let name = self.players[i].name.clone();
        let (command, rest) = message.split_once(' ').unwrap_or((message, ""));
        match command.to_lowercase().as_str() {
            "/me" => {
                let line = format!("* {name} {}", rest.trim());
                log_info!("server", "{line}");
                self.broadcast(&line);
            }
            "/kill" => {
                self.act(i, |e, world| e.hurt(world, None, 1000));
            },
            "/tell" => {
                let Some((target, text)) = rest.trim().split_once(' ') else { return };
                let line = format!("{SECTION}7{name} whispers {text}");
                log_info!("server", "{line} to {target}");
                match self.find_player(target) {
                    Some(t) => self.players[t].tell(&line),
                    None => self.players[i].tell(&format!("{SECTION}cThere's no player by that name online.")),
                }
            }
            _ if self.ops.contains(&name) => {
                log_info!("server", "{name} issued server command: {}", &message[1..]);
                self.command(Some(i), &message[1..]);
            }
            _ => log_info!("server", "{name} tried command: {}", &message[1..]),
        }
    }
}
