//! One connected player: state, inventory and windows.

use melon_core::net::adapter::{items, Actor, PlayerRecord, Pos, ServerWorld, Tile, INVENTORY_SIZE};
use melon_core::net::connection::Connection;
use melon_core::net::entity::{EntityKind, EntityView};
use melon_core::net::geom::Aabb;
use melon_core::net::window::{Slot, Window, WindowKind};
use melon_core::net::wire::{MetaValue, WireItem};
use melon_core::packets::Packet;
use std::collections::{HashSet, VecDeque};

pub const MAX_HEALTH: i16 = 20;
pub const MAX_AIR: i16 = 300;
/// Eyes above the feet, as the client computes it.
pub const EYE_HEIGHT: f64 = 1.62f32 as f64;

/// A window on the player's screen. Window 0 is the inventory and never closes.
pub struct OpenWindow {
    pub id: i8,
    pub window: Window,
    /// Chest halves or the single block behind the window. Empty for window 0.
    pub blocks: Vec<Pos>,
    /// Slots and progress bars as the client knows them.
    pub known: Vec<Slot>,
    pub known_bars: [i16; 3],
    /// Action number of a refused click. Clicks are ignored until the client confirms it.
    pub refused: Option<i16>,
}

impl OpenWindow {
    pub fn new(id: i8, kind: WindowKind, blocks: Vec<Pos>) -> Self {
        let window = Window::new(kind);
        Self { id, known: window.slots.clone(), window, blocks, known_bars: [0; 3], refused: None }
    }

    fn tile_slots(&self) -> Option<usize> {
        match self.window.kind {
            WindowKind::Chest(_) => Some(27),
            WindowKind::Furnace => Some(3),
            WindowKind::Dispenser => Some(9),
            WindowKind::Player | WindowKind::Workbench => None,
        }
    }

    /// Copy the inventory and the block's content into the window.
    pub fn pull(&mut self, inventory: &[Slot], world: &mut ServerWorld) {
        let kind = self.window.kind;
        for slot in 0..kind.len() {
            if let Some(i) = kind.inventory_index(slot) {
                self.window.slots[slot] = inventory[i];
            }
        }
        if kind == WindowKind::Player {
            (0..4).for_each(|i| self.window.slots[5 + i] = inventory[39 - i]);
        }
        if let Some(size) = self.tile_slots() {
            for (part, at) in self.blocks.iter().enumerate() {
                let target = &mut self.window.slots[part * size..(part + 1) * size];
                match world.tile_mut(*at) {
                    Some(tile) if tile.slots().len() == size => target.copy_from_slice(tile.slots()),
                    _ => target.fill(None),
                }
            }
        }
    }

    /// Copy the window back after a click.
    pub fn push(&self, inventory: &mut [Slot], world: &mut ServerWorld) {
        let kind = self.window.kind;
        for slot in 0..kind.len() {
            if let Some(i) = kind.inventory_index(slot) {
                inventory[i] = self.window.slots[slot];
            }
        }
        if kind == WindowKind::Player {
            (0..4).for_each(|i| inventory[39 - i] = self.window.slots[5 + i]);
        }
        if let Some(size) = self.tile_slots() {
            for (part, at) in self.blocks.iter().enumerate() {
                if let Some(tile) = world.tile_mut(*at).filter(|t| t.slots().len() == size) {
                    tile.slots_mut().copy_from_slice(&self.window.slots[part * size..(part + 1) * size]);
                }
            }
        }
    }

    /// Packets for everything that changed since the last call.
    fn differences(&mut self, world: &mut ServerWorld) -> Vec<Packet> {
        let mut out = Vec::new();
        for (slot, (known, now)) in self.known.iter_mut().zip(&self.window.slots).enumerate() {
            if known != now {
                *known = *now;
                out.push(Packet::SetSlot { window_id: self.id, slot: slot as i16, item: *now });
            }
        }
        if let (WindowKind::Furnace, Some(at)) = (self.window.kind, self.blocks.first()) {
            if let Some(Tile::Furnace(f)) = world.tile_mut(*at) {
                for (bar, value) in [f.cook, f.burn, f.burn_total].into_iter().enumerate() {
                    if self.known_bars[bar] != value {
                        self.known_bars[bar] = value;
                        out.push(Packet::WindowProgress { window_id: self.id, bar: bar as i16, value });
                    }
                }
            }
        }
        out
    }

