//! In-game overlay: hotbar, hearts, armour, air, crosshair, chat, record titles and debug text.

use super::canvas::{Canvas, Layer, WHITE};
use super::icon::{draw_icon, draw_overlay};
use super::lang::double_text;
use super::{Player, Resources, Scaled, View};
use crate::render::Blend;
use melon_core::java_random::JavaRandom;

const ICONS: &str = "/gui/icons.png";
const WIDGETS: &str = "/gui/gui.png";
const CHAT_WIDTH: i32 = 320;

#[derive(Clone, Debug)]
struct ChatLine {
    text: String,
    age: i32,
}

pub struct Hud {
    /// Newest first.
    chat: Vec<ChatLine>,
    ticks: i32,
    record: String,
    record_ticks: i32,
    /// Vignette light, following the player's surroundings slowly.
    light: f32,
}

impl Default for Hud {
    fn default() -> Self {
        Self { chat: Vec::new(), ticks: 0, record: String::new(), record_ticks: 0, light: 1.0 }
    }
}

impl Hud {
    pub fn tick(&mut self) {
        self.record_ticks = (self.record_ticks - 1).max(0);
        self.ticks = self.ticks.wrapping_add(1);
        self.chat.iter_mut().for_each(|l| l.age += 1);
    }

    pub fn clear_chat(&mut self) {
        self.chat.clear();
    }

    /// Adds a chat message, split where it gets too wide.
    pub fn add_chat(&mut self, res: &Resources, text: &str) {
        let mut rest = text;
        while res.font.width(rest) > CHAT_WIDTH {
            let ends: Vec<usize> = rest.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
            let fits = ends.iter().skip(1).take_while(|&&e| res.font.width(&rest[..e]) <= CHAT_WIDTH).count();
            let (line, tail) = rest.split_at(ends[fits]);
            self.push_chat(line);
            rest = tail;
        }
        self.push_chat(rest);
    }

    fn push_chat(&mut self, line: &str) {
        self.chat.insert(0, ChatLine { text: line.into(), age: 0 });
        self.chat.truncate(50);
    }

    /// Adds a chat message by language key.
    pub fn add_translated(&mut self, res: &Resources, key: &str) {
        let text = res.lang.get(key).to_string();
        self.add_chat(res, &text);
    }

    /// Shows a record's title over the hotbar.
    pub fn show_record(&mut self, title: &str) {
        self.record = format!("Now playing: {title}");
        self.record_ticks = 60;
    }

    pub fn draw(&mut self, res: &Resources, view: &View, s: Scaled, chat_open: bool, partial: f32) -> Layer {
        let mut canvas = Canvas::new();
        let c = &mut canvas;
        let (w, h) = (s.w, s.h);
        let p = &view.player;
        c.blend = Blend::Alpha;
        self.overlays(c, view, w, h, partial);

        c.color = WHITE;
        c.z = -90.0;
        c.tex(WIDGETS, w / 2 - 91, h - 22, 0, 0, 182, 22);
        c.tex(WIDGETS, w / 2 - 92 + p.selected * 20, h - 23, 0, 22, 24, 22);
        c.blend = Blend::Invert;
        c.tex(ICONS, w / 2 - 7, h / 2 - 7, 0, 0, 16, 16);
        c.blend = Blend::None;
        if p.survival {
            self.bars(c, p, w, h);
        }

        c.lights_on(120.0, 1.0, 0.0, 0.0);
        for (i, stack) in p.hotbar.iter().enumerate() {
            let Some(stack) = stack else { continue };
            let (x, y) = (w / 2 - 88 + i as i32 * 20, h - 19);
            // A fresh pickup squashes and springs back.
            let pop = stack.pop as f32 - partial;
            c.push();
            if pop > 0.0 {
                let k = 1.0 + pop / 5.0;
                c.translate((x + 8) as f32, (y + 12) as f32, 0.0);
                c.scale(1.0 / k, (k + 1.0) / 2.0, 1.0);
                c.translate(-(x + 8) as f32, -(y + 12) as f32, 0.0);
            }
            draw_icon(c, stack.id, stack.damage, x, y);
            c.pop();
            draw_overlay(c, &res.font, stack, x, y);
        }
        c.set_lit(false);

        if p.sleep_timer > 0 {
            let t = p.sleep_timer as f32 / 100.0;
            let dark = if t > 1.0 { 1.0 - (p.sleep_timer - 100) as f32 / 10.0 } else { t };
            c.depth = false;
            c.alpha_test = false;
            c.fill(0, 0, w, h, (((220.0 * dark) as i32) << 24) as u32 | 0x10_1020);
            c.alpha_test = true;
            c.depth = true;
        }
        if view.show_debug {
            debug_text(c, res, view, w);
        }
        self.record_title(c, res, w, h, partial);
        self.chat_lines(c, res, h, chat_open);
        canvas.layer
    }

