//! Text on signs, name tags and maps, in the interface's font.

use super::canvas::Canvas;
pub use crate::gui::font::Font;

pub const FONT_SHEET: &str = "font/default.png";

impl Font {
    /// Draws text without a shadow. `argb` with zero alpha counts as opaque. `normal` matters only while lit.
    pub fn draw_in_world(&self, c: &mut Canvas, text: &str, x: i32, y: i32, argb: u32, normal: [f32; 3]) {
        c.texture(FONT_SHEET);
        c.paint.color = self.lay_out(text, x, y, argb, 0, |quad, color| {
            c.paint.color = color;
            c.quad(quad.map(|([x, y, z], [u, v])| [x, y, z, u, v]), normal);
        });
    }
}
