//! What a player's packets do.

use crate::player::{Digging, OpenWindow};
use crate::server::{block_packet, Server};
use melon_core::net::adapter::{items, offset, Activation, Pos, Tile};
use melon_core::net::chat::{is_allowed, SECTION};
use melon_core::net::geom::move_box;
use melon_core::net::region::WORLD_HEIGHT;
use melon_core::net::window::WindowKind;
use melon_core::net::wire::{units, WireItem};
use melon_core::packets::Packet;
use melon_core::log_info;

const MAX_COORDINATE: f64 = 3.2e7;

/// Movement packet with the parts that it carries.
struct Move {
    /// x, feet, eyes, z.
    place: Option<[f64; 4]>,
    look: Option<(f32, f32)>,
    on_ground: bool,
}

impl Server {
    pub(crate) fn handle(&mut self, i: usize, packet: Packet) {
        let is_dead = self.players[i].is_dead();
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
                let player = &mut self.players[i];
                let window = player.open.as_mut().unwrap_or(&mut player.base);
                if window.id == window_id && window.refused == Some(action) {
                    window.refused = None;
                }
            }
            Packet::CloseWindow { .. } => self.drop_window(i),
            Packet::HoldingChange { slot_id } => match slot_id {
                0..=8 => self.players[i].held = slot_id as usize,
                _ => log_info!("server", "{} tried to set an invalid carried item", self.players[i].name),
            },
            // Nothing below works for the dead.
            _ if is_dead => {}
            Packet::PlayerDigging { status, x, y, z, face } => self.dig(i, status, (x, y as i32, z), face),
            Packet::PlayerBlockPlacement { x, y, z, direction, item } => self.place(i, (x, y as i32, z), direction, item),
            Packet::UseEntity { target_id, attack, .. } => {
                if attack == 1 {
                    self.attack(i, target_id);
                }
            }
            Packet::Animation { animation: 1, .. } => {
                let player = &self.players[i];
                let packet = Packet::Animation { entity_id: player.id, animation: 1 };
                self.dimensions[player.world].tracker.send(player.id, packet, &mut self.outbox);
            }
            Packet::EntityAction { action, .. } => match action {
                1 => self.players[i].sneaking = true,
                2 => self.players[i].sneaking = false,
                3 => self.wake(i, true),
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
        self.players[i].moves_this_tick += 1;
        // -999 marks a look-only packet of a rider.
        if step.place.is_some_and(|p| p[1] == -999.0 && p[2] == -999.0) {
            step.place = None;
        }
        let numbers = step.place.into_iter().flatten().chain(step.look.into_iter().flat_map(|(a, b)| [a as f64, b as f64]));
        if !numbers.into_iter().all(f64::is_finite) {
            self.kick(i, "Illegal position");
            return;
        }
        let ticks = self.ticks;
        let allow_flight = self.properties.flag("allow-flight");
        let player = &mut self.players[i];
        let world = &self.dimensions[player.world].world;
        if player.is_dead() {
            return;
        }
        if let Some(goal) = player.teleport {
            let arrived = step.place.is_some_and(|[x, y, _, z]| x == goal[0] && z == goal[2] && (y - goal[1]).powi(2) < 0.01);
            if arrived {
                player.teleport = None;
            } else {
                // The answer got lost or the client is still loading.
                if ticks % 20 == 0 {
                    let (yaw, pitch) = (player.yaw, player.pitch);
                    self.teleport(i, goal, yaw, pitch);
                }
                return;
            }
        }
        if player.sleeping.is_some() {
            return;
        }
        let start = player.pos;
        let mut goal = start;
        if let Some([x, y, stance, z]) = step.place {
            if !(0.1..=1.65).contains(&(stance - y)) {
                log_info!("server", "{} had an illegal stance: {}", player.name, stance - y);
                self.kick(i, "Illegal stance");
                return;
            }
            if x.abs() > MAX_COORDINATE || z.abs() > MAX_COORDINATE {
                self.kick(i, "Illegal position");
                return;
            }
            goal = [x, y, z];
        }
        if let Some((yaw, pitch)) = step.look {
            (player.yaw, player.pitch) = (yaw, pitch);
        }
        if player.distance_squared(goal) > 100.0 {
            log_info!("server", "{} moved too quickly!", player.name);
            self.kick(i, "You moved too quickly :( (Hacking?)");
            return;
        }

        // Replay the step and compare.
        let wanted: [f64; 3] = std::array::from_fn(|k| goal[k] - start[k]);
        let was_free = world.collision_boxes(&player.body().grown(-0.0625)).is_empty();
        let replay = move_box(player.body(), wanted, player.on_ground, player.sneaking, 0.5, |area| world.collision_boxes(area));
        let end = replay.shape.feet();
        // The height is not compared: jumps and steps differ too much between the two ends.
        let error = (goal[0] - end[0]).powi(2) + (goal[2] - end[2]).powi(2);
        let strayed = error > 0.0625;
        if strayed {
            log_info!("server", "{} moved wrongly!", player.name);
        }
        player.pos = goal;
        let is_free = world.collision_boxes(&player.body().grown(-0.0625)).is_empty();
        if was_free && (strayed || !is_free) {
            let (yaw, pitch) = (player.yaw, player.pitch);
            self.teleport(i, start, yaw, pitch);
            return;
        }
        let below = player.body().grown(0.0625).swept([0.0, -0.55, 0.0]);
        if allow_flight || world.has_blocks(&below) {
            player.floating_ticks = 0;
        } else if wanted[1] >= -0.03125 {
            player.floating_ticks += 1;
            if player.floating_ticks > 80 {
                log_info!("server", "{} was kicked for floating too long!", player.name);
                self.kick(i, "Flying is not enabled on this server");
                return;
            }
        }
        player.on_ground = step.on_ground;
        let mut fall = 0.0;
        if step.on_ground {
            fall = std::mem::take(&mut player.fall_distance);
        } else if wanted[1] < 0.0 {
            player.fall_distance -= wanted[1] as f32;
        }
        self.hurt(i, (fall - 3.0).ceil() as i32, None);
    }

