//! Title screen, multiplayer address, yes/no questions and plain message screens.

use super::super::canvas::{Canvas, WHITE};
use super::super::lang::{civil, java_trim};
use super::super::widgets::{Button, TextField};
use super::super::{Action, Buttons, Cx, Nav, Screen};
use super::{Connecting, OptionsMenu, SelectWorld, TexturePacks};
use melon_core::math_helper;

const LOGO: &str = "/title/mclogo.png";

pub struct Title {
    buttons: Buttons,
    splash: String,
}

impl Title {
    pub fn new(splash: &str) -> Self {
        Self { buttons: Buttons::default(), splash: splash.into() }
    }
}

impl Screen for Title {
    fn name(&self) -> &'static str {
        "title"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }

    fn init(&mut self, cx: &mut Cx) {
        let (_, month, day, ..) = civil(cx.now + cx.view.utc_offset);
        let special = match (month, day) {
            (11, 9) => Some("Happy birthday, ez!"),
            (6, 1) => Some("Happy birthday, Notch!"),
            (12, 24) => Some("Merry X-mas!"),
            (1, 1) => Some("Happy new year!"),
            _ => None,
        };
        if let Some(s) = special {
            self.splash = s.into();
        }
        let (x, y) = (cx.w / 2 - 100, cx.h / 4 + 48);
        let mut multiplayer = Button::new(2, x, y + 24, &cx.text("menu.multiplayer"));
        multiplayer.enabled = cx.view.logged_in;
        let mut list = vec![Button::new(1, x, y, &cx.text("menu.singleplayer")), multiplayer, Button::new(3, x, y + 48, &cx.text("menu.mods"))];
        if cx.view.applet {
            list.push(Button::new(0, x, y + 72, &cx.text("menu.options")));
        } else {
            list.push(Button::sized(0, x, y + 84, 98, &cx.text("menu.options")));
            list.push(Button::sized(4, x + 102, y + 84, 98, &cx.text("menu.quit")));
        }
        self.buttons.set(list);
    }

    fn click(&mut self, cx: &mut Cx, id: i32) {
        match id {
            0 => cx.open(OptionsMenu::default()),
            1 => cx.open(SelectWorld::default()),
            2 => cx.open(Multiplayer::default()),
            3 => cx.open(TexturePacks::default()),
            _ => cx.act(Action::Quit),
        }
    }

    // Escape does nothing here.
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        c.color = WHITE;
        let x = cx.w / 2 - 137;
        c.tex(LOGO, x, 30, 0, 0, 155, 44);
        c.tex(LOGO, x + 155, 30, 0, 45, 155, 44);

        let font = &cx.res.font;
        c.push();
        c.translate((cx.w / 2 + 90) as f32, 70.0, 0.0);
        c.rotate(-20.0, 0.0, 0.0, 1.0);
        let phase = cx.now.rem_euclid(1000) as f32 / 1000.0;
        let pulse = 1.8 - (math_helper::sin(phase * std::f32::consts::PI * 2.0) * 0.1).abs();
        let s = pulse * 100.0 / (font.width(&self.splash) + 32) as f32;
        c.scale(s, s, s);
        font.draw_centered(c, &self.splash, 0, -8, 0xffff00);
        c.pop();

        font.draw_shadow(c, "Minecraft Beta 1.7.3", 2, 2, 0x505050);
        let copyright = "Copyright Mojang AB. Do not distribute.";
        font.draw_shadow(c, copyright, cx.w - font.width(copyright) - 2, cx.h - 10, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct Multiplayer {
    buttons: Buttons,
    address: Option<TextField>,
}

/// Splits `host`, `host:port` or `[v6]:port`. A bad port falls back to the default.
fn parse_address(text: &str) -> (String, i32) {
    let bracketed = text.strip_prefix('[').and_then(|t| t.split_once(']'));
    let parts: Vec<&str> = match bracketed {
        Some((host, rest)) => std::iter::once(host).chain(java_trim(rest).strip_prefix(':')).collect(),
        None => text.trim_end_matches(':').split(':').collect(),
    };
    let port = |s: &str| java_trim(s).parse().unwrap_or(25565);
    match parts[..] {
        [host] => (host.into(), 25565),
        [host, p] => (host.into(), port(p)),
        _ => (text.into(), 25565),
    }
}

impl Screen for Multiplayer {
    fn name(&self) -> &'static str {
        "multiplayer"
    }
    fn key_repeat(&self) -> bool {
        true
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn tick(&mut self, _cx: &mut Cx) {
        self.address.iter_mut().for_each(TextField::tick);
    }

    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 100, cx.h / 4);
        let address = cx.view.options.last_server.replace('_', ":");
        let mut connect = Button::new(0, x, y + 108, &cx.text("multiplayer.connect"));
        connect.enabled = !address.is_empty();
        self.buttons.set([connect, Button::new(1, x, y + 132, &cx.text("gui.cancel"))]);
        self.address = Some(TextField::new(x, y + 58, &address, 128, true));
    }

    fn click(&mut self, cx: &mut Cx, id: i32) {
        if id == 1 {
            return cx.nav(Nav::Back);
        }
        let text = self.address.as_ref().map_or("", |f| java_trim(&f.text)).to_string();
        cx.view.options.last_server = text.replace(':', "_");
        cx.act(Action::SaveOptions);
        let (host, port) = parse_address(&text);
        cx.act(Action::Connect { host, port });
        cx.open(Connecting::default());
    }

    fn key(&mut self, cx: &mut Cx, ch: char, code: i32) {
        let Some(f) = &mut self.address else { return };
        f.key(cx, ch, code);
        let ready = !f.text.is_empty();
        if ch == '\r' && self.buttons.list[0].enabled {
            self.click(cx, 0);
        }
        self.buttons.list[0].enabled = ready;
    }

    fn mouse_down(&mut self, cx: &mut Cx, mx: i32, my: i32, button: i32) {
        self.press_buttons(cx, mx, my, button);
        self.address.iter_mut().for_each(|f| f.mouse_down(mx, my));
    }

    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        let font = &cx.res.font;
        let (x, y) = (cx.w / 2 - 140, cx.h / 4);
        font.draw_centered(c, &cx.text("multiplayer.title"), cx.w / 2, y - 40, 0xffffff);
        for (key, dy) in [("multiplayer.info1", 0), ("multiplayer.info2", 9), ("multiplayer.ipinfo", 36)] {
            font.draw_shadow(c, &cx.text(key), x, y + dy, 0xa0a0a0);
        }
        if let Some(f) = &self.address {
            f.draw(cx, c);
        }
        self.buttons.draw(cx, c, mx, my);
    }
}