    /// The whole content, plus the cursor.
    pub fn content(&mut self) -> [Packet; 2] {
        self.known.clone_from(&self.window.slots);
        [
            Packet::WindowItems { window_id: self.id, items: self.window.slots.clone() },
            Packet::SetSlot { window_id: -1, slot: -1, item: self.window.cursor },
        ]
    }
}

pub struct Digging {
    pub at: Pos,
    pub started: u64,
    /// The client finished too early. The block breaks when the server agrees.
    pub waiting: bool,
}

pub struct Player {
    pub conn: Connection,
    pub name: String,
    pub id: i32,
    /// Index into the server's worlds.
    pub world: usize,
    /// Feet.
    pub pos: [f64; 3],
    pub motion: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub sneaking: bool,

    pub health: i16,
    pub sent_health: Option<i16>,
    pub air: i16,
    pub fire: i16,
    pub fall_distance: f32,
    pub hurt_ticks: i32,
    pub last_damage: i32,
    /// Damage that armor left over, in 1/25.
    pub armor_carry: i32,
    pub knocked: bool,

    /// 36 slots, the hotbar first, then boots to helmet.
    pub inventory: Vec<Slot>,
    pub held: usize,
    pub base: OpenWindow,
    pub open: Option<OpenWindow>,
    pub window_counter: i8,
    pub editing_sign: Option<Pos>,
    pub digging: Option<Digging>,

    /// Position of a teleport that the client has not confirmed yet.
    pub teleport: Option<[f64; 3]>,
    pub floating_ticks: u32,
    pub bed: Option<Pos>,
    pub sleeping: Option<Pos>,
    pub sleep_ticks: u32,
    pub portal_time: f32,
    pub portal_cooldown: i32,
    pub touches_portal: bool,

    /// Announced chunks, and those of them whose data still has to go out, nearest first.
    pub chunks: HashSet<(i32, i32)>,
    pub chunk_queue: VecDeque<(i32, i32)>,
    pub chunk_center: Option<(i32, i32)>,
    pub moves_this_tick: u32,
    pub last_sent: u64,
    pub leaving: Option<String>,
}

impl Player {
    pub fn new(conn: Connection, name: String, id: i32) -> Self {
        Self {
            conn,
            name,
            id,
            world: 0,
            pos: [0.0; 3],
            motion: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            sneaking: false,
            health: MAX_HEALTH,
            sent_health: None,
            air: MAX_AIR,
            fire: 0,
            fall_distance: 0.0,
            hurt_ticks: 0,
            last_damage: 0,
            armor_carry: 0,
            knocked: false,
            inventory: vec![None; INVENTORY_SIZE],
            held: 0,
            base: OpenWindow::new(0, WindowKind::Player, Vec::new()),
            open: None,
            window_counter: 0,
            editing_sign: None,
            digging: None,
            teleport: None,
            floating_ticks: 0,
            bed: None,
            sleeping: None,
            sleep_ticks: 0,
            portal_time: 0.0,
            portal_cooldown: 0,
            touches_portal: false,
            chunks: HashSet::new(),
            chunk_queue: VecDeque::new(),
            chunk_center: None,
            moves_this_tick: 0,
            last_sent: 0,
            leaving: None,
        }
    }

    pub fn restore(&mut self, r: PlayerRecord) {
        self.pos = r.pos;
        self.motion = r.motion;
        (self.yaw, self.pitch) = (r.yaw, r.pitch);
        self.on_ground = r.on_ground;
        self.fall_distance = r.fall_distance;
        self.health = r.health;
        self.air = r.air;
        self.fire = r.fire.max(0);
        self.bed = r.bed;
        self.inventory = r.inventory;
    }

    pub fn record(&self, dimension: i8) -> PlayerRecord {
        PlayerRecord {
            pos: self.pos,
            motion: self.motion,
            yaw: self.yaw,
            pitch: self.pitch,
            on_ground: self.on_ground,
            fall_distance: self.fall_distance,
            health: self.health,
            air: self.air,
            fire: self.fire,
            dimension: dimension as i32,
            sleeping: false,
            bed: self.bed,
            inventory: self.inventory.clone(),
        }
    }

