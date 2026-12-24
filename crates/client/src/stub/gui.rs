//! Enough menus to start, pause and leave a game.

use crate::input::key;
use crate::plug::*;
use crate::render::Blend;

const WHITE: [f32; 4] = [1.0; 4];
const CHAT_TICKS: i32 = 200;

struct Button {
    rect: [i32; 4],
    label: String,
    action: GuiAction,
}

#[derive(Default)]
pub struct Menus {
    open: Option<Screen>,
    buttons: Vec<Button>,
    typed: String,
    chat: Vec<(String, i32)>,
    overlay: Option<(String, i32)>,
}

impl Menus {
    fn layout(&mut self, ctx: &GuiContext) {
        let x = ctx.size.width / 2 - 100;
        let mut entries: Vec<(&str, GuiAction)> = Vec::new();
        match &self.open {
            Some(Screen::MainMenu) => {
                let world = StartRequest::Local { folder: "World1".into(), name: "World 1".into(), seed: 1 };
                entries.push(("Singleplayer", GuiAction::Start(world)));
                entries.push(("Quit Game", GuiAction::Quit));
            }
            Some(Screen::Pause) => {
                entries.push(("Back to game", GuiAction::Resume));
                entries.push(("Save and quit to title", GuiAction::LeaveWorld));
            }
            Some(Screen::GameOver) => {
                entries.push(("Respawn", GuiAction::Respawn));
                entries.push(("Title menu", GuiAction::LeaveWorld));
            }
            Some(Screen::Disconnected { .. }) => entries.push(("Back to title screen", GuiAction::Open(Screen::MainMenu))),
            _ => {}
        }
        let top = ctx.size.height / 4 + 48;
        self.buttons = entries
            .into_iter()
            .enumerate()
            .map(|(i, (label, action))| Button { rect: [x, top + i as i32 * 24, 200, 20], label: label.into(), action })
            .collect();
    }
}

fn fill(out: &mut Vec<Batch>, rect: [i32; 4], color: [f32; 4]) {
    let mut batch = Batch::gui("");
    let [x, y, w, h] = rect.map(|v| v as f32);
    batch.rect(x, y, x + w, y + h, 0.0, [0.0; 4], color);
    out.push(batch);
}

/// Part of a 256x256 texture at its own size.
fn sprite(out: &mut Vec<Batch>, texture: &str, x: i32, y: i32, u: i32, v: i32, w: i32, h: i32, blend: Blend) {
    let mut batch = Batch { blend, ..Batch::gui(texture) };
    let uv = [u, v, u + w, v + h].map(|n| n as f32 / 256.0);
    batch.rect(x as f32, y as f32, (x + w) as f32, (y + h) as f32, 0.0, uv, WHITE);
    out.push(batch);
}

/// Fixed-width text; the real font has per-letter widths.
fn text(out: &mut Vec<Batch>, text: &str, x: i32, y: i32) {
    for (offset, shade) in [(1.0, 0.25), (0.0, 1.0)] {
        let mut batch = Batch::gui("font/default.png");
        for (i, c) in text.chars().enumerate().filter(|(_, c)| c.is_ascii_graphic()) {
            let (u, v) = ((c as u32 % 16) as f32 / 16.0, (c as u32 / 16) as f32 / 16.0);
            let (px, py) = ((x + i as i32 * 6) as f32 + offset, y as f32 + offset);
            batch.rect(px, py, px + 8.0, py + 8.0, 0.0, [u, v, u + 0.0625, v + 0.0625], [shade, shade, shade, 1.0]);
        }
        out.push(batch);
    }
}

fn centred(out: &mut Vec<Batch>, line: &str, middle: i32, y: i32) {
    text(out, line, middle - line.chars().count() as i32 * 3, y);
}

impl Gui for Menus {
    fn open(&mut self, screen: Option<Screen>, ctx: &mut GuiContext) {
        self.open = screen;
        self.typed.clear();
        self.layout(ctx);
    }

    fn screen(&self) -> Option<ScreenInfo> {
        let (name, pauses_game, passes_input, key_repeat) = match self.open.as_ref()? {
            Screen::MainMenu => ("MainMenu", true, false, false),
            Screen::Pause => ("Pause", true, false, false),
            Screen::GameOver => ("GameOver", false, false, false),
            Screen::Sleeping => ("Sleeping", false, false, true),
            Screen::Inventory => ("Inventory", false, true, false),
            Screen::Chat => ("Chat", false, false, true),
            Screen::Disconnected { .. } => ("Disconnected", true, false, false),
            Screen::Block { .. } => ("Block", false, false, false),
            Screen::Window { .. } => ("Window", false, false, false),
        };
        Some(ScreenInfo { name: name.into(), pauses_game, passes_input, key_repeat })
    }

    fn resize(&mut self, ctx: &mut GuiContext) {
        self.layout(ctx);
    }

