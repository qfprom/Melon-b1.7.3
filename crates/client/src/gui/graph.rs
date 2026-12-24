//! The frame time graph of the debug screen, in window pixels.

use super::canvas::{rgb, Canvas, Layer};

/// Nanoseconds per pixel.
const STEP: i64 = 200_000;
/// One frame at 60 per second.
const GOOD: i64 = 16_666_666;

/// `frames` and `ticks` are rings in nanoseconds, and `next` is where the next frame goes.
pub fn draw(frames: &[i64], ticks: &[i64], next: usize, height: i32) -> Layer {
    let mut c = Canvas::new();
    let width = frames.len() as i32;
    let band = |c: &mut Canvas, top: i32, bottom: i32, x0: i32, x1: i32, color: u32| {
        let p = |x: i32, y: i32| ([x as f32, y as f32, 0.0], [0.0; 2]);
        c.quad("", [p(x0, bottom), p(x1, bottom), p(x1, top), p(x0, top)], rgb(color));
    };
    let good = (GOOD / STEP) as i32;
    let average = (frames.iter().sum::<i64>() / STEP / i64::from(width.max(1))) as i32;
    band(&mut c, height - good, height, 0, width, 0x000000);
    band(&mut c, height - good * 2, height - good, 0, width, 0x200000);
    band(&mut c, height - average, height, 0, width, 0x400000);
    for (i, (&frame, &tick)) in frames.iter().zip(ticks).enumerate() {
        // Older frames fade away.
        let age = ((i + frames.len() - next % frames.len()) % frames.len()) as u32;
        let fade = |v: u32| v * v / 255;
        let light = fade(fade(age * 255 / frames.len() as u32));
        let (x, top) = (i as i32, height - (frame / STEP) as i32);
        band(&mut c, top, height, x, x + 1, if frame > GOOD { light << 16 } else { light << 8 });
        band(&mut c, top, top + (tick / STEP) as i32, x, x + 1, light << 16 | light << 8 | light);
    }
    c.layer
}