    pub fn send(&mut self, packet: Packet) {
        self.conn.send(packet);
    }

    pub fn tell(&mut self, message: &str) {
        self.send(Packet::chat(message));
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0
    }

    pub fn body(&self) -> Aabb {
        Aabb::standing(self.pos[0], self.pos[1], self.pos[2], 0.6, 1.8)
    }

    pub fn eyes(&self) -> [f64; 3] {
        [self.pos[0], self.pos[1] + EYE_HEIGHT, self.pos[2]]
    }

    pub fn distance_squared(&self, to: [f64; 3]) -> f64 {
        (0..3).map(|i| (self.pos[i] - to[i]).powi(2)).sum()
    }

    pub fn block_distance_squared(&self, (x, y, z): Pos) -> f64 {
        self.distance_squared([x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5])
    }

    pub fn held_item(&self) -> Slot {
        self.inventory[self.held]
    }

    pub fn actor(&self) -> Actor {
        Actor { id: self.id, yaw: self.yaw, held: self.held_item(), on_ground: self.on_ground }
    }

    pub fn view(&self) -> EntityView {
        let flags = (self.fire > 0) as i8 | (self.sneaking as i8) << 1;
        EntityView {
            id: self.id,
            kind: EntityKind::Player { name: self.name.clone() },
            pos: self.pos,
            motion: self.motion,
            yaw: self.yaw,
            pitch: self.pitch,
            metadata: vec![(0, MetaValue::Byte(flags))],
            equipment: [self.held_item(), self.inventory[36], self.inventory[37], self.inventory[38], self.inventory[39]],
            vehicle: None,
            knocked: self.knocked,
        }
    }

    /// Put a stack into the inventory. Returns how many items did not fit.
    pub fn take_in(&mut self, item: WireItem) -> i8 {
        let max = items::max_stack(&item);
        let mut left = item.count;
        let slots = &mut self.inventory[..36];
        if items::max_damage(item.id) == 0 || item.damage == 0 {
            for slot in slots.iter_mut().flatten() {
                let same = slot.id == item.id && (slot.damage == item.damage || !items::has_kinds(item.id));
                if same && slot.count < max && left > 0 {
                    let n = left.min(max - slot.count);
                    slot.count += n;
                    left -= n;
                }
            }
        }
        for slot in slots.iter_mut().filter(|s| s.is_none()) {
            if left <= 0 {
                break;
            }
            let n = left.min(max);
            *slot = Some(WireItem { count: n, ..item });
            left -= n;
        }
        left.max(0)
    }

    /// Protection from 0 to 20, less with worn pieces.
    pub fn armor_value(&self) -> i32 {
        let (mut points, mut intact, mut total) = (0, 0, 0);
        for piece in self.inventory[36..].iter().flatten() {
            let max = items::max_damage(piece.id) as i32;
            if items::armor_points(piece.id) > 0 && max > 0 {
                points += items::armor_points(piece.id);
                intact += max - piece.damage as i32;
                total += max;
            }
        }
        if total == 0 { 0 } else { (points - 1) * intact / total + 1 }
    }

    pub fn wear_armor(&mut self, damage: i32) {
        for slot in &mut self.inventory[36..] {
            let Some(piece) = slot else { continue };
            if items::armor_points(piece.id) > 0 {
                let worn = piece.damage as i32 + damage;
                piece.damage = worn as i16;
                if worn > items::max_damage(piece.id) as i32 {
                    *slot = None;
                }
            }
        }
    }

    /// Bring the visible window up to date with the world and tell the client.
    pub fn sync_window(&mut self, world: &mut ServerWorld) {
        let current = self.open.as_mut().unwrap_or(&mut self.base);
        current.pull(&self.inventory, world);
        for packet in current.differences(world) {
            self.conn.send(packet);
        }
    }

    /// Send the whole visible window, for example after a refused click.
    pub fn resend_window(&mut self, world: &mut ServerWorld) {
        let current = self.open.as_mut().unwrap_or(&mut self.base);
        current.pull(&self.inventory, world);
        for packet in current.content() {
            self.conn.send(packet);
        }
    }
}