    /// Vignette, pumpkin and portal.
    fn overlays(&mut self, c: &mut Canvas, view: &View, w: i32, h: i32, partial: f32) {
        let p = &view.player;
        let full = |c: &mut Canvas, texture: &str, uv: [f32; 4]| {
            let v = |x: i32, y: i32, u: f32, v: f32| ([x as f32, y as f32, -90.0], [u, v]);
            let color = c.color;
            c.quad(texture, [v(0, h, uv[0], uv[3]), v(w, h, uv[2], uv[3]), v(w, 0, uv[2], uv[1]), v(0, 0, uv[0], uv[1])], color);
        };
        c.depth = false;
        c.depth_mask = false;
        if view.options.fancy_graphics {
            let dark = (1.0 - p.brightness).clamp(0.0, 1.0);
            self.light = (self.light as f64 + (dark - self.light) as f64 * 0.01) as f32;
            c.color = [self.light, self.light, self.light, 1.0];
            c.blend = Blend::Darken;
            full(c, "%blur%/misc/vignette.png", [0.0, 0.0, 1.0, 1.0]);
            c.blend = Blend::Alpha;
        }
        c.alpha_test = false;
        if p.wears_pumpkin && !view.third_person {
            c.color = WHITE;
            full(c, "%blur%/misc/pumpkinblur.png", [0.0, 0.0, 1.0, 1.0]);
        }
        let portal = p.last_portal + (p.portal - p.last_portal) * partial;
        if portal > 0.0 {
            let alpha = if portal < 1.0 { portal * portal * (portal * portal) * 0.8 + 0.2 } else { portal };
            c.color = [1.0, 1.0, 1.0, alpha];
            // The animated portal tile.
            let (u, v) = (14.0 / 16.0, 0.0);
            full(c, "/terrain.png", [u, v, u + 1.0 / 16.0, v + 1.0 / 16.0]);
        }
        c.alpha_test = true;
        c.depth = true;
        c.depth_mask = true;
    }

    /// Hearts, armour and air bubbles.
    fn bars(&self, c: &mut Canvas, p: &Player, w: i32, h: i32) {
        let flash = p.hurt_time >= 10 && p.hurt_time / 3 % 2 == 1;
        // Low health shakes the hearts, differently each tick.
        let mut shake = JavaRandom::new(self.ticks.wrapping_mul(312_871) as i64);
        // Offset of the full or half picture for the i-th icon, if any.
        let part = |i: i32, value: i32, full: i32| match (i * 2 + 1).cmp(&value) {
            std::cmp::Ordering::Less => Some(full),
            std::cmp::Ordering::Equal => Some(full + 9),
            std::cmp::Ordering::Greater => None,
        };
        for i in 0..10 {
            let mut y = h - 32;
            if p.armor > 0 {
                let u = match (i * 2 + 1).cmp(&p.armor) {
                    std::cmp::Ordering::Less => 34,
                    std::cmp::Ordering::Equal => 25,
                    std::cmp::Ordering::Greater => 16,
                };
                c.tex(ICONS, w / 2 + 82 - i * 8, y, u, 9, 9, 9);
            }
            let x = w / 2 - 91 + i * 8;
            if p.health <= 4 {
                y += shake.next_i32_bound(2);
            }
            c.tex(ICONS, x, y, if flash { 25 } else { 16 }, 0, 9, 9);
            let before = if flash { part(i, p.last_health, 70) } else { None };
            for u in [before, part(i, p.health, 52)].into_iter().flatten() {
                c.tex(ICONS, x, y, u, 0, 9, 9);
            }
        }
        if p.in_water {
            let bubbles = |air: i32| (air as f64 * 10.0 / 300.0).ceil() as i32;
            let whole = bubbles(p.air - 2);
            for i in 0..bubbles(p.air) {
                c.tex(ICONS, w / 2 - 91 + i * 8, h - 41, if i < whole { 16 } else { 25 }, 18, 9, 9);
            }
        }
    }