    fn key(&mut self, ch: char, code: i32, ctx: &mut GuiContext) {
        let closes = !matches!(self.open, Some(Screen::MainMenu | Screen::GameOver | Screen::Sleeping | Screen::Disconnected { .. }));
        if code == key::ESCAPE && closes {
            let own_escape = matches!(self.open, Some(Screen::Chat | Screen::Inventory));
            ctx.actions.push(if own_escape { GuiAction::Close } else { GuiAction::Resume });
        } else if self.open == Some(Screen::Inventory) && code == ctx.options.key(crate::options::Bind::Inventory) {
            ctx.actions.push(GuiAction::Close);
        } else if self.open == Some(Screen::Chat) {
            match code {
                key::RETURN => {
                    if !self.typed.trim().is_empty() {
                        ctx.actions.push(GuiAction::Chat(self.typed.trim().into()));
                    }
                    ctx.actions.push(GuiAction::Close);
                }
                key::BACK => drop(self.typed.pop()),
                _ if (' '..='~').contains(&ch) && self.typed.len() < 100 => self.typed.push(ch),
                _ => {}
            }
        }
    }

    fn mouse_down(&mut self, x: i32, y: i32, button: i32, ctx: &mut GuiContext) {
        let inside = |[bx, by, w, h]: [i32; 4]| x >= bx && y >= by && x < bx + w && y < by + h;
        if let Some(hit) = self.buttons.iter().find(|b| button == 0 && inside(b.rect)) {
            ctx.actions.push(GuiAction::Click);
            ctx.actions.push(hit.action.clone());
        }
    }

    fn mouse_up(&mut self, _: i32, _: i32, _: i32, _: &mut GuiContext) {}

    fn tick_hud(&mut self, _: &mut GuiContext) {
        self.chat.iter_mut().for_each(|line| line.1 -= 1);
        self.chat.retain(|line| line.1 > 0);
        self.overlay = self.overlay.take().filter(|o| o.1 > 1).map(|(text, left)| (text, left - 1));
    }

    fn tick_screen(&mut self, ctx: &mut GuiContext) {
        let dead = ctx.session.as_ref().is_some_and(|s| s.player().health <= 0);
        if dead && self.open == Some(Screen::Inventory) {
            ctx.actions.push(GuiAction::Close);
        }
    }

    fn chat_line(&mut self, text: &str) {
        self.chat.push((text.into(), CHAT_TICKS));
    }

    fn overlay(&mut self, text: &str, _rainbow: bool) {
        self.overlay = Some((text.into(), 60));
    }

    fn draw(&mut self, frame: &GuiFrame, ctx: &mut GuiContext, out: &mut Vec<Batch>) {
        let (w, h) = (ctx.size.width, ctx.size.height);
        if let Some(p) = frame.loading {
            centred(out, &p.title, w / 2, h / 2 - 20);
            centred(out, &p.stage, w / 2, h / 2 + 4);
            if p.percent >= 0 {
                fill(out, [w / 2 - 50, h / 2 + 16, 100, 2], [0.5, 0.5, 0.5, 1.0]);
                fill(out, [w / 2 - 50, h / 2 + 16, p.percent, 2], [0.5, 1.0, 0.5, 1.0]);
            }
            return;
        }
        if frame.in_world && !frame.hide_hud {
            sprite(out, "gui/gui.png", w / 2 - 91, h - 22, 0, 0, 182, 22, Blend::Alpha);
            sprite(out, "gui/icons.png", w / 2 - 7, h / 2 - 7, 0, 0, 16, 16, Blend::Invert);
            if let Some(p) = ctx.session.as_ref().map(|s| s.player()) {
                text(out, &format!("{} hp", p.health), w / 2 - 91, h - 34);
                if let Some(debug) = &frame.debug {
                    text(out, &format!("Melon Beta 1.7.3 ({})", debug.fps), 2, 2);
                    text(out, &format!("x: {} y: {} z: {}", p.pos[0], p.pos[1], p.pos[2]), 2, 64);
                }
            }
            for (i, (line, _)) in self.chat.iter().rev().take(10).enumerate() {
                text(out, line, 2, h - 48 - i as i32 * 9);
            }
            if let Some((line, _)) = &self.overlay {
                centred(out, line, w / 2, h - 52);
            }
        }
        match &self.open {
            None => return,
            Some(Screen::Chat) => {
                fill(out, [2, h - 14, w - 4, 12], [0.0, 0.0, 0.0, 0.5]);
                text(out, &format!("> {}_", self.typed), 4, h - 12);
                return;
            }
            Some(_) if frame.in_world => fill(out, [0, 0, w, h], [0.06, 0.06, 0.06, 0.75]),
            Some(_) => fill(out, [0, 0, w, h], [0.15, 0.15, 0.15, 1.0]),
        }
        let title = match &self.open {
            Some(Screen::MainMenu) => "Melon".into(),
            Some(Screen::Pause) => "Game menu".into(),
            Some(Screen::GameOver) => "Game over!".into(),
            Some(Screen::Disconnected { title, reason }) => {
                centred(out, reason, w / 2, h / 4 + 20);
                title.clone()
            }
            _ => self.screen().map(|s| s.name).unwrap_or_default(),
        };
        centred(out, &title, w / 2, h / 4);
        for button in &self.buttons {
            let [x, y, bw, bh] = button.rect;
            let (mx, my) = frame.mouse;
            let hover = mx >= x && my >= y && mx < x + bw && my < y + bh;
            let v = if hover { 86 } else { 66 };
            sprite(out, "gui/gui.png", x, y, 0, v, 100, bh, Blend::Alpha);
            sprite(out, "gui/gui.png", x + 100, y, 100, v, 100, bh, Blend::Alpha);
            centred(out, &button.label, x + bw / 2, y + 6);
        }
    }
}
