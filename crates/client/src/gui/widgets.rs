//! Buttons, sliders, text fields and scrolling lists.

use super::canvas::{argb, rgb, Canvas, WHITE};
use super::options::Opt;
use super::Cx;

const SHEET: &str = "/gui/gui.png";

#[derive(Clone, Debug)]
pub struct Slider {
    /// `None` for the sliders of `extras`, which go by their button ID.
    pub opt: Option<Opt>,
    pub value: f32,
    pub dragging: bool,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub label: String,
    pub enabled: bool,
    pub slider: Option<Slider>,
}

impl Button {
    /// 200 wide.
    pub fn new(id: i32, x: i32, y: i32, label: &str) -> Self {
        Self::sized(id, x, y, 200, label)
    }
    pub fn sized(id: i32, x: i32, y: i32, w: i32, label: &str) -> Self {
        Self { id, x, y, w, h: 20, label: label.into(), enabled: true, slider: None }
    }
    pub fn option(cx: &Cx, opt: Opt, x: i32, y: i32) -> Self {
        let o = &cx.view.options;
        let slider = opt.is_slider().then(|| Slider { opt: Some(opt), value: o.slider(opt), dragging: false });
        Self { slider, ..Self::sized(opt as i32, x, y, 150, &o.label(&cx.res.lang, opt)) }
    }

    fn contains(&self, mx: i32, my: i32) -> bool {
        mx >= self.x && my >= self.y && mx < self.x + self.w && my < self.y + self.h
    }

    fn slide(&mut self, cx: &mut Cx, mx: i32) {
        let Some(s) = &mut self.slider else { return };
        s.value = ((mx - (self.x + 4)) as f32 / (self.w - 8) as f32).clamp(0.0, 1.0);
        #[cfg(feature = "extras")]
        if s.opt.is_none() {
            self.label = crate::extras::slide(self.id, s.value);
        }
        let Some(opt) = s.opt else { return };
        cx.set_slider(opt, s.value);
        self.label = cx.view.options.label(&cx.res.lang, opt);
    }

    pub fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, mx: i32, my: i32) {
        c.color = WHITE;
        let hover = self.contains(mx, my);
        let look = match (self.enabled, hover) {
            _ if self.slider.is_some() => 0,
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        let half = self.w / 2;
        c.tex(SHEET, self.x, self.y, 0, 46 + look * 20, half, self.h);
        c.tex(SHEET, self.x + half, self.y, 200 - half, 46 + look * 20, half, self.h);
        if self.slider.as_ref().is_some_and(|s| s.dragging) {
            self.slide(cx, mx);
        }
        if let Some(s) = &self.slider {
            c.color = WHITE;
            let x = self.x + (s.value * (self.w - 8) as f32) as i32;
            c.tex(SHEET, x, self.y, 0, 66, 4, 20);
            c.tex(SHEET, x + 4, self.y, 196, 66, 4, 20);
        }
        let color = match (self.enabled, hover) {
            (false, _) => 0xffa0_a0a0,
            (true, true) => 0xffffa0,
            (true, false) => 0xe0e0e0,
        };
        cx.res.font.draw_centered(c, &self.label, self.x + half, self.y + (self.h - 8) / 2, color);
    }

    /// Whether a press lands on it. Pressing a slider moves it.
    pub fn hit(&mut self, cx: &mut Cx, mx: i32, my: i32) -> bool {
        let hit = self.enabled && self.contains(mx, my);
        if hit && self.slider.is_some() {
            self.slide(cx, mx);
            self.slider.as_mut().unwrap().dragging = true;
        }
        hit
    }

    pub fn release(&mut self) {
        if let Some(s) = &mut self.slider {
            s.dragging = false;
        }
    }
}

pub struct TextField {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pub text: String,
    max: usize,
    ticks: i32,
    pub focused: bool,
}

/// The character Ctrl+V types.
pub const PASTE: char = '\u{16}';
/// A paste stops at this length, whatever the field allows.
const PASTE_END: usize = 32;

/// Length as Java counts it.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Drops the last UTF-16 unit. Half of a pair stays behind as U+FFFD, which draws nothing, like Java's.
pub fn backspace(text: &mut String) {
    if text.pop().is_some_and(|c| c.len_utf16() == 2) {
        text.push(char::REPLACEMENT_CHARACTER);
    }
}

impl TextField {
    /// `max` of zero means no limit.
    pub fn new(x: i32, y: i32, text: &str, max: usize, focused: bool) -> Self {
        Self { x, y, w: 200, h: 20, text: text.into(), max, ticks: 0, focused }
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
    }

