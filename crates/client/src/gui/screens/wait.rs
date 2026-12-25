//! Connection progress, terrain download, disconnect reasons and the loading screen.

use super::super::canvas::{rgb, Canvas, Layer, WHITE};
use super::super::font::Font;
use super::super::icon::bar;
use super::super::widgets::Button;
use super::super::{Action, Buttons, Cx, Nav, Scaled, Screen};
use crate::app::NOT_SAVED;
use melon_core::net::connection::READ_TIMED_OUT;

/// Waits for the server. [`super::super::View::connection`] turns "connecting" into "logging in".
#[derive(Default)]
pub struct Connecting {
    buttons: Buttons,
}

/// Two centred lines around the middle of the screen.
fn status(cx: &Cx, c: &mut Canvas, first: &str, second: &str) {
    cx.res.font.draw_centered(c, first, cx.w / 2, cx.h / 2 - 50, 0xffffff);
    cx.res.font.draw_centered(c, second, cx.w / 2, cx.h / 2 - 10, 0xffffff);
}

impl Screen for Connecting {
    fn name(&self) -> &'static str {
        "connecting"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        self.buttons.set([Button::new(0, cx.w / 2 - 100, cx.h / 4 + 132, &cx.text("gui.cancel"))]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        cx.act(Action::CancelConnect);
        cx.nav(Nav::Title);
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn tick(&mut self, cx: &mut Cx) {
        cx.act(Action::NetTick);
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        match &cx.view.connection {
            None => status(cx, c, &cx.text("connect.connecting"), ""),
            Some(message) => status(cx, c, &cx.text("connect.authorizing"), message),
        }
        self.buttons.draw(cx, c, mx, my);
    }
}

#[derive(Default)]
pub struct DownloadingTerrain {
    buttons: Buttons,
    ticks: i32,
}

impl Screen for DownloadingTerrain {
    fn name(&self) -> &'static str {
        "downloading"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn tick(&mut self, cx: &mut Cx) {
        self.ticks += 1;
        if self.ticks % 20 == 0 {
            cx.act(Action::KeepAlive);
        }
        cx.act(Action::NetTick);
    }
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, _mx: i32, _my: i32, _partial: f32) {
        c.dirt(cx.w, cx.h, 0);
        cx.res.font.draw_centered(c, &cx.text("multiplayer.downloadingTerrain"), cx.w / 2, cx.h / 2 - 50, 0xffffff);
    }
}

pub struct Disconnected {
    buttons: Buttons,
    title: String,
    reason: String,
    args: Vec<String>,
    /// The reason in lines that fit, for messages of our own.
    wraps: bool,
}

impl Disconnected {
    /// Language keys (or literal text), and the arguments of the reason.
    pub fn new(title: &str, reason: &str, args: &[&str]) -> Self {
        Self { buttons: Buttons::default(), title: title.into(), reason: reason.into(), args: args.iter().map(|s| s.to_string()).collect(), wraps: false }
    }

    /// For a reason as the connection gives it: a language key, or text for the player to read as it is.
    /// What a server or the system says is never looked up, even when it equals a key.
    pub fn because(title: &str, reason: &str) -> Self {
        const GENERIC: &str = "disconnect.genericReason";
        if title != "disconnect.lost" {
            return Self { wraps: title == NOT_SAVED, ..Self::new(title, GENERIC, &[reason]) };
        }
        match reason.strip_prefix(GENERIC).and_then(|r| r.strip_prefix(": ")) {
            Some(error) => Self::new(title, GENERIC, &[&format!("Internal exception: {}", java_exception(error))]),
            None => Self::new(title, reason, &[]),
        }
    }
}

impl Screen for Disconnected {
    fn name(&self) -> &'static str {
        "disconnected"
    }
    fn buttons(&mut self) -> &mut Buttons {
        &mut self.buttons
    }
    fn init(&mut self, cx: &mut Cx) {
        self.buttons.set([Button::new(0, cx.w / 2 - 100, cx.h / 4 + 132, &cx.text("gui.toMenu"))]);
    }
    fn click(&mut self, cx: &mut Cx, _id: i32) {
        cx.nav(Nav::Title);
    }
    fn key(&mut self, _cx: &mut Cx, _ch: char, _code: i32) {}
    fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32, _partial: f32) {
        cx.background(c);
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        // Without arguments the text is shown as it is, percent signs included.
        let reason = if args.is_empty() { cx.text(&self.reason) } else { cx.res.lang.format(&self.reason, &args) };
        if self.wraps {
            status(cx, c, &cx.text(&self.title), "");
            for (i, line) in lines_that_fit(&cx.res.font, &reason, cx.w - 20).iter().enumerate() {
                cx.res.font.draw_centered(c, line, cx.w / 2, cx.h / 2 - 10 + i as i32 * 9, 0xffffff);
            }
        } else {
            status(cx, c, &cx.text(&self.title), &reason);
        }
        self.buttons.draw(cx, c, mx, my);
    }
}

