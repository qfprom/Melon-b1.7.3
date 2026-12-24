//! The bitmap font: widths measured from the image, colour codes, shadows and wrapping.

use super::canvas::{argb, Canvas};
use super::lang::java_trim;
use crate::render::jar::Image;

const SHEET: &str = "/font/default.png";
/// Glyph quads are slightly smaller than the 8 pixel cell so neighbours never bleed in.
const CELL: f32 = 7.99;

#[derive(Clone, Debug)]
pub struct Font {
    widths: [i32; 256],
    chars: Vec<char>,
    /// Sixteen text colours, then their sixteen shadows.
    colors: [[f32; 4]; 32],
}

impl Font {
    pub fn new(image: &Image, chars: Vec<char>) -> Self {
        let mut widths = [0; 256];
        for (i, w) in widths.iter_mut().enumerate() {
            let (cx, cy) = (i as u32 % 16 * 8, i as u32 / 16 * 8);
            // Only the blue channel is inspected.
            let used = (0..8).rev().find(|&x| (0..8).any(|y| image.pixel(cx + x, cy + y)[2] > 0));
            *w = if i == 32 { 4 } else { used.map_or(1, |x| x as i32 + 2) };
        }
        let mut font = Self { widths, chars, colors: [[1.0; 4]; 32] };
        font.set_anaglyph(false);
        font
    }

    /// Recomputes the colour codes. Beta fixes them at startup, from the option saved then.
    pub fn set_anaglyph(&mut self, anaglyph: bool) {
        for (i, c) in self.colors.iter_mut().enumerate() {
            let bit = |b: usize| (i >> b & 1) as i32;
            let mut p = [2, 1, 0].map(|b| bit(b) * 170 + bit(3) * 85);
            if i == 6 {
                p[0] += 85;
            }
            if anaglyph {
                p = [(p[0] * 30 + p[1] * 59 + p[2] * 11) / 100, (p[0] * 30 + p[1] * 70) / 100, (p[0] * 30 + p[2] * 70) / 100];
            }
            if i >= 16 {
                p = p.map(|v| v / 4);
            }
            *c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0];
        }
    }

    fn glyph(&self, c: char) -> Option<usize> {
        self.chars.iter().position(|&x| x == c).map(|i| i + 32)
    }

    /// Whether a typed character is accepted by text fields.
    pub fn allows(&self, c: char) -> bool {
        self.chars.contains(&c)
    }

    pub fn width(&self, text: &str) -> i32 {
        let mut total = 0;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\u{a7}' {
                chars.next();
            } else if let Some(g) = self.glyph(c) {
                total += self.widths[g];
            }
        }
        total
    }

    /// Text without a shadow. An alpha of zero means opaque.
    pub fn draw(&self, c: &mut Canvas, text: &str, x: i32, y: i32, color: u32) {
        self.run(c, text, x, y, color, 0);
    }

    pub fn draw_shadow(&self, c: &mut Canvas, text: &str, x: i32, y: i32, color: u32) {
        self.run(c, text, x + 1, y + 1, (color & 0xfc_fcfc) >> 2 | color & 0xff00_0000, 16);
        self.run(c, text, x, y, color, 0);
    }

    pub fn draw_centered(&self, c: &mut Canvas, text: &str, x: i32, y: i32, color: u32) {
        self.draw_shadow(c, text, x - self.width(text) / 2, y, color);
    }

    fn run(&self, c: &mut Canvas, text: &str, x: i32, y: i32, color: u32, shadow: usize) {
        c.color = self.lay_out(text, x, y, color, shadow, |quad, tint| c.quad(SHEET, quad, tint));
    }

    /// Hands every glyph to `emit`: its corners from the bottom left on, with texture coordinates, and its
    /// colour. Returns the colour in effect at the end. `shadow` is 16 for the darker colour codes, else 0.
    pub fn lay_out(
        &self, text: &str, x: i32, y: i32, color: u32, shadow: usize, mut emit: impl FnMut([([f32; 3], [f32; 2]); 4], [f32; 4]),
    ) -> [f32; 4] {
        let mut tint = argb(if color >> 24 == 0 { color | 0xff00_0000 } else { color });
        let chars: Vec<char> = text.chars().collect();
        let (mut pen, y) = (x as f32, y as f32);
        let mut i = 0;
        while i < chars.len() {
            while i + 1 < chars.len() && chars[i] == '\u{a7}' {
                let code = chars[i + 1].to_digit(16).unwrap_or(15) as usize;
                tint = self.colors[code + shadow];
                i += 2;
            }
            if let Some(g) = chars.get(i).and_then(|&ch| self.glyph(ch)) {
                let (u, v) = ((g % 16 * 8) as f32, (g / 16 * 8) as f32);
                let p = |dx: f32, dy: f32| ([pen + dx, y + dy, 0.0], [(u + dx) / 128.0, (v + dy) / 128.0]);
                emit([p(0.0, CELL), p(CELL, CELL), p(CELL, 0.0), p(0.0, 0.0)], tint);
                pen += self.widths[g] as f32;
            }
            i += 1;
        }
        tint
    }

    /// Breaks text into the lines [`Font::draw_wrapped`] shows.
    pub fn wrap(&self, text: &str, width: i32) -> Vec<String> {
        let split = |sep: char| {
            let mut v: Vec<&str> = text.split(sep).collect();
            while v.len() > 1 && v.last() == Some(&"") {
                v.pop();
            }
            v
        };
        let lines = split('\n');
        if lines.len() > 1 {
            return lines.iter().flat_map(|l| self.wrap(l, width)).collect();
        }
        let words = split(' ');
        let mut out = Vec::new();
        let mut keep = |s: &str| {
            if !java_trim(s).is_empty() {
                out.push(s.to_string());
            }
        };
        let mut i = 0;
        while i < words.len() {
            let mut line = format!("{} ", words[i]);
            i += 1;
            while i < words.len() && self.width(&format!("{line}{}", words[i])) < width {
                line.push_str(words[i]);
                line.push(' ');
                i += 1;
            }
            // A single word wider than the column is cut at the last character that fits.
            while self.width(&line) > width {
                let ends = line.char_indices().map(|(i, c)| i + c.len_utf8());
                let at = ends.take_while(|&e| self.width(&line[..e]) <= width).last().unwrap_or(0);
                if at == 0 {
                    break;
                }
                keep(&line[..at]);
                line = line[at..].to_string();
            }
            keep(&line);
        }
        out
    }

    pub fn draw_wrapped(&self, c: &mut Canvas, text: &str, x: i32, y: i32, width: i32, color: u32) {
        for (i, line) in self.wrap(text, width).iter().enumerate() {
            self.draw(c, line, x, y + i as i32 * 8, color);
        }
    }

    pub fn wrapped_height(&self, text: &str, width: i32) -> i32 {
        (self.wrap(text, width).len() as i32 * 8).max(8)
    }
}
