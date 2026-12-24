/// Java-compatible java.util.Random (LCG) for Beta parity.
/// Algorithm reference: java.util.Random (public spec).
#[derive(Debug, Clone)]
pub struct JavaRandom {
    seed: i64,
    pub calls: u64,
    /// Second value of the last gaussian pair, handed out by the next call.
    spare_gaussian: Option<f64>,
}

const MULTIPLIER: i64 = 0x5DEECE66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1i64 << 48) - 1;

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        let mut r = Self { seed: 0, calls: 0, spare_gaussian: None };
        r.set_seed(seed);
        r
    }

    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULTIPLIER) & MASK;
        self.spare_gaussian = None;
    }

    fn next(&mut self, bits: i32) -> i32 {
        self.calls += 1;
        self.seed = (self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND)) & MASK;
        ((self.seed as u64) >> (48 - bits)) as i32
    }

    pub fn next_i32(&mut self) -> i32 {
        self.next(32)
    }

    pub fn next_i32_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        // power of two
        if (bound & -bound) == bound {
            return (((bound as i64) * (self.next(31) as i64)) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    pub fn next_long(&mut self) -> i64 {
        ((self.next_i32() as i64) << 32).wrapping_add(self.next_i32() as i64)
    }

    pub fn next_bool(&mut self) -> bool {
        self.next(1) != 0
    }

    pub fn next_f32(&mut self) -> f32 {
        self.next(24) as f32 / ((1u32 << 24) as f32)
    }

    pub fn next_f64(&mut self) -> f64 {
        let top = (self.next(26) as i64) << 27;
        let bottom = self.next(27) as i64;
        ((top + bottom) as f64) / ((1u64 << 53) as f64)
    }

    /// Normal distribution, made two at a time by the polar method.
    pub fn next_gaussian(&mut self) -> f64 {
        if let Some(g) = self.spare_gaussian.take() { return g; }
        loop {
            let a = 2.0 * self.next_f64() - 1.0;
            let b = 2.0 * self.next_f64() - 1.0;
            let s = a * a + b * b;
            if s < 1.0 && s != 0.0 {
                let scale = (-2.0 * s.ln() / s).sqrt();
                self.spare_gaussian = Some(b * scale);
                return a * scale;
            }
        }
    }

    /// Returns current internal seed state (for debugging/parity checks).
    pub fn seed_state(&self) -> i64 { self.seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_java_util_random_seed_12345() {
        let mut r = JavaRandom::new(12345);
        assert_eq!(r.next_i32(), 1553932502);
        assert_eq!(r.next_i32(), -2090749135);
        assert_eq!(r.next_i32_bound(1000), 241);
        assert_eq!(r.next_long(), -1528963862231680626);
        let f = r.next_f32();
        assert!((f - 0.037672937).abs() < 1e-7, "f32={f}");
        let d = r.next_f64();
        assert!((d - 0.32647575623792624).abs() < 1e-16, "f64={d}");
    }

    #[test]
    fn matches_java_util_random_seed_0() {
        let mut r = JavaRandom::new(0);
        assert_eq!(r.next_i32(), -1155484576);
        assert_eq!(r.next_i32(), -723955400);
        assert_eq!(r.next_i32(), 1033096058);
        assert_eq!(r.next_i32(), -1690734402);
        assert_eq!(r.next_i32(), -1557280266);
    }

    #[test]
    fn matches_java_util_random_bound_and_bool() {
        let mut r = JavaRandom::new(1);
        assert_eq!(r.next_i32(), -1155869325);
        assert_eq!(r.next_i32_bound(16), 1);
        assert_eq!(r.next_bool(), false);
    }
}
