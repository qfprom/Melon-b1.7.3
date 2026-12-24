//! `java.util.Random`, bit for bit (algorithm from its public specification).

#[derive(Debug, Clone, PartialEq)]
pub struct JavaRandom {
    seed: i64,
    spare_gaussian: Option<f64>,
}

const MULTIPLIER: i64 = 0x5DEECE66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1i64 << 48) - 1;

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self { seed: (seed ^ MULTIPLIER) & MASK, spare_gaussian: None }
    }

    pub fn set_seed(&mut self, seed: i64) {
        *self = Self::new(seed);
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    pub fn next_i32(&mut self) -> i32 {
        self.next(32)
    }

    pub fn next_i32_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            // Java relies on this sum wrapping to reject the uneven tail of the range.
            if (bits - val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    pub fn next_long(&mut self) -> i64 {
        let high = self.next(32) as i64;
        (high << 32).wrapping_add(self.next(32) as i64)
    }

    pub fn next_bool(&mut self) -> bool {
        self.next(1) != 0
    }

    pub fn next_f32(&mut self) -> f32 {
        self.next(24) as f32 / (1u32 << 24) as f32
    }

    pub fn next_f64(&mut self) -> f64 {
        let high = (self.next(26) as i64) << 27;
        (high + self.next(27) as i64) as f64 / (1u64 << 53) as f64
    }

    pub fn next_gaussian(&mut self) -> f64 {
        if let Some(g) = self.spare_gaussian.take() {
            return g;
        }
        loop {
            let a = 2.0 * self.next_f64() - 1.0;
            let b = 2.0 * self.next_f64() - 1.0;
            let s = a * a + b * b;
            if s < 1.0 && s != 0.0 {
                let m = (-2.0 * crate::math_helper::ln(s) / s).sqrt();
                self.spare_gaussian = Some(b * m);
                return a * m;
            }
        }
    }

    /// Current internal 48-bit state, for debugging and parity checks.
    pub fn seed_state(&self) -> i64 {
        self.seed
    }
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

    #[test]
    fn bound_near_int_max_does_not_overflow() {
        let mut r = JavaRandom::new(12345);
        for _ in 0..1000 {
            let v = r.next_i32_bound((1 << 30) + 1);
            assert!((0..=1 << 30).contains(&v));
        }
    }
}
