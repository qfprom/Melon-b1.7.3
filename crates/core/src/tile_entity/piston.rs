//! The saved form of a block a piston moves. While it moves, `World::moving_blocks` holds it.

/// A block on its way while a piston pushes or pulls it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piston {
    pub block: u8,
    pub meta: u8,
    /// Side the piston faces: 0 down, 1 up, 2 north (-z), 3 south, 4 west (-x), 5 east.
    pub facing: u8,
    pub extending: bool,
    /// Draw this block as the piston's own head. Not saved.
    pub is_base: bool,
    /// Way done, 0.0..=1.0, now and one tick ago.
    pub progress: f32,
    pub last_progress: f32,
}
