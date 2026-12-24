//! The "3D Anaglyph" option: the world is drawn once per eye into different colour channels, for red-cyan glasses,
//! and colours are mixed beforehand so that both eyes see a similar brightness.
//!
//! What gets mixed: every texture (`Renderer::set_anaglyph`), sky, clouds, sunrise and fog, block tints, colour codes
//! in text and map colours. Everything else (particles, entity tints, outlines, plain text) keeps its colour.

use super::canvas::Channels;
use super::jar::Image;

/// One of the two views, in drawing order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Eye {
    Cyan,
    Red,
}

impl Eye {
    pub const BOTH: [Self; 2] = [Self::Cyan, Self::Red];

    pub fn channels(self) -> Channels {
        match self {
            Self::Cyan => Channels::Cyan,
            Self::Red => Channels::Red,
        }
    }

    fn side(self) -> f32 {
        if self == Self::Cyan { -1.0 } else { 1.0 }
    }

    /// Sideways shift of the camera, in blocks.
    pub fn view_shift(self) -> f32 {
        self.side() * 0.1
    }

    /// Opposite shift of the picture, in clip space, so that both views meet at some distance.
    pub fn picture_shift(self) -> f32 {
        -self.side() * 0.07
    }
}

/// Mixes a colour the way Beta does for 0..1 values.
pub fn mix([r, g, b]: [f32; 3]) -> [f32; 3] {
    [(r * 30.0 + g * 59.0 + b * 11.0) / 100.0, (r * 30.0 + g * 70.0) / 100.0, (r * 30.0 + b * 70.0) / 100.0]
}

/// Mixes a colour the way Beta does for bytes, cutting fractions off.
pub fn mix_bytes(color: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = color.map(u32::from);
    [(r * 30 + g * 59 + b * 11) / 100, (r * 30 + g * 70) / 100, (r * 30 + b * 70) / 100].map(|v| v as u8)
}

/// Mixes RGBA pixels in place. Alpha stays.
pub fn mix_pixels(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let mixed = mix_bytes([p[0], p[1], p[2]]);
        p[..3].copy_from_slice(&mixed);
    }
}

/// A picture as it reaches the GPU while the option is on.
pub fn mixed(img: &Image) -> Image {
    let mut out = Image { width: img.width, height: img.height, rgba: img.rgba.clone() };
    mix_pixels(&mut out.rgba);
    out
}
