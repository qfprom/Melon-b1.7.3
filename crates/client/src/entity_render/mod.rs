//! Entity, held item and tile entity visuals, emitted as [`Batch`](crate::render::Batch)es.
//!
//! Every function draws into a [`Canvas`], a small software version of the fixed-function vertex stage: it keeps a
//! matrix stack and draw state, and bakes transforms and lighting into the vertices. Positions come out relative to
//! the camera, so the renderer only applies the view rotation.
//!
//! ```ignore
//! let mut c = Canvas::new();
//! let view = View { partial, yaw, pitch, camera, .. };
//! living::draw(&mut c, &view, &world, &font, &mob);
//! objects::dropped_item(&mut c, &view, &item);
//! let (batches, lines) = c.finish();
//! ```
//!
//! Inputs are plain structs. Values that change per tick are [`Span`]s holding the previous and current value.
//! `tables.rs` holds the numbers (boxes, icons, tints) and is generated from the user's jar by
//! `tools/gen_entity_tables.py`; `tools/test_entity_models_parity.py` checks the output against the jar's renderers.

pub mod canvas;
pub mod hand;
pub mod item;
pub mod living;
pub mod objects;
pub mod part;
pub mod pose;
pub mod tables;
pub mod text;
pub mod tiles;
pub mod world_blocks;

pub use canvas::{Canvas, Layer, LineStrip};
pub use text::Font;

/// A value at the previous and at the current tick.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Span<T>(pub T, pub T);

impl Span<f32> {
    pub fn at(self, partial: f32) -> f32 {
        self.0 + (self.1 - self.0) * partial
    }
}

impl Span<f64> {
    pub fn at(self, partial: f32) -> f64 {
        self.0 + (self.1 - self.0) * partial as f64
    }
}

impl Span<[f64; 3]> {
    pub fn at(self, partial: f32) -> [f64; 3] {
        std::array::from_fn(|i| self.0[i] + (self.1[i] - self.0[i]) * partial as f64)
    }
}

impl<T: Copy> Span<T> {
    /// A value that is not moving.
    pub fn still(v: T) -> Self {
        Span(v, v)
    }
}

/// The frame being drawn. `yaw` and `pitch` are the interpolated view angles that billboards face.
#[derive(Copy, Clone, Debug, Default)]
pub struct View {
    pub partial: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub camera: [f64; 3],
    /// Entity position of the viewer at the current tick (eye height for the local player), for name tag range.
    pub viewer: [f64; 3],
    /// Fancy graphics: shadows are drawn.
    pub shadows: bool,
    /// The fishing line starts at the body instead of the first-person hand.
    pub third_person: bool,
}

/// The parts of the world entity drawing looks at.
pub trait Surroundings {
    /// True when the block at the position is drawn as a full cube (glass included), so it can carry a shadow.
    fn carries_shadow(&self, x: i32, y: i32, z: i32) -> bool;
    /// Combined light level, 0 to 15.
    fn light_level(&self, x: i32, y: i32, z: i32) -> i32;
    /// Light level mapped through the dimension's brightness curve, 0 to 1.
    fn brightness(&self, x: i32, y: i32, z: i32) -> f32;
}

/// `floor` as an integer block coordinate.
pub(crate) fn block(v: f64) -> i32 {
    v.floor() as i32
}
