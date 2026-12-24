//! Text on signs, name tags and maps.

use super::canvas::Canvas;
use crate::render::anaglyph::mix_bytes;
use crate::render::jar::Image;

pub const FONT_SHEET: &str = "font/default.png";
const COLOR_CODE: char = '\u{a7}';

/// Glyph widths measured from the font texture, and the character order of the sheet.
#[derive(Clone, Debug)]
pub struct Font {
    chars: Vec<char>,
    widths: [i32; 256],
    anaglyph: bool,
}

impl Font {
    /// `chars` is the content of `font.txt`: characters from sheet cell 32 on, `#` lines are comments.
    pub fn new(sheet: &Image, chars: &str) -> Self {
        let (cw, ch) = (sheet.width as usize / 16, sheet.height as usize / 16);
        let blank = |cell: usize, x: usize| {
            (0..ch).all(|y| {
                let px = (cell / 16 * ch + y) * sheet.width as usize + cell % 16 * cw + x;
                sheet.rgba[px * 4 + 2] == 0
            })
        };
        let mut widths = [0; 256];
        for (i, w) in widths.iter_mut().enumerate() {
            // One column of space after the last used column; the space character is 4 wide.
            *w = if i == 32 { 4 } else { (0..cw).rev().find(|&x| !blank(i, x)).map_or(1, |x| x as i32 + 2) };
        }
        Self { chars: chars.lines().filter(|l| !l.starts_with('#')).flat_map(str::chars).collect(), widths, anaglyph: false }
    }

    /// Mixes the colour codes for 3D glasses. Beta decides this once, from the option saved at startup.
    pub fn set_anaglyph(&mut self, on: bool) {
        self.anaglyph = on;
    }

    fn glyph(&self, ch: char) -> Option<usize> {
        self.chars.iter().position(|&c| c == ch).map(|i| i + 32)
    }

    pub fn width(&self, text: &str) -> i32 {
        let mut it = text.chars();
        let mut w = 0;
        while let Some(ch) = it.next() {
            if ch == COLOR_CODE {
                it.next();
            } else if let Some(g) = self.glyph(ch) {
                w += self.widths[g];
            }
        }
        w
    }

    /// Draws text without a shadow. `argb` with zero alpha counts as opaque. `normal` matters only while lit.
    pub fn draw(&self, c: &mut Canvas, text: &str, x: i32, y: i32, argb: u32, normal: [f32; 3]) {
        const G: f32 = 7.99;
        let ch = |s: u32| (argb >> s & 255) as f32 / 255.0;
        c.texture(FONT_SHEET);
        c.paint.color = [ch(16), ch(8), ch(0), if argb >> 24 == 0 { 1.0 } else { ch(24) }];
        let mut pen = x as f32;
        let mut it = text.chars();
        while let Some(ch) = it.next() {
            if ch == COLOR_CODE {
                if let Some(code) = it.next() {
                    c.paint.color = code_color(code.to_ascii_lowercase().to_digit(16).unwrap_or(15), self.anaglyph);
                }
                continue;
            }
            let Some(g) = self.glyph(ch) else { continue };
            let (u, v) = ((g % 16 * 8) as f32, (g / 16 * 8) as f32);
            let (y0, u0, v0, u1, v1) = (y as f32, u / 128.0, v / 128.0, (u + G) / 128.0, (v + G) / 128.0);
            c.quad([[pen, y0 + G, 0.0, u0, v1], [pen + G, y0 + G, 0.0, u1, v1], [pen + G, y0, 0.0, u1, v0], [pen, y0, 0.0, u0, v0]], normal);
            pen += self.widths[g] as f32;
        }
    }
}

/// The 16 chat colours: bits are intensity, red, green, blue.
fn code_color(code: u32, anaglyph: bool) -> [f32; 4] {
    let base = (code >> 3 & 1) * 85;
    let ch = |bit: u32| (code >> bit & 1) * 170 + base;
    let red = ch(2) + if code == 6 { 85 } else { 0 };
    let rgb = [red, ch(1), ch(0)].map(|v| v as u8);
    let [r, g, b] = if anaglyph { mix_bytes(rgb) } else { rgb }.map(|v| f32::from(v) / 255.0);
    [r, g, b, 1.0]
}