/// Lines no wider than `width`, broken between words where that is possible. The path of a world can be one long word.
fn lines_that_fit(font: &Font, text: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for mut line in font.wrap(text, width) {
        while font.width(line.trim_end()) > width {
            let ends = line.char_indices().map(|(i, _)| i).skip(1);
            let end = ends.take_while(|&i| font.width(&line[..i]) <= width).last().unwrap_or(line.len());
            let rest = line.split_off(end);
            lines.push(std::mem::replace(&mut line, rest));
        }
        lines.push(line);
    }
    lines
}

/// How Java prints a failure of the connection.
fn java_exception(error: &str) -> String {
    // What Windows reports for a connection that the other side broke off.
    if ["(os error 10054)", "(os error 10053)", "(os error 104)"].iter().any(|code| error.ends_with(code)) {
        return "java.net.SocketException: Connection reset".into();
    }
    if error == READ_TIMED_OUT {
        return format!("java.net.SocketTimeoutException: {error}");
    }
    format!("java.io.IOException: {error}")
}

/// Mojang's logo, for as long as the game starts.
pub fn splash(s: Scaled) -> Layer {
    const LOGO: &str = "/title/mojang.png";
    const SIDE: i32 = 256;
    let mut c = Canvas::new();
    // Beta turns the alpha test on right after this picture, so clear parts of a logo show their colour.
    c.alpha_test = false;
    let corner = |x: f64, y: f64, u: f32, v: f32| ([x as f32, y as f32, 0.0], [u, v]);
    let [w, h] = s.visible;
    // The first texel of the picture is the background.
    c.quad(LOGO, [corner(0.0, h, 0.0, 0.0), corner(w, h, 0.0, 0.0), corner(w, 0.0, 0.0, 0.0), corner(0.0, 0.0, 0.0, 0.0)], WHITE);
    let (x, y, side) = (f64::from((s.w - SIDE) / 2), f64::from((s.h - SIDE) / 2), f64::from(SIDE));
    c.quad(LOGO, [corner(x, y + side, 0.0, 1.0), corner(x + side, y + side, 1.0, 1.0), corner(x + side, y, 1.0, 0.0), corner(x, y, 0.0, 0.0)], WHITE);
    c.layer
}

/// Dirt, two lines of text and an optional progress bar.
pub fn loading(font: &Font, s: Scaled, title: &str, text: &str, progress: i32) -> Layer {
    let mut c = Canvas::new();
    c.color = WHITE;
    c.dirt_band(s.w, 0, s.h, 0, [rgb(0x404040); 2]);
    if progress >= 0 {
        let (x, y) = (s.w / 2 - 50, s.h / 2 + 16);
        bar(&mut c, x, y, 100, 2, 0x808080);
        bar(&mut c, x, y, progress, 2, 0x80ff80);
    }
    font.draw_shadow(&mut c, title, (s.w - font.width(title)) / 2, s.h / 2 - 20, 0xffffff);
    font.draw_shadow(&mut c, text, (s.w - font.width(text)) / 2, s.h / 2 + 4, 0xffffff);
    c.layer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::{Gui, Lang, Resources, View};
    use crate::render::jar::Image;
    use std::rc::Rc;

    #[test]
    fn why_a_world_was_not_saved_fits_on_the_screen() {
        // Every letter fills its 8 pixels.
        let image = Image { width: 128, height: 128, rgba: vec![255; 128 * 128 * 4] };
        let font = Rc::new(Font::new(&image, (' '..='~').collect()));
        let res = Resources { font, lang: Lang::parse([&b"disconnect.genericReason=%s"[..]]), splashes: Vec::new() };
        let mut gui = Gui::new(res, View::default(), 640, 480, 0);
        let width = gui.scaled().w as f32;
        let place = format!("C:\\Users\\Someone\\{}\\level.dat", "a_very_long_name".repeat(4));
        gui.open(Disconnected::because(NOT_SAVED, &format!("There is not enough space on the disk to write {place} (os error 112)")));
        let layer = gui.frame(0, 0.0).screen.expect("a screen");
        let xs: Vec<f32> = layer.draws.iter().filter(|d| d.batch.texture.contains("font")).flat_map(|d| &d.batch.verts).map(|v| v.pos[0]).collect();
        assert!(xs.len() > 6 * 80, "{} corners", xs.len());
        assert!(xs.iter().all(|x| (0.0..=width).contains(x)), "{:?}", xs.iter().map(|x| *x as i32).filter(|x| !(0..=width as i32).contains(x)).collect::<Vec<_>>());
    }
}
