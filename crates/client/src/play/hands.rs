//! The local player's hands, window and statistics, as both kinds of session need them.
//!
//! The core does the work; this turns its state into what the shell shows, and notices when it opens or
//! closes a window by itself.

use super::records::SharedRecords;
use crate::gui::{Stack, Window};
use crate::input::{MoveInput, ViewAngles};
use crate::plug::{ContainerKind, Pick, PlayerView, Screen, WorldEvent};
use melon_core::block::{self, Screen as Place};
use melon_core::container::{Container, DoubleChest, NoStorage, Storage};
use melon_core::entity::player::{self, Controls, Target};
use melon_core::entity::{using, Entity};
use melon_core::item::ItemStack;
use melon_core::tile_entity::TileEntity;
use melon_core::world::World;

pub type At = (i32, i32, i32);

/// Keeps the shell's screens in step with the player's window.
pub struct Hands {
    /// The window whose screen the shell shows.
    shown: Option<Place>,
    /// Sign whose text is being written.
    sign: Option<At>,
    /// The sign written last. Letters that come in the same tick as the click on "Done" still go on it.
    last_sign: Option<At>,
    /// The text of that sign.
    lines: [String; 4],
    pub records: SharedRecords,
    /// Things to tell the shell, in order.
    pub out: Vec<WorldEvent>,
}

pub fn shown(stack: Option<ItemStack>) -> Option<Stack> {
    stack.map(|s| Stack::new(s.id.into(), s.count.into(), s.damage.into()))
}

impl Hands {
    pub fn new(records: SharedRecords) -> Self {
        Self { shown: None, sign: None, last_sign: None, lines: Default::default(), records, out: Vec::new() }
    }

    pub fn count(&mut self, stat: i32, amount: i32) {
        let unlocked = self.records.borrow_mut().add(stat, amount);
        self.out.extend(unlocked.map(WorldEvent::Achievement));
    }

    /// After anything the player did, and after every tick: pass on statistics, and open or close the
    /// screens that blocks, carts and signs asked for.
    pub fn follow(&mut self, world: &mut World, id: i32) {
        self.follow_if(world, id, |_| true);
    }

    /// Pass on the statistics that `counts` lets through.
    pub fn tally(&mut self, world: &mut World, id: i32, counts: impl Fn(i32) -> bool) {
        let Some(e) = world.entity_mut(id) else { return };
        for (stat, amount) in e.player_mut().stats.take().into_iter().filter(|(stat, _)| counts(*stat)) {
            self.count(stat, amount);
        }
    }

    /// The same, with only the statistics that `counts` lets through.
    pub fn follow_if(&mut self, world: &mut World, id: i32, counts: impl Fn(i32) -> bool) {
        self.tally(world, id, counts);
        let Some(e) = world.entity_mut(id) else { return };
        let p = e.player_mut();
        let (sign, open) = (p.editing_sign.take(), p.window.as_ref().map(|w| w.at));
        if open != self.shown {
            self.shown = open;
            self.out.push(open.map_or(WorldEvent::CloseScreen, |at| WorldEvent::Open(window_screen(at))));
        }
        if let Some(at) = sign {
            self.edit_sign(world, at);
        }
    }

    fn edit_sign(&mut self, world: &World, at: At) {
        if let Some(TileEntity::Sign(sign)) = world.tile_entities.get(&at) {
            let (x, y, z) = at;
            let (wall, meta) = (world.block_id(x, y, z) == block::ids::WALL_SIGN, world.block_meta(x, y, z).into());
            (self.sign, self.last_sign) = (Some(at), Some(at));
            self.lines.clone_from(&sign.lines);
            self.out.push(WorldEvent::Open(Screen::Sign { lines: sign.lines.clone(), wall, meta }));
        }
    }

    /// Put the text so far on the sign that the player writes.
    pub fn type_sign(&mut self, world: &mut World, lines: [String; 4]) {
        self.lines.clone_from(&lines);
        if let Some(TileEntity::Sign(sign)) = self.last_sign.and_then(|at| world.tile_entities.get_mut(&at)) {
            sign.lines = lines;
        }
    }

    /// The text is finished. `None` when it already was.
    pub fn finish_sign(&mut self) -> Option<At> {
        self.sign.take()
    }

    pub fn sign_text(&self) -> Option<[String; 4]> {
        self.sign.map(|_| self.lines.clone())
    }

    /// The server wrote on a sign, maybe the one that the player writes.
    pub fn sign_changed(&mut self, at: At, lines: &[String; 4]) {
        if self.sign == Some(at) {
            self.lines.clone_from(lines);
        }
    }

    /// The player opened the inventory screen himself.
    pub fn open_inventory(&mut self, world: &mut World, id: i32) {
        world.with_entity(id, |e, w| using::open_window(w, e, Place::Inventory));
        self.shown = Some(Place::Inventory);
        self.follow(world, id);
    }

    /// The window's screen is gone.
    pub fn close_window(&mut self, world: &mut World, id: i32) {
        world.with_entity(id, |e, w| using::close_window(w, e));
        self.shown = None;
        self.follow(world, id);
    }
}

