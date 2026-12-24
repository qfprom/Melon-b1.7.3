//! Beta 1.7.3 number helpers: the sine table, float-rounded roots, and the java.lang.Math
//! functions whose last bit matters (atan2 goes through fdlibm in Java, not the C library).
use std::sync::OnceLock;

fn table() -> &'static [f32; 65536] {
    static T: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([0f32; 65536]);
        for (i, v) in t.iter_mut().enumerate() {
            *v = ((i as f64) * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32;
        }
        t
    })
}

/// Sine from the 65536-step table.
#[inline]
pub fn sin(v: f32) -> f32 { table()[((v * 10430.378f32) as i32 & 65535) as usize] }

#[inline]
pub fn cos(v: f32) -> f32 { table()[((v * 10430.378f32 + 16384.0f32) as i32 & 65535) as usize] }

/// Square root of an f64, rounded to f32.
#[inline]
pub fn sqrt_d(v: f64) -> f32 { v.sqrt() as f32 }

#[inline]
pub fn sqrt_f(v: f32) -> f32 { (v as f64).sqrt() as f32 }

#[inline]
pub fn floor_d(v: f64) -> i32 {
    let i = v as i32;
    if v < i as f64 { i.wrapping_sub(1) } else { i }
}

#[inline]
pub fn floor_f(v: f32) -> i32 {
    let i = v as i32;
    if v < i as f32 { i.wrapping_sub(1) } else { i }
}

/// Larger of |a| and |b|.
#[inline]
pub fn abs_max(a: f64, b: f64) -> f64 { let (a, b) = (a.abs(), b.abs()); if a > b { a } else { b } }

/// Brings an angle difference into -180..180.
pub fn wrap_degrees(mut a: f32) -> f32 {
    while a < -180.0 { a += 360.0; }
    while a >= 180.0 { a -= 360.0; }
    a
}

/// `java.lang.Math.atan`: argument reduction to one of four intervals, then an odd polynomial.
/// Follows the published fdlibm algorithm so the result matches Java to the last bit.
pub fn atan(x: f64) -> f64 {
    const HI: [f64; 4] = [4.63647609000806093515e-01, 7.85398163397448278999e-01, 9.82793723247329054082e-01, 1.57079632679489655800e+00];
    const LO: [f64; 4] = [2.26987774529616870924e-17, 3.06161699786838301793e-17, 1.39033110312309984516e-17, 6.12323399573676603587e-17];
    const C: [f64; 11] = [
        3.33333333333329318027e-01, -1.99999999998764832476e-01, 1.42857142725034663711e-01, -1.11111104054623557880e-01,
        9.09088713343650656196e-02, -7.69187620504482999495e-02, 6.66107313738753120669e-02, -5.83357013379057348645e-02,
        4.97687799461593236017e-02, -3.65315727442169155270e-02, 1.62858201153657823623e-02];
    if x.is_nan() { return x; }
    let a = x.abs();
    if a >= 7.378697629483821e19 { return (HI[3] + LO[3]).copysign(x); }
    let (r, part) = if a < 0.4375 {
        if a < 1.862645149230957e-9 { return x; }
        (x, None)
    } else if a < 0.6875 { ((2.0 * a - 1.0) / (2.0 + a), Some(0)) }
    else if a < 1.1875 { ((a - 1.0) / (a + 1.0), Some(1)) }
    else if a < 2.4375 { ((a - 1.5) / (1.0 + 1.5 * a), Some(2)) }
    else { (-1.0 / a, Some(3)) };
    let z = r * r;
    let w = z * z;
    let even = z * (C[0] + w * (C[2] + w * (C[4] + w * (C[6] + w * (C[8] + w * C[10])))));
    let odd = w * (C[1] + w * (C[3] + w * (C[5] + w * (C[7] + w * C[9]))));
    match part {
        None => r - r * (even + odd),
        Some(i) => (HI[i] - ((r * (even + odd) - LO[i]) - r)).copysign(x),
    }
}