    pub fn key(&mut self, cx: &Cx, ch: char, code: i32) {
        if !self.focused {
            return;
        }
        if ch == PASTE {
            let room = PASTE_END.saturating_sub(units(&self.text));
            let pasted: Vec<u16> = cx.view.clipboard.encode_utf16().take(room).collect();
            self.text.push_str(&String::from_utf16_lossy(&pasted));
        }
        if code == 14 {
            backspace(&mut self.text);
        }
        if cx.res.font.allows(ch) && (self.max == 0 || units(&self.text) < self.max) {
            self.text.push(ch);
        }
    }

    pub fn mouse_down(&mut self, mx: i32, my: i32) {
        self.focus(mx >= self.x && mx < self.x + self.w && my >= self.y && my < self.y + self.h);
    }

    pub fn focus(&mut self, on: bool) {
        if on && !self.focused {
            self.ticks = 0;
        }
        self.focused = on;
    }

    pub fn draw(&self, cx: &Cx, c: &mut Canvas) {
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        c.fill(x - 1, y - 1, x + w + 1, y + h + 1, 0xffa0_a0a0);
        c.fill(x, y, x + w, y + h, 0xff00_0000);
        let caret = if self.focused && self.ticks / 6 % 2 == 0 { "_" } else { "" };
        cx.res.font.draw_shadow(c, &format!("{}{caret}", self.text), x + 4, y + (h - 8) / 2, 0xe0e0e0);
    }
}

/// Contents of a [`ScrollList`].
pub trait Rows {
    fn count(&self, cx: &Cx) -> i32;
    fn select(&mut self, _cx: &mut Cx, _index: i32, _double: bool) {}
    fn selected(&self, _cx: &Cx, _index: i32) -> bool {
        false
    }
    fn row(&mut self, cx: &mut Cx, c: &mut Canvas, index: i32, x: i32, y: i32);
    fn header(&mut self, _cx: &mut Cx, _c: &mut Canvas, _x: i32, _y: i32) {}
    fn header_click(&mut self, _cx: &mut Cx, _x: i32, _y: i32) {}
    /// Drawn last, over the list; for tooltips.
    fn overlay(&mut self, _cx: &mut Cx, _c: &mut Canvas, _list: &ScrollList, _mx: i32, _my: i32) {}
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    /// Button up.
    Ready,
    /// Button held since before the list could react.
    Ignore,
    /// Following the mouse from this y, at this many list pixels per mouse pixel.
    Moving(f32, f32),
}

pub struct ScrollList {
    w: i32,
    h: i32,
    pub top: i32,
    pub bottom: i32,
    row: i32,
    header: i32,
    scroll: f32,
    drag: Drag,
    last_click: Option<(i32, i64)>,
}

impl ScrollList {
    pub fn new(w: i32, h: i32, bottom: i32, row: i32, header: i32) -> Self {
        Self { w, h, top: 32, bottom, row, header, scroll: 0.0, drag: Drag::Ignore, last_click: None }
    }

    fn content(&self, count: i32) -> i32 {
        count * self.row + self.header
    }
    fn view(&self) -> i32 {
        self.bottom - self.top
    }
    /// Mouse y as a position in the rows, header excluded.
    fn local_y(&self, my: i32) -> i32 {
        my - self.top - self.header + self.scroll as i32 - 4
    }
    fn handle(&self, content: i32) -> i32 {
        self.view() * self.view() / content
    }

    /// Row under the mouse.
    pub fn row_at(&self, count: i32, mx: i32, my: i32) -> Option<i32> {
        let y = self.local_y(my);
        let inside = (mx - self.w / 2).abs() <= 110 && y >= 0 && y / self.row < count;
        inside.then(|| y / self.row)
    }

    fn clamp(&mut self, content: i32) {
        let mut end = content - (self.view() - 4);
        if end < 0 {
            end /= 2;
        }
        self.scroll = self.scroll.max(0.0).min(end as f32);
    }

    fn press(&mut self, cx: &mut Cx, rows: &mut dyn Rows, mx: i32, my: i32) -> Drag {
        if my < self.top || my > self.bottom {
            return Drag::Ignore;
        }
        let count = rows.count(cx);
        let mut follow = true;
        if let Some(row) = self.row_at(count, mx, my) {
            let double = self.last_click.is_some_and(|(r, t)| r == row && cx.now - t < 250);
            rows.select(cx, row, double);
            self.last_click = Some((row, cx.now));
        } else if (mx - self.w / 2).abs() <= 110 && self.local_y(my) < 0 {
            rows.header_click(cx, mx - (self.w / 2 - 110), my - self.top + self.scroll as i32 - 4);
            follow = false;
        }
        let bar = self.w / 2 + 124;
        let mut factor = 1.0;
        if mx >= bar && mx <= bar + 6 {
            let content = self.content(count);
            let range = (content - (self.view() - 4)).max(1);
            let raw = (self.view() * self.view()) as f32 / content as f32;
            let handle = (raw as i32).max(32).min(self.view() - 8);
            factor = -1.0 / ((self.view() - handle) as f32 / range as f32);
        }
        if follow {
            Drag::Moving(my as f32, factor)
        } else {
            Drag::Ignore
        }
    }

