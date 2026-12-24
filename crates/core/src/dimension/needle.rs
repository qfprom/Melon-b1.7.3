//! Compass and clock needles. Both chase a target angle and swing past it. They spin at random in the Nether.

use super::Dimension;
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

/// Arctangent as Java computes it (the published fdlibm method: reduce to a small argument, then an odd
/// polynomial). The system library can differ in the last bit.
#[allow(clippy::approx_constant, clippy::excessive_precision)]
fn atan(x: f64) -> f64 {
    // Breakpoint angles atan(0.5), atan(1), atan(1.5), atan(inf) as a high and a low part.
    const HIGH: [f64; 4] =
        [4.63647609000806093515e-01, 7.85398163397448278999e-01, 9.82793723247329054082e-01, 1.57079632679489655800e+00];
    const LOW: [f64; 4] =
        [2.26987774529616870924e-17, 3.06161699786838301793e-17, 1.39033110312309984516e-17, 6.12323399573676603587e-17];
    const ODD: [f64; 6] = [
        3.33333333333329318027e-01,
        1.42857142725034663711e-01,
        9.09088713343650656196e-02,
        6.66107313738753120669e-02,
        4.97687799461593236017e-02,
        1.62858201153657823623e-02,
    ];
    const EVEN: [f64; 5] = [
        -1.99999999998764832476e-01,
        -1.11111104054623557880e-01,
        -7.69187620504482999495e-02,
        -5.83357013379057348645e-02,
        -3.65315727442169155270e-02,
    ];
    let a = x.abs();
    if a >= 2f64.powi(66) {
        return (HIGH[3] + LOW[3]).copysign(x);
    }
    let (part, r) = if a < 0.4375 {
        if a < 2f64.powi(-29) {
            return x;
        }
        (None, x)
    } else if a < 0.6875 {
        (Some(0), (2.0 * a - 1.0) / (2.0 + a))
    } else if a < 1.1875 {
        (Some(1), (a - 1.0) / (a + 1.0))
    } else if a < 2.4375 {
        (Some(2), (a - 1.5) / (1.0 + 1.5 * a))
    } else {
        (Some(3), -1.0 / a)
    };
    let z = r * r;
    let w = z * z;
    let poly = |c: &[f64]| c.iter().rev().fold(0.0, |sum, c| c + w * sum);
    let tail = r * (z * poly(&ODD) + w * poly(&EVEN));
    match part {
        None => r - tail,
        Some(i) => (HIGH[i] - ((tail - LOW[i]) - r)).copysign(x),
    }
}

#[allow(clippy::excessive_precision)]
fn atan2(y: f64, x: f64) -> f64 {
    const PI_LOW: f64 = 1.2246467991473531772e-16;
    if x == 0.0 || y == 0.0 {
        return y.atan2(x); // exact quadrant angles
    }
    let exponent = |v: f64| (v.to_bits() >> 52 & 0x7ff) as i32;
    let gap = exponent(y) - exponent(x);
    let angle = if gap > 60 {
        PI / 2.0 + 0.5 * PI_LOW
    } else if x < 0.0 && gap < -60 {
        0.0
    } else {
        atan((y / x).abs())
    };
    if x > 0.0 { angle } else { PI - (angle - PI_LOW) }.copysign(y)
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