/// Yes/no question. The screen below gets the answer.
pub struct Confirm {
    buttons: Buttons,
    lines: [String; 2],
    labels: [String; 2],
    index: i32,
}

impl Confirm {
    pub fn new(lines: [String; 2], labels: [String; 2], index: i32) -> Self {
        Self { buttons: Buttons::default(), lines, labels, index }
    }
}

impl Screen for Confirm {
    fn name(&self) -> &'static str {
        "confirm"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        let (x, y) = (cx.w / 2 - 155, cx.h / 6 + 96);
        self.buttons.set([Button::sized(0, x, y, 150, &self.labels[0]), Button::sized(1, x + 160, y, 150, &self.labels[1])]);
    }
    fn click(&mut self, cx: &mut Cx, id: i32) {
        cx.nav(Nav::Answer(id == 0, self.index));
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        cx.res.font.draw_centered(c, &self.lines[0], cx.w / 2, 70, 0xffffff);
        cx.res.font.draw_centered(c, &self.lines[1], cx.w / 2, 90, 0xffffff);
        self.buttons.draw(cx, c, mx, my);
    }
}

/// Centred heading over grey paragraphs, given as (line offset, text).
fn message(cx: &Cx, c: &mut Canvas, heading: &str, lines: &[(i32, &str)]) {
    cx.background(c);
    let y = cx.h / 4;
    cx.res.font.draw_centered(c, heading, cx.w / 2, y - 40, 0xffffff);
    for (dy, line) in lines {
        cx.res.font.draw_shadow(c, line, cx.w / 2 - 140, y + dy, 0xa0a0a0);
    }
}

/// Another process has the same world open.
#[derive(Default)]
pub struct Conflict {
    buttons: Buttons,
}

impl Screen for Conflict {
    fn name(&self) -> &'static str {
        "conflict"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        self.buttons.set([Button::new(0, cx.w / 2 - 100, cx.h / 4 + 132, "Back to title screen")]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        cx.nav(Nav::Title);
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        let lines = [
            (0, "Minecraft detected a conflict in the level save data."),
            (18, "This could be caused by two copies of the game"),
            (27, "accessing the same level."),
            (45, "To prevent level corruption, the current game has quit."),
        ];
        message(cx, c, "Level save conflict", &lines);
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct OutOfMemory {
    buttons: Buttons,
}

impl Screen for OutOfMemory {
    fn name(&self) -> &'static str {
        "memory"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, _mx: i32, _my: i32, _partial: f32) {
        let lines = [
            (0, "Minecraft has run out of memory."),
            (18, "This could be caused by a bug in the game or by the"),
            (27, "Java Virtual Machine not being allocated enough"),
            (36, "memory. If you are playing in a web browser, try"),
            (45, "downloading the game and playing it offline."),
            (63, "To prevent level corruption, the current game has quit."),
            (81, "Please restart the game."),
        ];
        message(cx, c, "Out of memory!", &lines);
    }
}

/// Two lines on a red background, without a way out.
pub struct ErrorText {
    buttons: Buttons,
    lines: [String; 2],
}

impl ErrorText {
    pub fn new(first: &str, second: &str) -> Self {
        Self { buttons: Buttons::default(), lines: [first.into(), second.into()] }
    }
}

impl Screen for ErrorText {
    fn name(&self) -> &'static str {
        "error"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, _mx: i32, _my: i32, _partial: f32) {
        c.gradient(0, 0, cx.w, cx.h, 0xff40_2020, 0xff50_1010);
        cx.res.font.draw_centered(c, &self.lines[0], cx.w / 2, 90, 0xffffff);
        cx.res.font.draw_centered(c, &self.lines[1], cx.w / 2, 110, 0xffffff);
    }
}
