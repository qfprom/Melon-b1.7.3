//! Moving a small box through the world, for particles.

use super::source::{cell, WorldSource};
use super::util::floor;

/// Min corner, max corner.
pub type Box3 = [f64; 6];

/// Grows a box in the direction of a motion.
fn swept(b: Box3, d: [f64; 3]) -> Box3 {
    std::array::from_fn(|i| {
        let v = d[i % 3];
        if (i < 3 && v < 0.0) || (i >= 3 && v > 0.0) { b[i] + v } else { b[i] }
    })
}

pub fn shifted(b: Box3, d: [f64; 3]) -> Box3 {
    std::array::from_fn(|i| b[i] + d[i % 3])
}

/// Shortens a motion along one axis so that `b` stops at `wall`.
fn stop_at(wall: &Box3, b: &Box3, axis: usize, motion: f64) -> f64 {
    let overlaps = |i: usize| b[i + 3] > wall[i] && b[i] < wall[i + 3];
    if !(0..3).filter(|&i| i != axis).all(overlaps) {
        return motion;
    }
    if motion > 0.0 && b[axis + 3] <= wall[axis] {
        motion.min(wall[axis] - b[axis + 3])
    } else if motion < 0.0 && b[axis] >= wall[axis + 3] {
        motion.max(wall[axis + 3] - b[axis])
    } else {
        motion
    }
}

/// Moves a box as far as it can go: height first, then x, then z. Returns the motion that was possible.
pub fn slide(w: &dyn WorldSource, b: &mut Box3, motion: [f64; 3]) -> [f64; 3] {
    let walls = w.collision_boxes(swept(*b, motion));
    let mut done = motion;
    for axis in [1, 0, 2] {
        for wall in &walls {
            done[axis] = stop_at(wall, b, axis, done[axis]);
        }
        let mut step = [0.0; 3];
        step[axis] = done[axis];
        *b = shifted(*b, step);
    }
    done
}

/// Calls `f` with every block from one corner to the other, if all their chunks are there.
pub fn for_blocks(w: &dyn WorldSource, min: [i32; 3], max: [i32; 3], mut f: impl FnMut(u8)) {
    if !area_loaded(w, min, max) {
        return;
    }
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                f(cell(w, x, y, z).id);
            }
        }
    }
}

pub fn area_loaded(w: &dyn WorldSource, min: [i32; 3], max: [i32; 3]) -> bool {
    max[1] >= 0
        && min[1] < super::source::HEIGHT
        && (min[0] >> 4..=max[0] >> 4).all(|cx| (min[2] >> 4..=max[2] >> 4).all(|cz| w.counts_as_loaded(cx, cz)))
}

pub fn corners(b: &Box3, inset: f64) -> ([i32; 3], [i32; 3]) {
    (std::array::from_fn(|i| floor(b[i] + inset)), std::array::from_fn(|i| floor(b[i + 3] - inset)))
}
