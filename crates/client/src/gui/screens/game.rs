//! Screens over a running world: pause, chat, sleep, death, sign editing and achievements.

use super::super::canvas::{Canvas, Corner, WHITE};
use super::super::data::ACHIEVEMENT_NAMES;
use super::super::icon::draw_icon_tinted;
use super::super::lang::java_trim;
use super::super::options::BIND_INVENTORY;
use super::super::tables::{ACHIEVEMENTS, ACHIEVEMENT_BOUNDS};
use super::super::widgets::{backspace, Button};
use super::super::{Action, Buttons, Cx, Nav, Screen};
use super::{OptionsMenu, Statistics};
use crate::render::Blend;
use melon_core::java_random::JavaRandom;
use melon_core::math_helper;

#[derive(Default)]
pub struct Pause {
    buttons: Buttons,
    ticks: i32,
}

impl Screen for Pause {
    fn name(&self) -> &'static str {
        "pause"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 4 - 16);
        let leave = if cx.view.remote { "Disconnect" } else { "Save and quit to title" };
        self.buttons.set([
            Button::new(1, x, y + 120, leave),
            Button::new(4, x, y + 24, "Back to game"),
            Button::new(0, x, y + 96, "Options..."),
            Button::sized(5, x, y + 48, 98, &cx.text("gui.achievements")),
            Button::sized(6, x + 102, y + 48, 98, &cx.text("gui.stats")),
        ]);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        match id {
            0 => cx.open(OptionsMenu::default()),
            1 => {
                if cx.view.remote {
                    cx.act(Action::Disconnect);
                }
                cx.act(Action::LeaveWorld);
                cx.nav(Nav::Title);
            }
            4 => cx.nav(Nav::Resume),
            5 => cx.open(Achievements::default()),
            _ => cx.open(Statistics::default()),
        }
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.ticks += 1;
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, partial: f32) {
        cx.background(c);
        if cx.view.saving || self.ticks < 20 {
            let phase = ((self.ticks % 10) as f32 + partial) / 10.0;
            let level = math_helper::sin(phase * std::f32::consts::PI * 2.0) * 0.2 + 0.8;
            let grey = (255.0 * level) as u32;
            cx.res.font.draw_shadow(c, "Saving level..", 8, cx.h - 16, grey << 16 | grey << 8 | grey);
        }
        cx.res.font.draw_centered(c, "Game menu", cx.w / 2, 40, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

/// The input line shared by the chat and sleep screens.
#[derive(Default)]
struct ChatLine {
    text: String,
    ticks: i32,
}

impl ChatLine {
    fn key(&mut self, cx: &Cx, ch: char, code: i32) {
        if code == 14 {
            backspace(&mut self.text);
        }
        if cx.res.font.allows(ch) && self.text.chars().count() < 100 {
            self.text.push(ch);
        }
    }
    fn send(&self, cx: &mut Cx) {
        let text = java_trim(&self.text);
        if !text.is_empty() {
            cx.act(Action::Chat(text.into()));
        }
    }
    fn draw(&self, cx: &Cx, c: &mut Canvas) {
        c.fill(2, cx.h - 14, cx.w - 2, cx.h - 2, 0x8000_0000);
        let caret = if self.ticks / 6 % 2 == 0 { "_" } else { "" };
        cx.res.font.draw_shadow(c, &format!("> {}{caret}", self.text), 4, cx.h - 12, 0xe0e0e0);
    }
}

#[derive(Default)]
pub struct Chat {
    buttons: Buttons,
    line: ChatLine,
}

impl Screen for Chat {
    fn name(&self) -> &'static str {
        "chat"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn shows_chat(&self) -> bool {
        true
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.line.ticks += 1;
    }
    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        match code {
            1 => cx.nav(Nav::Close),
            28 => {
                self.line.send(cx);
                cx.nav(Nav::Close);
            }
            _ => self.line.key(cx, ch, code),
        }
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, _mx: i32, _my: i32, _partial: f32) {
        self.line.draw(cx, c);
    }
}

/// Chat with a "leave bed" button.
#[derive(Default)]
pub struct Sleep {
    buttons: Buttons,
    line: ChatLine,
}

impl Screen for Sleep {
    fn name(&self) -> &'static str {
        "sleep"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn shows_chat(&self) -> bool {
        true
    }
    fn init(&mut self, cx: &mut Cx) {
        self.buttons.set([Button::new(1, cx.w / 2 - 100, cx.h - 40, &cx.text("multiplayer.stopSleeping"))]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        cx.act(Action::LeaveBed);
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.line.ticks += 1;
    }
    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        match code {
            1 => cx.act(Action::LeaveBed),
            28 => {
                self.line.send(cx);
                self.line.text.clear();
            }
            _ => self.line.key(cx, ch, code),
        }
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        self.line.draw(cx, c);
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct Death {
    buttons: Buttons,
}

impl Screen for Death {
    fn name(&self) -> &'static str {
        "death"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn pauses_game(&self) -> bool {
        false
    }
    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 4);
        let mut menu = Button::new(2, x, y + 96, "Title menu");
        menu.enabled = cx.view.logged_in;
        self.buttons.set([Button::new(1, x, y + 72, "Respawn"), menu]);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == 1 {
            // The host revives the player; until then the player still counts as dead.
            cx.view.player.health = cx.view.player.health.max(1);
            cx.act(Action::Respawn);
            cx.nav(Nav::Close);
        } else {
            cx.act(Action::LeaveWorld);
            cx.nav(Nav::Title);
        }
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        c.gradient(0, 0, cx.w, cx.h, 0x6050_0000, 0xa080_3030);
        c.push();
        c.scale(2.0, 2.0, 2.0);
        cx.res.font.draw_centered(c, "Game over!", cx.w / 2 / 2, 30, 0xffffff);
        c.pop();
        cx.res.font.draw_centered(c, &format!("Score: &e{}", cx.view.player.score), cx.w / 2, 100, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

pub struct EditSign {
    buttons: Buttons,
    lines: [String; 4],
    line: usize,
    ticks: i32,
    /// Wall sign rather than one on a post.
    wall: bool,
    metadata: i32,
}

impl EditSign {
    pub fn new(lines: [String; 4], wall: bool, metadata: i32) -> Self {
        Self { buttons: Buttons::default(), lines, line: 0, ticks: 0, wall, metadata }
    }

    /// Beta writes straight on the sign, so what a server puts there replaces the text, and typing goes on from it.
    fn read(&mut self, cx: &Cx) {
        if let Some(lines) = &cx.view.sign {
            self.lines.clone_from(lines);
        }
    }
}

const SIGN: &str = "/item/sign.png";

/// Unlit textured box on a 64x32 sheet, `size` in texels, `corner` its lowest corner.
fn model_box(c: &mut Canvas, corner: [f32; 3], size: [f32; 3], uv: [f32; 2]) {
    let [w, h, d] = size;
    let [u, v] = uv;
    // Corners as x, y, z bits in drawing order, then the texel rectangle.
    let faces: [([u8; 4], [f32; 4]); 6] = [
        ([5, 1, 3, 7], [d + w, d, d, h]),
        ([0, 4, 6, 2], [0.0, d, d, h]),
        ([5, 4, 0, 1], [d, 0.0, w, d]),
        ([3, 2, 6, 7], [d + w, 0.0, w, d]),
        ([1, 0, 2, 3], [d, d, w, h]),
        ([4, 5, 7, 6], [d + w + d, d, w, h]),
    ];
    const INSET: [f32; 2] = [0.1 / 64.0, 0.1 / 32.0];
    for (bits, [fu, fv, fw, fh]) in faces {
        let (u0, u1) = ((u + fu) / 64.0 + INSET[0], (u + fu + fw) / 64.0 - INSET[0]);
        let (v0, v1) = ((v + fv) / 32.0 + INSET[1], (v + fv + fh) / 32.0 - INSET[1]);
        let uvs = [[u1, v0], [u0, v0], [u0, v1], [u1, v1]];
        let quad: [Corner; 4] = std::array::from_fn(|i| {
            let p = std::array::from_fn(|k| (corner[k] + if bits[i] >> k & 1 == 1 { size[k] } else { 0.0 }) * 0.0625);
            (p, uvs[i])
        });
        c.quad(SIGN, quad, WHITE);
    }
}

impl Screen for EditSign {
    fn name(&self) -> &'static str {
        "sign"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        self.buttons.set([Button::new(0, cx.w / 2 - 100, cx.h / 4 + 120, "Done")]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        self.read(cx);
        cx.act(Action::SignDone(self.lines.clone()));
        cx.nav(Nav::Close);
    }
    fn on_close(&mut self, cx: &mut Cx) {
        if cx.view.remote {
            self.read(cx);
            cx.act(Action::SendSign(self.lines.clone()));
        }
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.ticks += 1;
    }
    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        self.read(cx);
        match code {
            200 => self.line = (self.line + 3) % 4,
            208 | 28 => self.line = (self.line + 1) % 4,
            14 => backspace(&mut self.lines[self.line]),
            _ => {}
        }
        let line = &mut self.lines[self.line];
        if cx.res.font.allows(ch) && line.chars().count() < 15 {
            line.push(ch);
        }
        cx.act(Action::SignTyped(self.lines.clone()));
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        self.read(cx);
        cx.background(c);
        let font = &cx.res.font;
        font.draw_centered(c, "Edit sign message:", cx.w / 2, 40, 0xffffff);
        c.push();
        c.translate((cx.w / 2) as f32, 0.0, 50.0);
        c.scale(-93.75, -93.75, -93.75);
        c.rotate(180.0, 0.0, 1.0, 0.0);
        let turn = match (self.wall, self.metadata) {
            (false, m) => (m * 360) as f32 / 16.0,
            (true, 2) => 180.0,
            (true, 4) => 90.0,
            (true, 5) => -90.0,
            _ => 0.0,
        };
        // Turned to face the viewer, then drawn as the world renderer would.
        c.rotate(turn, 0.0, 1.0, 0.0);
        c.translate(0.0, -1.0625, 0.0);
        let s = 2.0f32 / 3.0;
        c.translate(0.0, -0.75 + 0.75 * s, 0.0);
        c.rotate(-turn, 0.0, 1.0, 0.0);
        if self.wall {
            c.translate(0.0, -0.3125, -0.4375);
        }
        c.push();
        c.scale(s, -s, -s);
        model_box(c, [-12.0, -14.0, -1.0], [24.0, 12.0, 2.0], [0.0, 0.0]);
        if !self.wall {
            model_box(c, [-1.0, -2.0, -1.0], [2.0, 14.0, 2.0], [0.0, 14.0]);
        }
        c.pop();
        c.translate(0.0, 0.5 * s, 0.07 * s);
        let t = 0.016666668 * s;
        c.scale(t, -t, t);
        c.depth_mask = false;
        for (i, line) in self.lines.iter().enumerate() {
            let marked = self.ticks / 6 % 2 == 0 && i == self.line;
            let text = if marked { format!("> {line} <") } else { line.clone() };
            font.draw(c, &text, -font.width(&text) / 2, i as i32 * 10 - 20, 0);
        }
        c.depth_mask = true;
        c.color = WHITE;
        c.pop();
        self.buttons.draw(cx, c, mx, my);
    }
}

/// The achievement map, dragged with the mouse.
pub struct Achievements {
    buttons: Buttons,
    /// Drawn position now and one tick ago, and the one it glides to.
    pos: [f64; 2],
    last: [f64; 2],
    target: [f64; 2],
    /// Mouse of the frame before while dragging.
    drag: Option<(i32, i32)>,
}

const MAP_W: i32 = 256;
const MAP_H: i32 = 202;
/// Part of the map the frame shows.
const VIEW: (i32, i32) = (224, 155);
const FRAME: &str = "/achievement/bg.png";

impl Default for Achievements {
    fn default() -> Self {
        let start = [(ACHIEVEMENTS[0].x * 24 - 82) as f64, (ACHIEVEMENTS[0].y * 24 - 70) as f64];
        Self { buttons: Buttons::default(), pos: start, last: start, target: start, drag: None }
    }
}

/// Lowest and one past the highest scroll position, per axis.
fn limits() -> [(i32, i32); 2] {
    let [x0, y0, x1, y1] = ACHIEVEMENT_BOUNDS;
    [(x0 * 24 - 112, x1 * 24 - 77), (y0 * 24 - 112, y1 * 24 - 77)]
}

/// Slow pulse of achievements that can be reached next.
fn pulse(now: i64) -> f64 {
    (now.rem_euclid(600) as f64 / 600.0 * std::f64::consts::PI * 2.0).sin()
}

impl Achievements {
    fn follow_mouse(&mut self, cx: &Cx, mx: i32, my: i32) {
        if !cx.mouse_down {
            self.drag = None;
            return;
        }
        let (x, y) = ((cx.w - MAP_W) / 2 + 8, (cx.h - MAP_H) / 2 + 17);
        if mx >= x && mx < x + VIEW.0 && my >= y && my < y + VIEW.1 {
            if let Some((px, py)) = self.drag {
                self.pos[0] -= (mx - px) as f64;
                self.pos[1] -= (my - py) as f64;
                self.last = self.pos;
                self.target = self.pos;
            }
            self.drag = Some((mx, my));
        }
        for (t, (lo, hi)) in self.target.iter_mut().zip(limits()) {
            *t = t.max(lo as f64);
            if *t >= hi as f64 {
                *t = (hi - 1) as f64;
            }
        }
    }

    /// Fake terrain behind the map: grass-less layers of dirt, stone and ores over bedrock.
    fn draw_terrain(&self, c: &mut Canvas, x: i32, y: i32, scroll: [i32; 2]) {
        let (col, row) = ((scroll[0] + 288) >> 4, (scroll[1] + 288) >> 4);
        let (dx, dy) = ((scroll[0] + 288) % 16, (scroll[1] + 288) % 16);
        let mut random = JavaRandom::new(0);
        for r in (0..).take_while(|r| r * 16 - dy < VIEW.1) {
            let depth = row + r;
            let light = 0.6 - depth as f32 / 25.0 * 0.3;
            c.color = [light, light, light, 1.0];
            for q in (0..).take_while(|q| q * 16 - dx < VIEW.0) {
                random.set_seed((1234 + col + q) as i64);
                random.next_i32();
                let n = random.next_i32_bound(1 + depth) + depth / 2;
                let icon = match n {
                    _ if n > 37 || depth == 35 => 17,
                    22 if random.next_i32_bound(2) == 0 => 50,
                    22 => 51,
                    10 => 33,
                    8 => 34,
                    5.. => 1,
                    1..=4 => 2,
                    _ => 18,
                };
                c.tex("/terrain.png", x + q * 16 - dx, y + r * 16 - dy, icon % 16 << 4, icon >> 4 << 4, 16, 16);
            }
        }
    }

    /// Draws the map and returns the achievement under the mouse.
    fn draw_map(&self, cx: &Cx, c: &mut Canvas, x: i32, y: i32, scroll: [i32; 2], mx: i32, my: i32) -> Option<usize> {
        let taken = |i: usize| cx.view.has_achievement(i as i32);
        let open = |i: usize| ACHIEVEMENTS[i].parent < 0 || taken(ACHIEVEMENTS[i].parent as usize);
        c.depth_always = true;
        self.draw_terrain(c, x, y, scroll);
        c.depth_always = false;

        let at = |i: usize| (ACHIEVEMENTS[i].x * 24 - scroll[0], ACHIEVEMENTS[i].y * 24 - scroll[1]);
        for (i, a) in ACHIEVEMENTS.iter().enumerate().filter(|(_, a)| a.parent >= 0) {
            let ((ax, ay), (px, py)) = (at(i), at(a.parent as usize));
            let blink = if pulse(cx.now) > 0.6 { 0xff00_ff00 } else { 0x8200_ff00 };
            let color = if taken(i) {
                0xff70_7070
            } else if open(i) {
                blink
            } else {
                0xff00_0000
            };
            c.hline(ax + 11 + x, px + 11 + x, ay + 11 + y, color);
            c.vline(px + 11 + x, ay + 11 + y, py + 11 + y, color);
        }

        c.lights_on(180.0, 1.0, 0.0, 0.0);
        c.set_lit(false);
        let mut hovered = None;
        for (i, a) in ACHIEVEMENTS.iter().enumerate() {
            let (ax, ay) = at(i);
            if ax < -24 || ay < -24 || ax > VIEW.0 || ay > VIEW.1 {
                continue;
            }
            let grey = |v: f32| [v, v, v, 1.0];
            c.color = if taken(i) {
                WHITE
            } else if open(i) {
                grey(if pulse(cx.now) < 0.6 { 0.6 } else { 0.8 })
            } else {
                grey(0.3)
            };
            let (ax, ay) = (ax + x, ay + y);
            c.tex(FRAME, ax - 2, ay - 2, if a.special { 26 } else { 0 }, 202, 26, 26);
            if !open(i) {
                c.color = grey(0.1);
            }
            c.set_lit(true);
            draw_icon_tinted(c, a.item, a.damage, ax + 3, ay + 3, open(i));
            c.set_lit(false);
            c.color = WHITE;
            let inside = mx >= x && my >= y && mx < x + VIEW.0 && my < y + VIEW.1;
            if inside && mx >= ax && mx <= ax + 22 && my >= ay && my <= ay + 22 {
                hovered = Some(i);
            }
        }
        hovered
    }

    fn draw_tooltip(&self, cx: &Cx, c: &mut Canvas, i: usize, x: i32, y: i32) {
        let font = &cx.res.font;
        let a = &ACHIEVEMENTS[i];
        let name = achievement_name(cx, i);
        let width = font.width(&name).max(120);
        let open = a.parent < 0 || cx.view.has_achievement(a.parent);
        let taken = cx.view.has_achievement(i as i32);
        let body = if open { achievement_text(cx, i) } else { cx.res.lang.format("achievement.requires", &[&achievement_name(cx, a.parent as usize)]) };
        let text_height = font.wrapped_height(&body, width);
        let height = text_height + if open && taken { 12 } else { 0 };
        c.gradient(x - 3, y - 3, x + width + 3, y + height + 15, 0xc000_0000, 0xc000_0000);
        font.draw_wrapped(c, &body, x, y + 12, width, if open { 0xffa0_a0a0 } else { 0xff70_5050 });
        if open && taken {
            font.draw_shadow(c, &cx.text("achievement.taken"), x, y + height + 4, 0xff90_90ff);
        }
        let color = match (open, a.special) {
            (true, true) => 0xffff_ff80,
            (true, false) => 0xffff_ffff,
            (false, true) => 0xff80_8040,
            (false, false) => 0xff80_8080,
        };
        font.draw_shadow(c, &name, x, y, color);
    }
}

fn achievement_name(cx: &Cx, i: usize) -> String {
    super::super::toast::achievement_name(&cx.res.lang, i)
}
fn achievement_text(cx: &Cx, i: usize) -> String {
    super::super::toast::achievement_text(&cx.res.lang, &cx.view.options, i)
}

impl Screen for Achievements {
    fn name(&self) -> &'static str {
        "achievements"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        debug_assert_eq!(ACHIEVEMENTS.len(), ACHIEVEMENT_NAMES.len());
        self.buttons.set([Button::sized(1, cx.w / 2 + 24, cx.h / 2 + 74, 80, &cx.text("gui.done"))]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        cx.nav(Nav::Close);
    }
    fn key(&mut self, cx: &mut Cx, _ch: char, code: i32) {
        if code == 1 || code == cx.view.options.keys[BIND_INVENTORY] {
            cx.nav(Nav::Close);
        }
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.last = self.pos;
        let d = [self.target[0] - self.pos[0], self.target[1] - self.pos[1]];
        let step = if d[0] * d[0] + d[1] * d[1] < 4.0 { 1.0 } else { 0.85 };
        self.pos[0] += d[0] * step;
        self.pos[1] += d[1] * step;
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, partial: f32) {
        self.follow_mouse(cx, mx, my);
        cx.background(c);
        let scroll: [i32; 2] = std::array::from_fn(|k| {
            let (lo, hi) = limits()[k];
            let v = self.last[k] + (self.pos[k] - self.last[k]) * partial as f64;
            (v.floor() as i32).clamp(lo, hi - 1)
        });
        let (x, y) = ((cx.w - MAP_W) / 2, (cx.h - MAP_H) / 2);
        c.push();
        c.translate(0.0, 0.0, -200.0);
        let hovered = self.draw_map(cx, c, x + 16, y + 17, scroll, mx, my);
        c.depth = false;
        c.blend = Blend::Alpha;
        c.color = WHITE;
        c.tex(FRAME, x, y, 0, 0, MAP_W, MAP_H);
        c.pop();
        self.buttons.draw(cx, c, mx, my);
        if let Some(i) = hovered {
            self.draw_tooltip(cx, c, i, mx + 12, my - 4);
        }
        cx.res.font.draw(c, "Achievements", x + 15, y + 5, 0x404040);
        c.depth = true;
    }
}
