//! Compass and clock needles. Both chase a target angle and swing past it. They spin at random in the Nether.

use super::Dimension;
use crate::math_helper::atan2;
use std::f64::consts::PI;

/// The angle a full random turn uses. Slightly over pi because the original constant is a widened float.
const LOOSE_PI: f64 = std::f32::consts::PI as f64;

/// Angle and speed of a needle, stepped once per tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Needle {
    pub angle: f64,
    pub speed: f64,
}

impl Needle {
    pub fn step(&mut self, target: f64) {
        let mut gap = target - self.angle;
        while gap < -PI {
            gap += PI * 2.0;
        }
        while gap >= PI {
            gap -= PI * 2.0;
        }
        self.speed += gap.clamp(-1.0, 1.0) * 0.1;
        self.speed *= 0.8;
        self.angle += self.speed;
    }
}

/// Where the compass points. `random` is a fresh number in 0.0..1.0. Outside a world the target is 0.
pub fn compass_target(dim: Dimension, player: [f64; 2], yaw: f32, spawn: (i32, i32), random: f64) -> f64 {
    if !dim.has_visible_sky() {
        return random * LOOSE_PI * 2.0;
    }
    let (dx, dz) = (spawn.0 as f64 - player[0], spawn.1 as f64 - player[1]);
    (yaw - 90.0) as f64 * PI / 180.0 - atan2(dz, dx)
}

/// Where the clock dial turns to, given the celestial angle at the end of the tick.
pub fn clock_target(dim: Dimension, angle: f32, random: f64) -> f64 {
    if !dim.has_visible_sky() {
        return random * LOOSE_PI * 2.0;
    }
    (-angle * std::f32::consts::PI * 2.0) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needle_settles_on_target() {
        let mut n = Needle::default();
        for _ in 0..200 {
            n.step(2.0);
        }
        assert!((n.angle - 2.0).abs() < 1e-6);
    }

    #[test]
    fn compass_points_at_spawn() {
        // Spawn due south (+z) of a player looking south.
        let t = compass_target(Dimension::Overworld, [0.0, 0.0], 0.0, (0, 10), 0.0);
        assert!((t + PI).abs() < 1e-12);
    }
}