    fn record_title(&self, c: &mut Canvas, res: &Resources, w: i32, h: i32, partial: f32) {
        let left = self.record_ticks as f32 - partial;
        let alpha = ((left * 256.0 / 20.0) as i32).min(255);
        if self.record_ticks <= 0 || alpha <= 0 {
            return;
        }
        c.push();
        c.translate((w / 2) as f32, (h - 48) as f32, 0.0);
        c.blend = Blend::Alpha;
        let color = rainbow(left / 50.0) | (alpha as u32) << 24;
        res.font.draw(c, &self.record, -res.font.width(&self.record) / 2, -4, color);
        c.blend = Blend::None;
        c.pop();
    }

    fn chat_lines(&self, c: &mut Canvas, res: &Resources, h: i32, open: bool) {
        c.push();
        c.translate(0.0, (h - 48) as f32, 0.0);
        c.alpha_test = false;
        for (i, line) in self.chat.iter().take(if open { 20 } else { 10 }).enumerate() {
            let fade = ((1.0 - line.age as f64 / 200.0) * 10.0).clamp(0.0, 1.0);
            let alpha = if open { 255 } else { (255.0 * fade * fade) as u32 };
            if alpha == 0 || (line.age >= 200 && !open) {
                continue;
            }
            let y = -(i as i32) * 9;
            c.fill(2, y - 1, 2 + CHAT_WIDTH, y + 8, (alpha / 2) << 24);
            c.blend = Blend::Alpha;
            res.font.draw_shadow(c, &line.text, 2, y, 0xffffff | alpha << 24);
        }
        c.pop();
        c.alpha_test = true;
        c.blend = Blend::None;
    }
}

/// Fully cycling hue at 70% saturation and 60% brightness, as 0xRRGGBB.
fn rainbow(hue: f32) -> u32 {
    let h = (hue - hue.floor()) * 6.0;
    let f = h - h.floor();
    let (s, b) = (0.7f32, 0.6f32);
    let (p, q, t) = (b * (1.0 - s), b * (1.0 - s * f), b * (1.0 - s * (1.0 - f)));
    let rgb = match h as i32 {
        0 => [b, t, p],
        1 => [q, b, p],
        2 => [p, b, t],
        3 => [p, q, b],
        4 => [t, p, b],
        _ => [b, p, q],
    };
    rgb.iter().fold(0, |out, v| out << 8 | (v * 255.0 + 0.5) as u32)
}

fn debug_text(c: &mut Canvas, res: &Resources, view: &View, w: i32) {
    let font = &res.font;
    let (d, p) = (&view.debug, &view.player);
    c.push();
    if view.unlicensed {
        c.translate(0.0, 32.0, 0.0);
    }
    font.draw_shadow(c, &format!("Minecraft Beta 1.7.3 ({})", d.fps), 2, 2, 0xffffff);
    for (line, y) in d.lines.iter().zip([12, 22, 32, 42]) {
        font.draw_shadow(c, line, 2, y, 0xffffff);
    }
    let max = d.max_memory.max(1);
    let used = d.total_memory - d.free_memory;
    let mb = |b: i64| b / 1024 / 1024;
    let memory = [
        format!("Used memory: {}% ({}MB) of {}MB", used * 100 / max, mb(used), mb(d.max_memory)),
        format!("Allocated memory: {}% ({}MB)", d.total_memory * 100 / max, mb(d.total_memory)),
    ];
    for (line, y) in memory.iter().zip([2, 12]) {
        font.draw_shadow(c, line, w - font.width(line) - 2, y, 0xe0e0e0);
    }
    for (i, axis) in ["x", "y", "z"].iter().enumerate() {
        font.draw_shadow(c, &format!("{axis}: {}", double_text(p.pos[i])), 2, 64 + i as i32 * 8, 0xe0e0e0);
    }
    let facing = ((p.yaw * 4.0 / 360.0) as f64 + 0.5).floor() as i32 & 3;
    font.draw_shadow(c, &format!("f: {facing}"), 2, 88, 0xe0e0e0);
    c.pop();
}
