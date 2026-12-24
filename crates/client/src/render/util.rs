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
