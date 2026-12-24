//! Bounds that some block types remember from one call to the next.
//!
//! Beta keeps one box per block type and shapes it to whichever block was looked at last. Most types shape
//! it again before each use. The types here do not always, so the block that was touched last shows through:
//! the collision box of a moving piston is the shape of the last piston aimed at, and a ray meets a ladder
//! where the last ladder that a collision search or an outline touched would be.

use super::ids::{LADDER, PISTON, PISTON_HEAD, PISTON_MOVING, STICKY_PISTON};
use crate::physics::Aabb;
use std::cell::Cell;

const FULL: Aabb = Aabb { min_x: 0.0, min_y: 0.0, min_z: 0.0, max_x: 1.0, max_y: 1.0, max_z: 1.0 };
const TYPES: [u8; 5] = [STICKY_PISTON, PISTON, PISTON_HEAD, PISTON_MOVING, LADDER];

thread_local! {
    static LAST: Cell<[Aabb; TYPES.len()]> = const { Cell::new([FULL; TYPES.len()]) };
}

fn slot(id: u8) -> Option<usize> { TYPES.iter().position(|&t| t == id) }

/// Does this block type keep its bounds between calls?
pub(super) fn keeps(id: u8) -> bool { slot(id).is_some() }

/// What the type was last given: a full block before anything has touched one.
pub(super) fn get(id: u8) -> Aabb { slot(id).map_or(FULL, |i| LAST.get()[i]) }

pub(super) fn set(id: u8, bounds: Aabb) {
    let Some(i) = slot(id) else { return };
    let mut all = LAST.get();
    all[i] = bounds;
    LAST.set(all);
}

/// Back to a full block.
pub(super) fn forget(id: u8) { set(id, FULL); }

/// As if the game had just started.
pub(super) fn reset() { LAST.set([FULL; TYPES.len()]); }
