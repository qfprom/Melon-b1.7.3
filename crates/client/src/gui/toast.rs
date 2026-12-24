//! The achievement notice that slides in at the top right.

use super::canvas::{Canvas, Layer, WHITE};
use super::data::ACHIEVEMENT_NAMES;
use super::icon::draw_icon;
use super::lang::Lang;
use super::options::{Options, BIND_INVENTORY};
use super::tables::ACHIEVEMENTS;
use super::{Resources, View};

pub fn achievement_name(lang: &Lang, i: usize) -> String {
    lang.get(&format!("achievement.{}", ACHIEVEMENT_NAMES[i])).into()
}

/// The description. The first one names the inventory key.
pub fn achievement_text(lang: &Lang, options: &Options, i: usize) -> String {
    let key = format!("achievement.{}.desc", ACHIEVEMENT_NAMES[i]);
    if i == 0 {
        lang.format(&key, &[options.key_label(BIND_INVENTORY)])
    } else {
        lang.get(&key).into()
    }
}

#[derive(Clone, Copy, Debug)]
struct Showing {
    index: usize,
    since: i64,
    /// A hint that stays until replaced.
    hint: bool,
}

#[derive(Default)]
pub struct Toast {
    showing: Option<Showing>,
}

impl Toast {
    /// Announces an achievement for three seconds.
    pub fn show(&mut self, index: usize, now: i64) {
        self.showing = Some(Showing { index, since: now, hint: false });
    }

    /// Shows how to get an achievement. Call it each frame while the hint should stay.
    pub fn show_hint(&mut self, index: usize, now: i64) {
        self.showing = Some(Showing { index, since: now - 2500, hint: true });
    }

    pub fn draw(&mut self, res: &Resources, view: &View, width: i32, now: i64) -> Option<Layer> {
        let mut c = Canvas::new();
        c.depth = false;
        c.depth_mask = false;
        if view.unlicensed {
            let lines = ["Minecraft Beta 1.7.3   Unlicensed Copy :(", "(Or logged in from another location)", "Purchase at minecraft.net"];
            for (line, y) in lines.iter().zip([2, 11, 20]) {
                res.font.draw_shadow(&mut c, line, 2, y, 0xffffff);
            }
        }
        if let Some(s) = self.showing {
            let age = (now - s.since) as f64 / 3000.0;
            if s.hint || (0.0..=1.0).contains(&age) {
                draw(&mut c, res, view, s, age, width);
            } else {
                self.showing = None;
            }
        }
        (!c.layer.draws.is_empty()).then_some(c.layer)
    }
}

fn draw(c: &mut Canvas, res: &Resources, view: &View, s: Showing, age: f64, width: i32) {
    // Slides in and out over an eighth of its time each.
    let edge = if age * 2.0 > 1.0 { 2.0 - age * 2.0 } else { age * 2.0 };
    let hidden = (1.0 - edge * 4.0).max(0.0).powi(4);
    let (x, y) = (width - 160, -((hidden * 36.0) as i32));
    c.color = WHITE;
    c.tex("/achievement/bg.png", x, y, 96, 202, 160, 32);
    if s.hint {
        res.font.draw_wrapped(c, &achievement_text(&res.lang, &view.options, s.index), x + 30, y + 7, 120, 0xffff_ffff);
    } else {
        res.font.draw(c, res.lang.get("achievement.get"), x + 30, y + 7, 0xffff_ff00);
        res.font.draw(c, &achievement_name(&res.lang, s.index), x + 30, y + 18, 0xffff_ffff);
    }
    c.lights_on(180.0, 1.0, 0.0, 0.0);
    let a = &ACHIEVEMENTS[s.index];
    draw_icon(c, a.item, a.damage, x + 8, y + 8);
}
