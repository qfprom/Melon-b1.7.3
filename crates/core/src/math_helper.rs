/// MathHelper (mapped from in): Beta 1.7.3 uses a 65536-entry sin lookup table.
/// sin(x) = table[(x * 10430.378) as i32 & 65535]
/// cos(x) = table[(x * 10430.378 + 16384.0) as i32 & 65535]
use std::sync::OnceLock;

fn table() -> &'static [f32; 65536] {
    static T: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([0f32; 65536]);
        for i in 0..65536 {
            t[i] = ((i as f64) * 2.0 * std::f64::consts::PI / 65536.0).sin() as f32;
        }
        t
    }).as_ref()
}

#[inline]
pub fn sin(v: f32) -> f32 {
    let idx = ((v * 10430.378f32) as i32) as u32 & 65535;
    table()[idx as usize]
}

#[inline]
pub fn cos(v: f32) -> f32 {
    let idx = ((v * 10430.378f32 + 16384.0f32) as i32) as u32 & 65535;
    table()[idx as usize]
}
