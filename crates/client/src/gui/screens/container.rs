//! Slot windows: inventory, workbench, chest, furnace and dispenser.

use super::super::canvas::{Canvas, WHITE};
use super::super::data;
use super::super::icon::{draw_icon, draw_overlay};
use super::super::lang::java_trim;
use super::super::options::BIND_INVENTORY;
use super::super::widgets::tooltip;
use super::super::{Action, Buttons, Cx, Screen, Stack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Inventory,
    Workbench,
    /// Rows of nine: 3 for a chest, 6 for a double chest.
    Chest(i32),
    Furnace,
    Dispenser,
}

const WIDTH: i32 = 176;
const LABEL: u32 = 0x404040;
/// Window outside slot, for throwing the held stack.
const OUTSIDE: i32 = -999;

/// `w` by `h` slots 18 pixels apart.
fn grid(out: &mut Vec<(i32, i32)>, x: i32, y: i32, w: i32, h: i32) {
    out.extend((0..h).flat_map(|r| (0..w).map(move |c| (x + c * 18, y + r * 18))));
}

impl Kind {
    fn height(self) -> i32 {
        match self {
            Kind::Chest(rows) => 114 + rows * 18,
            _ => 166,
        }
    }

    /// Slot corners in Beta's window order, which the network protocol shares.
    pub fn slots(self) -> Vec<(i32, i32)> {
        let mut s = Vec::new();
        let mut inventory_y = 84;
        match self {
            Kind::Inventory => {
                s.push((144, 36));
                grid(&mut s, 88, 26, 2, 2);
                grid(&mut s, 8, 8, 1, 4);
            }
            Kind::Workbench => {
                s.push((124, 35));
                grid(&mut s, 30, 17, 3, 3);
            }
            Kind::Chest(rows) => {
                grid(&mut s, 8, 18, 9, rows);
                inventory_y = 31 + rows * 18;
            }
            Kind::Furnace => s.extend([(56, 17), (56, 53), (116, 35)]),
            Kind::Dispenser => grid(&mut s, 62, 17, 3, 3),
        }
        grid(&mut s, 8, inventory_y, 9, 3);
        grid(&mut s, 8, inventory_y + 58, 9, 1);
        s
    }

    fn texture(self) -> &'static str {
        match self {
            Kind::Inventory => "/gui/inventory.png",
            Kind::Workbench => "/gui/crafting.png",
            Kind::Chest(_) => "/gui/container.png",
            Kind::Furnace => "/gui/furnace.png",
            Kind::Dispenser => "/gui/trap.png",
        }
    }
}

pub struct Container {
    buttons: Buttons,
    kind: Kind,
    title: String,
    slots: Vec<(i32, i32)>,
    announced: bool,
    /// Mouse of the frame before, which the player model looks at.
    last_mouse: (f32, f32),
}

impl Container {
    /// `title` is the chest's name; the others have fixed titles.
    pub fn new(kind: Kind, title: &str) -> Self {
        Self { buttons: Buttons::default(), kind, title: title.into(), slots: kind.slots(), announced: false, last_mouse: (0.0, 0.0) }
    }

    fn corner(&self, cx: &Cx) -> (i32, i32) {
        ((cx.w - WIDTH) / 2, (cx.h - self.kind.height()) / 2)
    }

    fn slot_under(slot: (i32, i32), x: i32, y: i32) -> bool {
        x >= slot.0 - 1 && x < slot.0 + 17 && y >= slot.1 - 1 && y < slot.1 + 17
    }

    fn draw_window(&self, cx: &Cx, c: &mut Canvas, x: i32, y: i32) {
        c.color = WHITE;
        let texture = self.kind.texture();
        let w = &cx.view.window;
        match self.kind {
            Kind::Chest(rows) => {
                c.tex(texture, x, y, 0, 0, WIDTH, rows * 18 + 17);
                c.tex(texture, x, y + rows * 18 + 17, 0, 126, WIDTH, 96);
            }
            _ => c.tex(texture, x, y, 0, 0, WIDTH, 166),
        }
        if self.kind == Kind::Furnace {
            if w.burn > 0 {
                let flame = w.burn * 12 / if w.burn_max == 0 { 200 } else { w.burn_max };
                c.tex(texture, x + 56, y + 48 - flame, 176, 12 - flame, 14, flame + 2);
            }
            c.tex(texture, x + 79, y + 34, 176, 14, w.cook * 24 / 200 + 1, 16);
        }
        if self.kind == Kind::Inventory {
            self.draw_player(c, x + 51, y + 75);
        }
    }