    pub fn draw(&mut self, cx: &mut Cx, c: &mut Canvas, rows: &mut dyn Rows, mx: i32, my: i32) {
        cx.background(c);
        let count = rows.count(cx);
        self.drag = match self.drag {
            _ if !cx.mouse_down => Drag::Ready,
            Drag::Ready => self.press(cx, rows, mx, my),
            Drag::Moving(from, factor) => {
                self.scroll -= (my as f32 - from) * factor;
                // Beta keeps this state in the y value itself: above the window it lets go, at -1 it re-arms.
                match my {
                    -1 => Drag::Ready,
                    ..=-2 => Drag::Ignore,
                    _ => Drag::Moving(my as f32, factor),
                }
            }
            Drag::Ignore => Drag::Ignore,
        };
        let content = self.content(count);
        self.clamp(content);

        let (w, top, bottom, scroll) = (self.w, self.top, self.bottom, self.scroll as i32);
        c.set_lit(false);
        c.color = WHITE;
        let p = |x: i32, y: i32| ([x as f32, y as f32, 0.0], [x as f32 / 32.0, (y + scroll) as f32 / 32.0]);
        c.quad("/gui/background.png", [p(0, bottom), p(w, bottom), p(w, top), p(0, top)], rgb(0x202020));

        let x = w / 2 - 92 - 16;
        let y = top + 4 - scroll;
        if self.header > 0 {
            rows.header(cx, c, x, y);
        }
        for i in 0..count {
            let y = y + i * self.row + self.header;
            let h = self.row - 4;
            if y > bottom || y + h < top {
                continue;
            }
            if rows.selected(cx, i) {
                c.color = WHITE;
                rect(c, w / 2 - 110, y - 2, w / 2 + 110, y + h + 2, rgb(0x808080));
                rect(c, w / 2 - 109, y - 1, w / 2 + 109, y + h + 1, rgb(0));
            }
            rows.row(cx, c, i, x, y);
        }

        c.depth = false;
        c.color = WHITE;
        c.dirt_band(w, 0, top, 0, [rgb(0x404040); 2]);
        c.dirt_band(w, bottom, self.h, 0, [rgb(0x404040); 2]);
        c.blend = crate::render::Blend::Alpha;
        c.alpha_test = false;
        fade(c, w, top, top + 4, [0xff00_0000, 0]);
        fade(c, w, bottom - 4, bottom, [0, 0xff00_0000]);
        let range = content - (self.view() - 4);
        if range > 0 {
            let handle = self.handle(content).max(32).min(self.view() - 8);
            let y = (scroll * (self.view() - handle) / range + top).max(top);
            let bar = w / 2 + 124;
            rect(c, bar, top, bar + 6, bottom, rgb(0));
            rect(c, bar, y, bar + 6, y + handle, rgb(0x808080));
            rect(c, bar, y, bar + 5, y + handle - 1, rgb(0xc0c0c0));
        }
        rows.overlay(cx, c, self, mx, my);
        c.alpha_test = true;
        c.blend = crate::render::Blend::None;
    }
}

/// Untextured rectangle in the canvas's blend state.
fn rect(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, color: [f32; 4]) {
    let p = |x: i32, y: i32| ([x as f32, y as f32, 0.0], [0.0; 2]);
    c.quad("", [p(x0, y1), p(x1, y1), p(x1, y0), p(x0, y0)], color);
}

fn fade(c: &mut Canvas, w: i32, y0: i32, y1: i32, colors: [u32; 2]) {
    let p = |x: i32, y: i32| ([x as f32, y as f32, 0.0], [0.0; 2]);
    let (t, b) = (argb(colors[0]), argb(colors[1]));
    c.quad_colors("", [p(0, y1), p(w, y1), p(w, y0), p(0, y0)], [b, b, t, t]);
}

/// Dark box with one line of text, next to the mouse.
pub fn tooltip(cx: &Cx, c: &mut Canvas, text: &str, x: i32, y: i32) {
    if !text.is_empty() {
        c.gradient(x - 3, y - 3, x + cx.res.font.width(text) + 3, y + 11, 0xc000_0000, 0xc000_0000);
        cx.res.font.draw_shadow(c, text, x, y, 0xffff_ffff);
    }
}
