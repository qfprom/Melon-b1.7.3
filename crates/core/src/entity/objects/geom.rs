//! Box and segment arithmetic, plus `java.lang.Math` functions whose last bit matters.

use crate::physics::Aabb;
use crate::world::World;
use crate::Vec3d;

/// Square root rounded to `float`, as all of Beta's distance code does.
pub fn sqrt_f(v: f64) -> f32 { v.sqrt() as f32 }

pub fn distance(a: Vec3d, b: Vec3d) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    sqrt_f(dx * dx + dy * dy + dz * dz) as f64
}

fn distance_sq(a: Vec3d, b: Vec3d) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    dx * dx + dy * dy + dz * dz
}

/// The box grown by the given amounts on both sides of each axis. Negative amounts shrink it.
pub fn grow(b: &Aabb, x: f64, y: f64, z: f64) -> Aabb {
    Aabb::new(b.min_x - x, b.min_y - y, b.min_z - z, b.max_x + x, b.max_y + y, b.max_z + z)
}

/// The box extended towards the direction of movement.
pub fn stretch(b: &Aabb, x: f64, y: f64, z: f64) -> Aabb {
    Aabb::new(
        b.min_x + x.min(0.0), b.min_y + y.min(0.0), b.min_z + z.min(0.0),
        b.max_x + x.max(0.0), b.max_y + y.max(0.0), b.max_z + z.max(0.0),
    )
}

/// Is the point strictly inside the box?
pub fn contains(b: &Aabb, p: Vec3d) -> bool {
    p.x > b.min_x && p.x < b.max_x && p.y > b.min_y && p.y < b.max_y && p.z > b.min_z && p.z < b.max_z
}

/// Where the segment enters the box, with the face it enters through.
pub fn clip(b: &Aabb, from: Vec3d, to: Vec3d) -> Option<(Vec3d, u8)> { clip_by(b, from, to, distance_sq) }

/// [`clip`] with a choice of distance. Blocks use the rounded [`distance`], so near ties fall differently.
pub fn clip_by(b: &Aabb, from: Vec3d, to: Vec3d, dist: fn(Vec3d, Vec3d) -> f64) -> Option<(Vec3d, u8)> {
    let d = Vec3d::new(to.x - from.x, to.y - from.y, to.z - from.z);
    let along = |start: f64, delta: f64, plane: f64| -> Option<Vec3d> {
        if delta * delta < 1.0E-7f32 as f64 { return None; }
        let t = (plane - start) / delta;
        (0.0..=1.0).contains(&t).then(|| Vec3d::new(from.x + d.x * t, from.y + d.y * t, from.z + d.z * t))
    };
    let in_x = |p: &Vec3d| p.x >= b.min_x && p.x <= b.max_x;
    let in_y = |p: &Vec3d| p.y >= b.min_y && p.y <= b.max_y;
    let in_z = |p: &Vec3d| p.z >= b.min_z && p.z <= b.max_z;
    let candidates = [
        (along(from.x, d.x, b.min_x).filter(|p| in_y(p) && in_z(p)), 4),
        (along(from.x, d.x, b.max_x).filter(|p| in_y(p) && in_z(p)), 5),
        (along(from.y, d.y, b.min_y).filter(|p| in_x(p) && in_z(p)), 0),
        (along(from.y, d.y, b.max_y).filter(|p| in_x(p) && in_z(p)), 1),
        (along(from.z, d.z, b.min_z).filter(|p| in_x(p) && in_y(p)), 2),
        (along(from.z, d.z, b.max_z).filter(|p| in_x(p) && in_y(p)), 3),
    ];
    let mut best: Option<(Vec3d, u8)> = None;
    for (point, face) in candidates {
        let Some(p) = point else { continue };
        if best.is_none_or(|(q, _)| dist(from, p) < dist(from, q)) { best = Some((p, face)); }
    }
    best
}

/// The box that surrounds everything solid in one block, if there is anything solid.
pub fn solid_box(world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let (fx, fy, fz) = (x as f64, y as f64, z as f64);
    let area = Aabb::new(fx - 0.5, fy - 0.5, fz - 0.5, fx + 1.5, fy + 2.0, fz + 1.5);
    let mut parts = Vec::new();
    crate::block::collision_boxes(world, x, y, z, &area, &mut parts);
    parts.into_iter().reduce(|a, b| {
        Aabb::new(
            a.min_x.min(b.min_x), a.min_y.min(b.min_y), a.min_z.min(b.min_z),
            a.max_x.max(b.max_x), a.max_y.max(b.max_y), a.max_z.max(b.max_z),
        )
    })
}

