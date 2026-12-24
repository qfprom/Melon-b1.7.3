//! Fixed 20 TPS clock with partial ticks.
//!
//! Beta reads two clocks. The high resolution one drives the game, and the wall clock is used to
//! estimate how far the high resolution one drifts. A frame can never advance the game by more than
//! one second, and never runs more than ten ticks; whatever is over that limit is dropped.

pub const MAX_TICKS_PER_FRAME: i32 = 10;

/// Milliseconds from the wall clock and nanoseconds from the monotonic clock, read together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub wall_ms: i64,
    pub mono_ns: i64,
}

impl Now {
    pub fn read() -> Self {
        use std::sync::OnceLock;
        use std::time::{Instant, SystemTime, UNIX_EPOCH};
        static START: OnceLock<Instant> = OnceLock::new();
        let start = *START.get_or_init(Instant::now);
        let wall_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        Now { wall_ms, mono_ns: start.elapsed().as_nanos() as i64 }
    }
}

#[derive(Debug, Clone)]
pub struct Timer {
    pub ticks_per_second: f32,
    /// Game speed multiplier. Always 1 in normal play.
    pub speed: f32,
    /// Whole ticks to run for the current frame.
    pub ticks: i32,
    /// Fraction of a tick to interpolate by when drawing.
    pub partial: f32,
    leftover: f32,
    last_seconds: f64,
    last_wall_ms: i64,
    sync_mono_ms: i64,
    wall_since_sync: i64,
    drift: f64,
}

impl Timer {
    pub fn new(ticks_per_second: f32, now: Now) -> Self {
        Timer {
            ticks_per_second,
            speed: 1.0,
            ticks: 0,
            partial: 0.0,
            leftover: 0.0,
            last_seconds: 0.0,
            last_wall_ms: now.wall_ms,
            sync_mono_ms: now.mono_ns / 1_000_000,
            wall_since_sync: 0,
            drift: 1.0,
        }
    }

    /// Call once per frame, then run `self.ticks` ticks and draw with `self.partial`.
    pub fn advance(&mut self, now: Now) {
        let wall_delta = now.wall_ms - self.last_wall_ms;
        let mono_ms = now.mono_ns / 1_000_000;
        let seconds = mono_ms as f64 / 1000.0;

        if !(0..=1000).contains(&wall_delta) {
            // The wall clock jumped or the frame took over a second: skip the lost time.
            self.last_seconds = seconds;
        } else {
            self.wall_since_sync += wall_delta;
            if self.wall_since_sync > 1000 {
                let measured = self.wall_since_sync as f64 / (mono_ms - self.sync_mono_ms) as f64;
                self.drift += (measured - self.drift) * 0.2f32 as f64;
                self.sync_mono_ms = mono_ms;
                self.wall_since_sync = 0;
            }
            if self.wall_since_sync < 0 {
                self.sync_mono_ms = mono_ms;
            }
        }
        self.last_wall_ms = now.wall_ms;

        let mut elapsed = (seconds - self.last_seconds) * self.drift;
        self.last_seconds = seconds;
        if elapsed < 0.0 {
            elapsed = 0.0;
        }
        if elapsed > 1.0 {
            elapsed = 1.0;
        }

        let total = (self.leftover as f64 + elapsed * self.speed as f64 * self.ticks_per_second as f64) as f32;
        self.ticks = total as i32;
        self.leftover = total - self.ticks as f32;
        self.ticks = self.ticks.min(MAX_TICKS_PER_FRAME);
        self.partial = self.leftover;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: i64) -> Now {
        Now { wall_ms: 1_000_000 + ms, mono_ns: ms * 1_000_000 }
    }

    #[test]
    fn runs_twenty_ticks_per_second() {
        let mut t = Timer::new(20.0, at(0));
        t.advance(at(0));
        let mut total = 0;
        for i in 1..=100 {
            t.advance(at(i * 10));
            total += t.ticks;
            assert!((0.0..1.0).contains(&t.partial));
        }
        assert!((19..=20).contains(&total), "{total}");
    }

    #[test]
    fn long_frames_are_capped_at_ten_ticks() {
        let mut t = Timer::new(20.0, at(0));
        t.advance(at(0));
        t.advance(at(900));
        assert_eq!(t.ticks, 10);
        t.advance(at(901));
        assert_eq!(t.ticks, 0);
    }
}
