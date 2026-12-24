//! One connected player: what the connection has to remember beside the player's entity in the world.

use crate::worlds::Pos;
use melon_core::block::Screen;
use melon_core::container::{Container, ContainerKind};
use melon_core::entity::using::{self, Window};
use melon_core::entity::Entity;
use melon_core::item::ItemStack;
use melon_core::net::connection::Connection;
use melon_core::packets::Packet;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;
use std::collections::{HashSet, VecDeque};

/// Eyes above the feet, as the client computes it.
pub const EYE_HEIGHT: f64 = 1.62f32 as f64;

pub struct Digging {
    pub at: Pos,
    pub started: u64,
    /// The client finished too early. The block breaks when the server agrees.
    pub waiting: bool,
}

/// What the client was last told about its own player.
#[derive(Default)]
pub struct Told {
    pub health: Option<i32>,
    pub vehicle: Option<i32>,
    pub bed: Option<Pos>,
}

pub struct Seat {
    pub conn: Connection,
    pub name: String,
    pub id: i32,
    /// Index into the server's worlds.
    pub world: usize,
    /// Copy of the entity's position, for everything that only needs a distance.
    pub at: [f64; 3],
    pub told: Told,

    /// Number of the open window. 0 is the inventory, which is open when nothing else is.
    pub window: i8,
    window_counter: i8,
    /// The inventory's window while another one is open. It knows what the client has.
    inventory: Container,
    /// Action number of a refused click. Clicks are ignored until the client confirms it.
    pub refused: Option<(i8, i16)>,
    pub digging: Option<Digging>,

    /// Position of a teleport that the client has not confirmed yet.
    pub teleport: Option<[f64; 3]>,
    pub floating_ticks: u32,

    /// Announced chunks, and those of them whose data still has to go out, nearest first.
    pub chunks: HashSet<(i32, i32)>,
    pub chunk_queue: VecDeque<(i32, i32)>,
    /// Where the player stood when the chunks around were last worked out.
    pub viewed_from: Option<[f64; 3]>,
    pub last_sent: u64,
    pub leaving: Option<String>,
}

impl Seat {
    pub fn new(conn: Connection, name: String) -> Self {
        Self {
            conn,
            name,
            id: 0,
            world: 0,
            at: [0.0; 3],
            told: Told::default(),
            window: 0,
            window_counter: 0,
            inventory: Container::new(ContainerKind::Player),
            refused: None,
            digging: None,
            teleport: None,
            floating_ticks: 0,
            chunks: HashSet::new(),
            chunk_queue: VecDeque::new(),
            viewed_from: None,
            last_sent: 0,
            leaving: None,
        }
    }

    pub fn send(&mut self, packet: Packet) {
        self.conn.send(packet);
    }

    pub fn tell(&mut self, message: &str) {
        self.send(Packet::chat(message));
    }

    pub fn chunk(&self) -> (i32, i32) {
        ((self.at[0].floor() as i32) >> 4, (self.at[2].floor() as i32) >> 4)
    }

    /// Whether the client has the data of a chunk.
    pub fn has_chunk(&self, chunk: (i32, i32)) -> bool {
        self.chunks.contains(&chunk) && !self.chunk_queue.contains(&chunk)
    }

    pub fn distance_squared(&self, to: [f64; 3]) -> f64 {
        (0..3).map(|i| (self.at[i] - to[i]).powi(2)).sum()
    }

    pub fn block_distance_squared(&self, (x, y, z): Pos) -> f64 {
        self.distance_squared([x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5])
    }

    // --- windows ---

    /// Follow what became of the player's window in the world. `by_client` when the client closed it.
    pub fn follow_window(&mut self, e: &mut Entity, world: &mut World, by_client: bool) {
        match e.player().window.as_ref().map(|w| w.at) {
            Some(Screen::Inventory) => {}
            Some(at) if self.window == 0 => {
                self.window_counter = self.window_counter % 100 + 1;
                self.window = self.window_counter;
                self.conn.send(open_packet(self.window, at));
                self.send_window(e, world);
            }
            Some(_) => {}
            None => {
                if self.window != 0 && !by_client {
                    self.conn.send(Packet::CloseWindow { window_id: self.window });
                }
                self.window = 0;
                let mut slots = self.inventory.clone();
                slots.grid.fill(None);
                slots.result = None;
                e.player_mut().window = Some(Window::new(Screen::Inventory, slots));
            }
        }
    }

    /// Send the slots and gauges that changed since the client last heard of them. With `quietly` the client
    /// is taken to know them already.
    pub fn sync_window(&mut self, e: &mut Entity, world: &mut World, quietly: bool) {
        let Some(mut window) = e.player_mut().window.take() else { return };
        let (id, conn) = (self.window, &mut self.conn);
        let crafts = matches!(window.slots.kind, ContainerKind::Player | ContainerKind::Workbench);
        let inventory = &e.player().inventory;
        window.with_storage(world, |slots, storage| {
            for (slot, item) in slots.changed_slots(inventory, storage) {
                // The client works out the result of its crafting grid itself.
                if !quietly && !(crafts && slot == 0) {
                    conn.send(Packet::SetSlot { window_id: id, slot: slot as i16, item: item.map(Into::into) });
                }
            }
        });
        if let Screen::Furnace(at) = window.at {
            if let Some(TileEntity::Furnace(furnace)) = world.tile_entity(at.x, at.y, at.z) {
                for (bar, value) in window.slots.changed_progress(furnace) {
                    conn.send(Packet::WindowProgress { window_id: id, bar: bar as i16, value });
                }
            }
        }
        if window.at == Screen::Inventory {
            self.inventory.clone_from(&window.slots);
        }
        e.player_mut().window = Some(window);
    }

    /// Send the whole visible window and the cursor.
    pub fn send_window(&mut self, e: &mut Entity, world: &mut World) {
        let Some(mut window) = e.player_mut().window.take() else { return };
        let inventory = &e.player().inventory;
        let items = window.with_storage(world, |slots, storage| {
            (0..slots.slot_count()).map(|i| slots.get(i, inventory, storage).map(Into::into)).collect()
        });
        self.conn.send(Packet::WindowItems { window_id: self.window, items });
        self.send_cursor(inventory.held);
        e.player_mut().window = Some(window);
        self.sync_window(e, world, true);
    }

    fn send_cursor(&mut self, held: Option<ItemStack>) {
        self.conn.send(Packet::SetSlot { window_id: -1, slot: -1, item: held.map(Into::into) });
    }
}

fn open_packet(window_id: i8, at: Screen) -> Packet {
    // The workbench reports its grid only.
    let (kind, title, slots) = match at {
        Screen::Chest(_) => (0, "Chest", 27),
        Screen::LargeChest(..) => (0, "Large chest", 54),
        Screen::Cart(_) => (0, "Minecart", 27),
        Screen::Workbench(_) => (1, "Crafting", 9),
        Screen::Furnace(_) => (2, "Furnace", 3),
        Screen::Dispenser(_) => (3, "Trap", 9),
        Screen::Inventory => (0, "", 0),
    };
    Packet::OpenWindow { window_id, kind, title: title.into(), slots }
}
