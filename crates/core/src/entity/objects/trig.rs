//! Double precision sine and cosine as `java.lang.StrictMath` defines them.
//!
//! Boats use `Math.sin`, whose last bit depends on the Java version and the processor. `StrictMath` is the
//! one answer Java pins down, and always a legal result for `Math`. It follows the published fdlibm method:
//! take off quarter turns with a two-part remainder, then one of two short polynomials.

const QUARTER: [f64; 3] = [1.570_796_326_734_125_614_17, 6.077_100_506_303_965_976_6e-11, 2.022_266_248_711_166_455_8e-21];
/// What is left of a quarter turn after one, two and three of the parts above.
const REST: [f64; 3] = [6.077_100_506_506_192_249_32e-11, 2.022_266_248_795_950_631_54e-21, 8.478_427_660_368_899_569_97e-32];

fn top(v: f64) -> i32 { (v.to_bits() >> 32) as i32 & 0x7fff_ffff }
fn exponent(v: f64) -> i32 { top(v) >> 20 }

/// Remainder after taking off the nearest whole number of quarter turns, as value and correction.
fn reduce(x: f64) -> (i32, f64, f64) {
    let a = x.abs();
    if top(a) <= 0x3fe9_21fb { return (0, x, 0.0); }
    let n = if top(a) < 0x4002_d97c { 1 } else { (a * std::f64::consts::FRAC_2_PI + 0.5) as i32 };
    let turns = n as f64;
    let mut r = a - turns * QUARTER[0];
    let mut w = turns * REST[0];
    let mut y = r - w;
    // Close to a whole quarter turn most digits cancel, so bring in more parts.
    if n >= 32 || top(a) == top(turns * std::f64::consts::FRAC_PI_2) {
        for (i, lost) in [(1, 16), (2, 49)] {
            if exponent(a) - exponent(y) <= lost { break; }
            let before = r;
            w = turns * QUARTER[i];
            r = before - w;
            w = turns * REST[i] - ((before - r) - w);
            y = r - w;
        }
    }
    let tail = (r - y) - w;
    if x < 0.0 { (-n, -y, -tail) } else { (n, y, tail) }
}

fn sin_part(x: f64, tail: f64) -> f64 {
    const S: [f64; 6] = [
        -1.666_666_666_666_663_243_48e-1, 8.333_333_333_322_489_461_24e-3, -1.984_126_982_985_794_931_34e-4,
        2.755_731_370_707_006_767_89e-6, -2.505_076_025_340_686_341_95e-8, 1.589_690_995_211_550_102_21e-10,
    ];
    if exponent(x) < 0x3e4 { return x; }
    let z = x * x;
    let v = z * x;
    let r = S[1] + z * (S[2] + z * (S[3] + z * (S[4] + z * S[5])));
    if tail == 0.0 { x + v * (S[0] + z * r) } else { x - ((z * (0.5 * tail - v * r) - tail) - v * S[0]) }
}

fn cos_part(x: f64, tail: f64) -> f64 {
    const C: [f64; 6] = [
        4.166_666_666_666_660_190_37e-2, -1.388_888_888_887_410_957_49e-3, 2.480_158_728_947_672_941_78e-5,
        -2.755_731_435_139_066_330_35e-7, 2.087_572_321_298_174_827_9e-9, -1.135_964_755_778_819_482_65e-11,
    ];
    if exponent(x) < 0x3e4 { return 1.0; }
    let z = x * x;
    let r = z * (C[0] + z * (C[1] + z * (C[2] + z * (C[3] + z * (C[4] + z * C[5])))));
    let hx = top(x);
    if hx < 0x3fd3_3333 { return 1.0 - (0.5 * z - (z * r - x * tail)); }
    let q = if hx > 0x3fe9_0000 { 0.28125 } else { f64::from_bits(((hx - 0x0020_0000) as u64) << 32) };
    (1.0 - q) - ((0.5 * z - q) - (z * r - x * tail))
}

/// Sine and cosine of `x` radians, for angles up to about a hundred thousand turns.
pub fn sin_cos(x: f64) -> (f64, f64) {
    let (n, y, tail) = reduce(x);
    let (s, c) = (sin_part(y, tail), cos_part(y, tail));
    match n & 3 { 0 => (s, c), 1 => (c, -s), 2 => (-s, -c), _ => (-c, s) }
}