/// Angle in degrees of the vector (`along`, `up`), as the flying objects compute it.
pub fn degrees(y: f64, x: f64) -> f32 { (atan2(y, x) * 180.0 / std::f32::consts::PI as f64) as f32 }

/// Bring `prev` within half a turn of `now`.
pub fn unwrap_angle(now: f32, mut prev: f32) -> f32 {
    while now - prev < -180.0 { prev -= 360.0; }
    while now - prev >= 180.0 { prev += 360.0; }
    prev
}

fn atan(x: f64) -> f64 {
    // Argument reduction to |x| < 7/16 around 0, 0.5, 1, 1.5 and infinity, then an odd polynomial
    // (the FreeBSD msun coefficients, which is what java.lang.StrictMath specifies).
    const HI: [f64; 4] = [4.636_476_090_008_060_9e-1, 7.853_981_633_974_482_8e-1, 9.827_937_232_473_290_5e-1, 1.570_796_326_794_896_6];
    const LO: [f64; 4] = [2.269_877_745_296_168_7e-17, 3.061_616_997_868_383e-17, 1.390_331_103_123_099_8e-17, 6.123_233_995_736_766e-17];
    const C: [f64; 11] = [
        3.333_333_333_333_293e-1, -1.999_999_999_987_648_3e-1, 1.428_571_427_250_346_6e-1, -1.111_111_040_546_235_6e-1,
        9.090_887_133_436_507e-2, -7.691_876_205_044_83e-2, 6.661_073_137_387_531e-2, -5.833_570_133_790_573_5e-2,
        4.976_877_994_615_932_4e-2, -3.653_157_274_421_691_6e-2, 1.628_582_011_536_578_2e-2,
    ];
    let a = x.abs();
    if a.is_nan() { return x; }
    if a >= 2f64.powi(66) { return (HI[3] + LO[3]).copysign(x); }
    let (r, part) = if a < 0.4375 {
        if a < 2f64.powi(-29) { return x; }
        (x, None)
    } else if a < 0.6875 {
        ((2.0 * a - 1.0) / (2.0 + a), Some(0))
    } else if a < 1.1875 {
        ((a - 1.0) / (a + 1.0), Some(1))
    } else if a < 2.4375 {
        ((a - 1.5) / (1.0 + 1.5 * a), Some(2))
    } else {
        (-1.0 / a, Some(3))
    };
    let z = r * r;
    let w = z * z;
    let odd = z * (C[0] + w * (C[2] + w * (C[4] + w * (C[6] + w * (C[8] + w * C[10])))));
    let even = w * (C[1] + w * (C[3] + w * (C[5] + w * (C[7] + w * C[9]))));
    match part {
        None => r - r * (odd + even),
        Some(i) => (HI[i] - ((r * (odd + even) - LO[i]) - r)).copysign(x),
    }
}

/// `java.lang.Math.atan2`. The platform's own function can differ in the last bit.
pub fn atan2(y: f64, x: f64) -> f64 {
    use std::f64::consts::PI;
    const PI_LO: f64 = 1.224_646_799_147_353_2e-16;
    if x.is_nan() || y.is_nan() { return f64::NAN; }
    if x == 1.0 { return atan(y); }
    let left = x.is_sign_negative();
    if y == 0.0 { return if left { PI.copysign(y) } else { y }; }
    if x == 0.0 { return (PI / 2.0).copysign(y); }
    if x.is_infinite() || y.is_infinite() { return y.atan2(x); }
    let exponent = |v: f64| (v.to_bits() >> 52 & 0x7ff) as i32;
    let k = exponent(y) - exponent(x);
    let mut z = if k > 60 { PI / 2.0 + 0.5 * PI_LO } else if left && k < -60 { 0.0 } else { atan((y / x).abs()) };
    if left {
        z = if y > 0.0 { PI - (z - PI_LO) } else { (z - PI_LO) - PI };
        z
    } else if y < 0.0 { -z } else { z }
}
