//! A block a piston moves. Its cell holds block 36 meanwhile.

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

impl Piston {
    pub fn new(block: u8, meta: u8, facing: u8, extending: bool, is_base: bool) -> Self {
        Self { block, meta, facing, extending, is_base, progress: 0.0, last_progress: 0.0 }
    }

    pub fn progress_at(&self, partial: f32) -> f32 {
        self.last_progress + (self.progress - self.last_progress) * partial.min(1.0)
    }

    /// Where to draw the block relative to its cell.
    pub fn offset(&self, partial: f32) -> (f32, f32, f32) {
        let p = self.progress_at(partial);
        let back = if self.extending { p - 1.0 } else { 1.0 - p };
        let (dx, dy, dz) = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)][self.facing as usize % 6];
        (back * dx as f32, back * dy as f32, back * dz as f32)
    }
}
