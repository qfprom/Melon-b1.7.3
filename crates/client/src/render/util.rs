//! Beta's table-based trigonometry. Texture animation and fluid surfaces depend on its rounding.

use std::sync::OnceLock;

fn table() -> &'static [f32; 65536] {
    static TABLE: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let values: Vec<f32> =
            (0..65536).map(|i| (f64::from(i) * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32).collect();
        values.into_boxed_slice().try_into().expect("table size")
    })
}

pub fn sin(v: f32) -> f32 {
    table()[((v * 10430.378) as i32 & 65535) as usize]
}

pub fn cos(v: f32) -> f32 {
    table()[((v * 10430.378 + 16384.0) as i32 & 65535) as usize]
}

/// `floor` as an integer, for block coordinates.
pub fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// Colours pass through bytes on their way to the GPU, cut rather than rounded.
pub fn quantize(c: [f32; 4]) -> [f32; 4] {
    c.map(|v| f32::from((v * 255.0) as u8) / 255.0)
}

/// Random numbers with Java's normal distribution on top of `JavaRandom`.
pub struct Gauss {
    rand: melon_core::java_random::JavaRandom,
    spare: Option<f64>,
}

impl Gauss {
    pub fn new(seed: i64) -> Self {
        Self { rand: melon_core::java_random::JavaRandom::new(seed), spare: None }
    }

    pub fn next_f32(&mut self) -> f32 {
        self.rand.next_f32()
    }

    /// Polar method: values come in pairs, the second one is kept for the next call.
    pub fn next(&mut self) -> f64 {
        if let Some(v) = self.spare.take() {
            return v;
        }
        loop {
            let a = 2.0 * self.rand.next_f64() - 1.0;
            let b = 2.0 * self.rand.next_f64() - 1.0;
            let s = a * a + b * b;
            if s < 1.0 && s != 0.0 {
                let scale = (-2.0 * s.ln() / s).sqrt();
                self.spare = Some(b * scale);
                return a * scale;
            }
        }
    }
}
