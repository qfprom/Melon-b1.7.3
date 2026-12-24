//! What the local player does with keyboard and mouse, and in which order a tick deals with it.

use crate::container::Container;
use crate::entity::player::{self, Clicks, Controls, Target};
use crate::entity::{using, Entity};
use crate::block::Screen;
use crate::tile_entity::TileEntity;
use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button { Left, Right }

/// Keys that move the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKey { Forward, Back, Left, Right, Jump, Sneak }

/// Things done with an open window.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowAction {
    /// Click a slot, or -999 outside the window. `button` is 0 for left and 1 for right.
    Click { slot: i32, button: u8, shift: bool },
    /// Change one line of the sign that is being edited.
    SignLine { line: usize, text: String },
    Close,
}

/// One event since the last tick.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Window(WindowAction),
    // The mouse. These count only while no window is open.
    Press(Button),
    /// The middle button: select the block under the crosshair in the hotbar.
    PickBlock,
    /// The wheel; up is positive.
    Scroll(i32),
    // The keyboard.
    Move(MoveKey, bool),
    /// A number key, 0 to 8.
    Select(usize),
    /// Throw one item.
    Drop,
    OpenInventory,
}

/// The mouse and keyboard as one tick sees them.
#[derive(Debug, Clone, Default)]
pub struct Input {
    /// Handled in this order: windows, mouse, keyboard. Each group keeps the order it is given in.
    pub actions: Vec<Action>,
    /// Buttons that are down now.
    pub left_held: bool,
    pub right_held: bool,
    /// A screen of the client that the core knows nothing about (menu, chat) has the mouse and keyboard.
    pub blocked: bool,
}

/// Does the player look at a screen instead of the world?
fn screen_open(e: &Entity) -> bool { e.living.health <= 0 || e.player().window.is_some() || e.player().editing_sign.is_some() }

/// Deal with everything the player did since the last tick. Call it before anything else in the world moves.
pub fn run(world: &mut World, id: i32, clicks: &mut Clicks, input: &mut Input) {
    clicks.next_tick();
    let actions = std::mem::take(&mut input.actions);
    // The crosshair stays where it was at the start of the tick, whatever the clicks change.
    // Beta aims before it asks whether he lives or looks at a screen, and what the ray crosses gets loaded.
    let target = world.look(|w| w.entity_or_departed(id).and_then(|e| player::aim(e, w, 1.0)));
    world.with_entity(id, |e, _| e.player_mut().digging.settle());

    let blocked = input.blocked;
    let on_screen = |world: &World| blocked || world.entity(id).is_none_or(screen_open);
    if on_screen(world) {
        clicks.pause();
        for a in &actions { if let Action::Window(a) = a { world.with_entity(id, |e, w| use_window(e, w, a)); } }
        // The window of somebody who has died takes his last clicks, then it closes.
        world.with_entity(id, |e, w| if !e.is_alive() { using::close_window(w, e); });
        if on_screen(world) {
            let_go(world, id);
            return;
        }
    }

    for a in &actions {
        // Turning the wheel works even after a click in this tick opened a window.
        if let Action::Scroll(d) = a { world.with_entity(id, |e, _| e.player_mut().inventory.scroll(*d)); }
        if on_screen(world) { continue; }
        match a {
            Action::Press(button) => { click(world, id, clicks, *button, target); clicks.press(); }
            Action::PickBlock => if let Some(target) = target {
                // Beta forgets to ask whether this is a block, and entities are "at" the origin of the world.
                let (x, y, z) = match target { Target::Block(hit) => (hit.x, hit.y, hit.z), Target::Entity(_) => (0, 0, 0) };
                world.reach(x, z);
                let item = match world.block_id(x, y, z) { 2 => 3, 43 => 44, 7 => 1, id => id } as i16;
                world.with_entity(id, |e, _| e.player_mut().inventory.select_item(item));
            },
            _ => {}
        }
    }
    clicks.tick();
    // Opening a window lets go of all keys. Those pressed after that count again.
    if on_screen(world) { let_go(world, id); }
    for a in &actions {
        let shut = on_screen(world);
        world.with_entity(id, |e, w| match a {
            Action::Move(key, down) => *e.player_mut().controls.key(*key) = *down,
            Action::Select(slot @ 0..=8) => e.player_mut().inventory.selected = *slot,
            Action::Drop if !shut => player::throw_held_item(e, w),
            Action::OpenInventory if !shut => {
                using::open_window(w, e, Screen::Inventory);
                e.player_mut().controls = Controls::default();
            }
            _ => {}
        });
    }

    let free = !on_screen(world);
    for (button, held) in [(Button::Left, input.left_held), (Button::Right, input.right_held)] {
        if held && !on_screen(world) && clicks.repeats() {
            click(world, id, clicks, button, target);
            if on_screen(world) { let_go(world, id); }
        }
    }
    let digs = free && input.left_held && !on_screen(world);
    if !digs { clicks.release(); }
    if !clicks.can_hit() { return; }
    world.with_entity(id, |e, w| match target {
        Some(Target::Block(hit)) if digs => player::dig(e, w, (hit.x, hit.y, hit.z)),
        _ => player::stop_digging(e),
    });
}

/// A screen that opens lets go of all movement keys.
fn let_go(world: &mut World, id: i32) { world.with_entity(id, |e, _| e.player_mut().controls = Controls::default()); }

fn click(world: &mut World, id: i32, clicks: &mut Clicks, button: Button, target: Option<Target>) {
    match button {
        Button::Left => { world.with_entity(id, |e, w| player::left_click(e, w, clicks, target)); }
        Button::Right => using::right_click(world, id, target),
    }
}

fn use_window(e: &mut Entity, world: &mut World, action: &WindowAction) {
    match action {
        WindowAction::Click { slot, button, shift } => { using::click_window(world, e, *slot, *button, *shift); }
        WindowAction::SignLine { line, text } => {
            let Some(at) = e.player().editing_sign else { return };
            if let Some(TileEntity::Sign(sign)) = world.tile_entities.get_mut(&at) {
                if let Some(l) = sign.lines.get_mut(*line) { *l = text.chars().take(crate::tile_entity::LINE_CHARS).collect(); }
            }
        }
        WindowAction::Close => {
            using::close_window(world, e);
            let Some((x, y, z)) = e.player_mut().editing_sign.take() else { return };
            world.touch_tile_entity(x, y, z);
            world.events.push(crate::events::Event::TileEntityChanged { x, y, z });
        }
    }
}

/// The slots of the open window, for drawing.
pub fn open_slots(e: &Entity) -> Option<(Screen, &Container)> { e.player().window.as_ref().map(|w| (w.at, &w.slots)) }