/// `java.lang.Math.atan2`, built on [`atan`].
pub fn atan2(y: f64, x: f64) -> f64 {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    const PI_LO: f64 = 1.2246467991473531772e-16;
    if x.is_nan() || y.is_nan() { return x + y; }
    if x == 1.0 { return atan(y); }
    let left = x.is_sign_negative();
    if y == 0.0 { return if left { PI.copysign(y) } else { y }; }
    if x == 0.0 { return FRAC_PI_2.copysign(y); }
    if x.is_infinite() {
        let base = if y.is_infinite() { if left { 3.0 * FRAC_PI_4 } else { FRAC_PI_4 } } else if left { PI } else { 0.0 };
        return base.copysign(y);
    }
    if y.is_infinite() { return FRAC_PI_2.copysign(y); }
    let exp = |v: f64| ((v.to_bits() >> 52) & 0x7ff) as i32;
    let k = exp(y) - exp(x);
    let z = if k > 60 { FRAC_PI_2 + 0.5 * PI_LO } else if left && k < -60 { 0.0 } else { atan((y / x).abs()) };
    let z = if left { PI - (z - PI_LO) } else { z };
    z.copysign(y)
}

/// Natural logarithm of a normal positive number. Java's gaussian numbers depend on its last bit.
///
/// Follows the published fdlibm algorithm: split off the power of two, then a polynomial in f / (2 + f).
pub fn ln(x: f64) -> f64 {
    const LN2_HI: f64 = 6.93147180369123816490e-01;
    const LN2_LO: f64 = 1.90821492927058770002e-10;
    const EVEN: [f64; 3] = [3.999999999940941908e-01, 2.222219843214978396e-01, 1.531383769920937332e-01];
    const ODD: [f64; 4] = [6.666666666666735130e-01, 2.857142874366239149e-01, 1.818357216161805012e-01, 1.479819860511658591e-01];
    let bits = x.to_bits();
    let high = (bits >> 32) as i32;
    let fraction = high & 0xfffff;
    // Pick the exponent that leaves a mantissa between sqrt(2)/2 and sqrt(2).
    let carry = (fraction + 0x95f64) & 0x100000;
    let k = ((high >> 20) - 1023 + (carry >> 20)) as f64;
    let mantissa = f64::from_bits(((fraction | (carry ^ 0x3ff00000)) as u64) << 32 | bits & 0xffff_ffff);
    let f = mantissa - 1.0;
    let join = |tail: f64| if k == 0.0 { f - tail } else { k * LN2_HI - ((tail - k * LN2_LO) - f) };
    if (0x000fffff & (2 + fraction)) < 3 {
        if f == 0.0 { return k * LN2_HI + k * LN2_LO; }
        return join(f * f * (0.5 - 0.33333333333333333 * f));
    }
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let r = z * (ODD[0] + w * (ODD[1] + w * (ODD[2] + w * ODD[3]))) + w * (EVEN[0] + w * (EVEN[1] + w * EVEN[2]));
    if (fraction - 0x6147a) | (0x6b851 - fraction) > 0 {
        let half = 0.5 * f * f;
        let tail = s * (half + r);
        if k == 0.0 { f - (half - tail) } else { k * LN2_HI - ((half - (tail + k * LN2_LO)) - f) }
    } else if k == 0.0 {
        f - s * (f - r)
    } else {
        k * LN2_HI - ((s * (f - r) - k * LN2_LO) - f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floors_toward_negative_infinity() {
        assert_eq!((floor_d(-0.5), floor_d(-1.0), floor_d(1.9), floor_f(-2.1)), (-1, -1, 1, -3));
    }
    #[test]
    fn atan2_quadrants() {
        for (y, x) in [(1.0, 2.0), (1.0, -2.0), (-1.0, 2.0), (-3.0, -2.0), (0.0, -1.0), (5.0, 0.0)] {
            assert!((atan2(y, x) - f64::atan2(y, x)).abs() < 1e-15, "{y} {x}");
        }
    }
}