    /// The player model, turned towards the mouse.
    fn draw_player(&self, c: &mut Canvas, x: i32, y: i32) {
        c.push();
        c.translate(x as f32, y as f32, 50.0);
        c.scale(-30.0, 30.0, 30.0);
        c.rotate(180.0, 0.0, 0.0, 1.0);
        c.lights_on(135.0, 0.0, 1.0, 0.0);
        let angle = |d: f32| ((d / 40.0) as f64).atan() as f32;
        let (across, down) = (angle(x as f32 - self.last_mouse.0), angle((y - 50) as f32 - self.last_mouse.1));
        c.rotate(-down * 20.0, 1.0, 0.0, 0.0);
        c.translate(0.0, 1.62, 0.0);
        c.entity(across * 20.0, across * 40.0, -down * 20.0);
        c.pop();
        c.set_lit(false);
    }

    fn draw_slot(&self, cx: &Cx, c: &mut Canvas, index: usize, stack: Option<Stack>) {
        let (x, y) = self.slots[index];
        if let Some(s) = stack {
            draw_icon(c, s.id, s.damage, x, y);
            draw_overlay(c, &cx.res.font, &s, x, y);
        }
    }

    fn labels(&self, cx: &Cx, c: &mut Canvas) {
        let font = &cx.res.font;
        let (title, x, y) = match self.kind {
            Kind::Inventory => return font.draw(c, "Crafting", 86, 16, LABEL),
            Kind::Workbench => ("Crafting", 28, 6),
            Kind::Chest(_) => (self.title.as_str(), 8, 6),
            Kind::Furnace => ("Furnace", 60, 6),
            Kind::Dispenser => ("Dispenser", 60, 6),
        };
        font.draw(c, title, x, y, LABEL);
        font.draw(c, "Inventory", 8, self.kind.height() - 94, LABEL);
    }
}

impl Screen for Container {
    fn name(&self) -> &'static str {
        match self.kind {
            Kind::Inventory => "inventory",
            Kind::Workbench => "workbench",
            Kind::Chest(_) => "chest",
            Kind::Furnace => "furnace",
            Kind::Dispenser => "dispenser",
        }
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn pauses_game(&self) -> bool {
        false
    }

    fn init(&mut self, cx: &mut Cx) {
        if self.kind == Kind::Inventory && !std::mem::replace(&mut self.announced, true) {
            cx.act(Action::OpenedInventory);
        }
    }

    fn mouse_down(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        if button != 0 && button != 1 {
            return;
        }
        let (x, y) = self.corner(cx);
        let outside = mx < x || my < y || mx >= x + WIDTH || my >= y + self.kind.height();
        let under = self.slots.iter().position(|&s| Self::slot_under(s, mx - x, my - y)).map(|i| i as i32);
        if let Some(slot) = if outside { Some(OUTSIDE) } else { under } {
            cx.act(Action::ClickSlot { slot, button, shift: slot != OUTSIDE && cx.shift });
        }
    }
    fn mouse_up(&mut self, _mx: i32, _my: i32, _button: i32) {}

    fn key(&mut self, cx: &mut Cx, _ch: char, code: i32) {
        if code == 1 || code == cx.view.options.keys[BIND_INVENTORY] {
            cx.act(Action::LeaveContainer);
        }
    }
    fn tick(&mut self, cx: &mut Cx) {
        if cx.view.player.health <= 0 {
            cx.act(Action::LeaveContainer);
        }
    }
    fn on_close(&mut self, cx: &mut Cx) {
        cx.act(Action::CloseWindow);
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        let (x, y) = self.corner(cx);
        self.draw_window(cx, c, x, y);
        c.lights_on(120.0, 1.0, 0.0, 0.0);
        c.push();
        c.translate(x as f32, y as f32, 0.0);
        c.color = WHITE;
        let mut hovered = None;
        for i in 0..self.slots.len() {
            let stack = cx.view.window.slots.get(i).copied().flatten();
            self.draw_slot(cx, c, i, stack);
            let slot = self.slots[i];
            if Self::slot_under(slot, mx - x, my - y) {
                hovered = stack;
                c.set_lit(false);
                c.depth = false;
                c.gradient(slot.0, slot.1, slot.0 + 16, slot.1 + 16, 0x80ff_ffff, 0x80ff_ffff);
                c.set_lit(true);
                c.depth = true;
            }
        }
        let held = cx.view.window.cursor;
        if let Some(s) = held {
            c.translate(0.0, 0.0, 32.0);
            draw_icon(c, s.id, s.damage, mx - x - 8, my - y - 8);
            draw_overlay(c, &cx.res.font, &s, mx - x - 8, my - y - 8);
        }
        c.set_lit(false);
        c.depth = false;
        self.labels(cx, c);
        if let (None, Some(s)) = (held, hovered) {
            let key = data::item(s.id).map_or("", |i| i.name_key(s.damage));
            tooltip(cx, c, java_trim(cx.res.lang.name(key)), mx - x + 12, my - y - 12);
        }
        c.pop();
        self.last_mouse = (mx as f32, my as f32);
        c.depth = true;
    }
}