    // Blocks

    /// Whether the player may change blocks this close to the spawn.
    fn may_build(&self, i: usize, at: Pos) -> bool {
        let player = &self.players[i];
        let world = &self.dimensions[player.world].world;
        let (x, _, z) = world.level.spawn;
        let distance = (at.0 - x).abs().max((at.2 - z).abs()) as i64;
        world.dimension != 0 || distance > self.properties.number("spawn-protection") || self.ops.contains(&player.name)
    }

    fn resend(&mut self, i: usize, at: Pos) {
        let player = &mut self.players[i];
        if (0..WORLD_HEIGHT).contains(&at.1) {
            player.send(block_packet(&self.dimensions[player.world].world, at));
        }
    }

    fn mining_speed(&self, i: usize, at: Pos) -> f32 {
        let player = &self.players[i];
        let world = &self.dimensions[player.world].world;
        let eye = player.eyes().map(|v| v.floor() as i32);
        let in_water = matches!(world.block((eye[0], eye[1], eye[2])).0, 8 | 9);
        world.mining_speed(at, &player.actor(), in_water)
    }

    fn dig(&mut self, i: usize, status: u8, at: Pos, face: u8) {
        if status == 4 {
            let player = &mut self.players[i];
            if let Some(item) = items::split(&mut player.inventory[player.held], 1) {
                self.throw(i, item, false);
            }
            return;
        }
        if self.players[i].block_distance_squared(at) > 36.0 || !(0..WORLD_HEIGHT).contains(&at.1) {
            return;
        }
        let is_air = |s: &Self| s.dimensions[s.players[i].world].world.block(at).0 == 0;
        match status {
            0 if !self.may_build(i, at) => self.resend(i, at),
            0 => {
                let world = self.players[i].world;
                self.dimensions[world].world.punch(at, face);
                if is_air(self) {
                    return;
                }
                if self.mining_speed(i, at) >= 1.0 {
                    self.break_block(i, at);
                } else {
                    self.players[i].digging = Some(Digging { at, started: self.ticks, waiting: false });
                }
            }
            2 => {
                let speed = self.mining_speed(i, at);
                let ticks = self.ticks;
                if let Some(digging) = self.players[i].digging.as_mut().filter(|d| d.at == at) {
                    // The client may be a little ahead of us.
                    if speed * (ticks - digging.started + 1) as f32 >= 0.7 {
                        self.break_block(i, at);
                    } else {
                        digging.waiting = true;
                    }
                }
                if !is_air(self) {
                    self.resend(i, at);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn finish_delayed_dig(&mut self, i: usize) {
        let Some(digging) = self.players[i].digging.as_ref().filter(|d| d.waiting) else { return };
        let (at, age) = (digging.at, self.ticks - digging.started + 1);
        if self.dimensions[self.players[i].world].world.block(at).0 == 0 {
            self.players[i].digging = None;
        } else if self.mining_speed(i, at) * age as f32 >= 1.0 {
            self.break_block(i, at);
        }
    }

    fn break_block(&mut self, i: usize, at: Pos) {
        let player = &mut self.players[i];
        player.digging = None;
        let world = &mut self.dimensions[player.world].world;
        player.inventory[player.held] = world.harvest(at, &player.actor(), &mut self.ids);
        self.resend(i, at);
    }

    fn place(&mut self, i: usize, at: Pos, face: u8, client_item: Option<WireItem>) {
        if face == 255 {
            self.use_in_air(i);
        } else if face < 6 {
            let near = self.players[i].block_distance_squared(at) < 64.0;
            if near && self.players[i].teleport.is_none() && self.may_build(i, at) {
                self.use_on_block(i, at, face);
            }
            self.resend(i, at);
            self.resend(i, offset(at, face));
        }
        let player = &mut self.players[i];
        let (slot, held) = (player.held, player.held_item());
        if held != client_item {
            let window = player.open.as_mut().unwrap_or(&mut player.base);
            let kind = window.window.kind;
            if let Some(slot) = (0..kind.len()).find(|&s| kind.inventory_index(s) == Some(slot)) {
                window.known[slot] = held;
                let window_id = window.id;
                player.send(Packet::SetSlot { window_id, slot: slot as i16, item: held });
            }
        }
    }

    fn use_in_air(&mut self, i: usize) {
        // SWARM-STUB: thrown and shot items need the entities of the objects owner.
        let player = &mut self.players[i];
        if let Some((heal, rest)) = player.held_item().and_then(items::eat) {
            player.inventory[player.held] = rest;
            player.health = (player.health as i32 + heal).min(crate::player::MAX_HEALTH as i32) as i16;
        }
    }

    fn use_on_block(&mut self, i: usize, at: Pos, face: u8) {
        let bodies: Vec<_> = self.players.iter().filter(|p| p.world == self.players[i].world && !p.is_dead()).map(|p| p.body()).collect();
        let player = &mut self.players[i];
        let actor = player.actor();
        let world = &mut self.dimensions[player.world].world;
        match world.activate(at, Some(&actor)) {
            Activation::None => {
                if let Some(rest) = world.use_item_on(at, face, &actor, &bodies) {
                    player.inventory[player.held] = rest;
                    let target = offset(at, face);
                    player.editing_sign = matches!(world.block(target).0, 63 | 68).then_some(target);
                }
            }
            Activation::Done => {}
            Activation::Workbench => self.open_window(i, WindowKind::Workbench, vec![at], "Crafting"),
            Activation::Chest(parts) => {
                let title = if parts.len() > 1 { "Large chest" } else { "Chest" };
                self.open_window(i, WindowKind::Chest(parts.len() as u8 * 3), parts, title);
            }
            Activation::Furnace(at) => self.open_window(i, WindowKind::Furnace, vec![at], "Furnace"),
            Activation::Dispenser(at) => self.open_window(i, WindowKind::Dispenser, vec![at], "Trap"),
            Activation::Bed(head) => self.go_to_bed(i, head),
        }
    }

    fn write_sign(&mut self, i: usize, at: Pos, lines: [String; 4]) {
        let player = &mut self.players[i];
        if player.editing_sign.take_if(|sign| *sign == at).is_none() {
            log_info!("server", "Player {} just tried to change non-editable sign", player.name);
            return;
        }
        let world = &mut self.dimensions[player.world].world;
        let clean = lines.map(|line| if line.chars().all(is_allowed) { line } else { "!?".into() });
        if let Some(Tile::Sign(text)) = world.tile_mut(at) {
            *text = clean;
            // A changed block brings its text along.
            world.signals.push(melon_core::net::adapter::Signal::Block(at));
        }
    }

    // Entities

    fn attack(&mut self, i: usize, target: i32) {
        let Some(t) = self.players.iter().position(|p| p.id == target) else { return };
        let (player, victim) = (&self.players[i], &self.players[t]);
        let near = player.world == victim.world && player.distance_squared(victim.pos) < 36.0;
        if t == i || !near || !self.properties.flag("pvp") {
            return;
        }
        let held = player.held_item();
        let (from, damage) = (player.pos, items::attack_damage(held.map_or(0, |h| h.id)));
        self.hurt(t, damage, Some(from));
        if let Some(mut tool) = held.filter(|h| items::max_damage(h.id) > 0) {
            // Swords wear by one, other tools by two.
            tool.damage += if matches!(tool.id, 267 | 268 | 272 | 276 | 283) { 1 } else { 2 };
            let player = &mut self.players[i];
            player.inventory[player.held] = (tool.damage <= items::max_damage(tool.id)).then_some(tool);
        }
    }

    // Windows

    fn open_window(&mut self, i: usize, kind: WindowKind, blocks: Vec<Pos>, title: &str) {
        self.drop_window(i);
        let player = &mut self.players[i];
        player.window_counter = player.window_counter % 100 + 1;
        let window_id = player.window_counter;
        player.open = Some(OpenWindow::new(window_id, kind, blocks));
        // The workbench reports its grid only.
        let slots = if kind == WindowKind::Workbench { 9 } else { kind.own_slots() as i8 };
        player.send(Packet::OpenWindow { window_id, kind: kind.wire_id(), title: title.into(), slots });
        player.resend_window(&mut self.dimensions[player.world].world);
    }

    /// Close the open window, or empty the crafting grid of the inventory. Loose items drop.
    fn drop_window(&mut self, i: usize) {
        let player = &mut self.players[i];
        let loose = match player.open.take() {
            Some(mut open) => open.window.close(),
            None => player.base.window.close(),
        };
        loose.into_iter().for_each(|item| self.throw(i, item, false));
    }

    /// The same from the server's side: the client hears about it.
    pub(crate) fn close_window(&mut self, i: usize) {
        if let Some(open) = &self.players[i].open {
            let window_id = open.id;
            self.players[i].send(Packet::CloseWindow { window_id });
        }
        self.drop_window(i);
    }

    /// Close a window whose block is gone or too far away.
    pub(crate) fn check_window(&mut self, i: usize) {
        let player = &self.players[i];
        let Some(open) = &player.open else { return };
        let world = &self.dimensions[player.world].world;
        let fits = |at: &Pos| {
            let block = world.block(*at).0;
            player.block_distance_squared(*at) <= 64.0
                && match open.window.kind {
                    WindowKind::Workbench => block == 58,
                    WindowKind::Chest(_) => block == 54,
                    WindowKind::Furnace => matches!(block, 61 | 62),
                    WindowKind::Dispenser => block == 23,
                    WindowKind::Player => true,
                }
        };
        if !open.blocks.iter().all(fits) {
            self.close_window(i);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn click(&mut self, i: usize, id: i8, slot: i16, button: i8, action: i16, shift: bool, proof: Option<WireItem>) {
        let player = &mut self.players[i];
        let world = &mut self.dimensions[player.world].world;
        let open = player.open.as_mut().unwrap_or(&mut player.base);
        if open.id != id || open.refused.is_some() {
            return;
        }
        open.pull(&player.inventory, world);
        let result = open.window.click(slot, button, shift);
        open.push(&mut player.inventory, world);
        let accepted = result == proof;
        if accepted {
            // The client predicted the same, so it needs no slot updates.
            open.known.clone_from(&open.window.slots);
        } else {
            open.refused = Some(action);
        }
        let dropped = std::mem::take(&mut open.window.dropped);
        player.send(Packet::Transaction { window_id: id, action, accepted });
        if !accepted {
            player.resend_window(world);
        }
        dropped.into_iter().for_each(|item| self.throw(i, item, false));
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
            "/kill" => self.hurt(i, 1000, None),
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