fn window_screen(at: Place) -> Screen {
    let (kind, title) = match at {
        Place::Inventory => (ContainerKind::Inventory, ""),
        Place::Workbench(_) => (ContainerKind::Workbench, "Crafting"),
        Place::Furnace(_) => (ContainerKind::Furnace, "Furnace"),
        Place::Dispenser(_) => (ContainerKind::Dispenser, "Dispenser"),
        Place::Chest(_) => (ContainerKind::Chest(3), "Chest"),
        Place::LargeChest(..) => (ContainerKind::Chest(6), "Large chest"),
        Place::Cart(_) => (ContainerKind::Chest(3), "Minecart"),
    };
    Screen::Container { kind, title: title.into() }
}

/// The open window's contents for drawing.
pub fn show_window(world: &World, id: i32) -> Window {
    let Some(p) = world.entity(id).map(Entity::player) else { return Window::default() };
    let mut out = Window { cursor: shown(p.inventory.held), ..Window::default() };
    let Some(window) = &p.window else { return out };
    // What has left the world while the window is open still shows.
    let mut stores = using::window_stores(world, window);
    if let [TileEntity::Furnace(f)] = &stores[..] {
        (out.burn, out.burn_max, out.cook) = (f.burn, f.burn_total, f.cook);
    }
    let slots = |storage: &dyn Storage| show_slots(&window.slots, p, storage);
    out.slots = match &mut stores[..] {
        [TileEntity::Chest(a), TileEntity::Chest(b)] => slots(&DoubleChest(a, b)),
        [only] if !matches!(window.at, Place::LargeChest(..)) => slots(only.storage().unwrap_or(&NoStorage)),
        _ => slots(&NoStorage),
    };
    out
}

/// Slots of a window. Stacks still popping in the hotbar do so in the window as well.
pub fn show_slots(window: &Container, p: &player::PlayerData, storage: &dyn Storage) -> Vec<Option<Stack>> {
    let own = window.own_slots();
    let show = |i: usize| {
        let mut stack = shown(window.get(i, &p.inventory, storage))?;
        if i >= own {
            stack.pop = p.inventory.pop[(i - own + 9) % 36].into();
        }
        Some(stack)
    };
    (0..window.slot_count()).map(show).collect()
}

// --- the player ---

pub fn view(world: &World, e: &Entity) -> PlayerView {
    PlayerView {
        pos: [e.x, e.y, e.z],
        prev_pos: [e.prev_x, e.prev_y, e.prev_z],
        drawn_from: e.drawn_from,
        angles: ViewAngles { yaw: e.yaw, pitch: e.pitch, prev_yaw: e.prev_yaw, prev_pitch: e.prev_pitch },
        health: e.living.health,
        sleeping: e.player().sleeping,
        in_wall: e.is_inside_block(world),
    }
}

pub fn controls(input: MoveInput) -> Controls {
    Controls {
        forward: input.forward > 0.0, back: input.forward < 0.0, left: input.strafe > 0.0, right: input.strafe < 0.0,
        jump: input.jump, sneak: input.sneak,
    }
}

pub fn pick(world: &mut World, id: i32, partial: f32) -> Option<Pick> {
    // A dead body still aims after it has left the world.
    Some(match world.look(|w| player::aim(w.entity_or_departed(id)?, w, partial))? {
        Target::Block(b) => Pick::Block { x: b.x, y: b.y, z: b.z, face: b.face.into() },
        Target::Entity(id) => Pick::Entity(id),
    })
}

pub fn swing(world: &mut World, id: i32) {
    if let Some(e) = world.entity_mut(id) {
        player::swing_arm(e);
    }
}

pub fn dig_speed(world: &World, id: i32, block: u8) -> f32 {
    world.entity(id).map_or(0.0, |e| player::dig_strength(e, world, block))
}

/// Beta closes every screen in each tick that the player stands in a portal.
pub fn in_portal(world: &World, id: i32) -> bool {
    let timer = world.entity(id).filter(|e| !e.dead).map(|e| e.player().portal);
    timer.is_some_and(|t| t.charge > 0.0 && t.charge >= t.prev_charge)
}

pub fn click_block(world: &mut World, id: i32, (x, y, z): At) {
    let block = world.block_id(x, y, z);
    world.with_entity(id, |e, w| block::on_clicked(w, x, y, z, block, e));
}

/// Put out the fire on the face that was hit.
pub fn put_out_fire(world: &mut World, (x, y, z): At, face: i32) {
    let (dx, dy, dz) = super::FACES[face as usize % 6];
    let (x, y, z) = (x + dx, y + dy, z + dz);
    if world.block_id(x, y, z) == block::ids::FIRE {
        world.play_aux(1004, x, y, z, 0);
        world.set_block_id_notify(x, y, z, 0);
    }
}

/// Every block in a box, for noticing what an action changed.
pub fn snapshot(world: &World, min: At, max: At) -> Vec<(At, (u8, u8))> {
    let mut all = Vec::new();
    for x in min.0..=max.0 {
        for y in min.1.max(0)..=max.1.min(127) {
            for z in min.2..=max.2 {
                all.push(((x, y, z), (world.block_id(x, y, z), world.block_meta(x, y, z))));
            }
        }
    }
    all
}
