//! Progress of the block being dug, with the tapping sound and the pause after each block.

use crate::audio::blocks::{self, Cue};
use crate::plug::Session;

/// Ticks to wait after a block breaks before the next one takes damage.
const PAUSE_AFTER_BREAK: i32 = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Digging {
    target: (i32, i32, i32),
    /// 0 to 1; the block breaks at 1.
    progress: f32,
    prev_progress: f32,
    ticks: f32,
    pause: i32,
    /// Servers are told when digging starts, so they need to know whether it is still the same dig.
    active: bool,
}

impl Default for Digging {
    fn default() -> Self {
        Digging { target: (-1, -1, -1), progress: 0.0, prev_progress: 0.0, ticks: 0.0, pause: 0, active: false }
    }
}

impl Digging {
    /// Runs at the start of every unpaused tick.
    pub fn tick(&mut self) {
        self.prev_progress = self.progress;
    }

    /// Progress for the crack texture and the overlay, between two ticks.
    pub fn shown(&self, partial: f32) -> f32 {
        if self.progress <= 0.0 {
            0.0
        } else {
            self.prev_progress + (self.progress - self.prev_progress) * partial
        }
    }

    /// Progress after the last tick and after the one before.
    pub fn progress(&self) -> (f32, f32) {
        (self.progress, self.prev_progress)
    }

    /// The button was released or the crosshair left the blocks.
    pub fn stop(&mut self, remote: bool) {
        self.progress = 0.0;
        if remote {
            self.active = false;
        } else {
            self.pause = 0;
        }
    }

    /// The first hit on a block.
    pub fn start(&mut self, s: &mut dyn Session, x: i32, y: i32, z: i32, face: i32) {
        if s.is_remote() && self.active && self.target == (x, y, z) {
            return;
        }
        s.hit_block(x, y, z, face);
        let solid = s.block_id(x, y, z) > 0;
        if solid && self.progress == 0.0 {
            s.click_block(x, y, z);
        }
        if solid && s.dig_speed(x, y, z) >= 1.0 {
            s.break_block(x, y, z, face, false);
        } else if s.is_remote() {
            self.active = true;
            self.retarget(x, y, z);
        }
    }

    /// The button is held on a block for one more tick. `play` gets the tapping sound.
    pub fn hold(&mut self, s: &mut dyn Session, x: i32, y: i32, z: i32, face: i32, play: &mut dyn FnMut(Cue)) {
        let remote = s.is_remote();
        if remote {
            if !self.active {
                return;
            }
            s.report_slot();
        }
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        if self.target != (x, y, z) {
            if remote {
                self.start(s, x, y, z, face);
            } else {
                self.retarget(x, y, z);
            }
            return;
        }
        let id = s.block_id(x, y, z);
        if id == 0 {
            self.active = false;
            return;
        }
        self.progress += s.dig_speed(x, y, z);
        if self.ticks % 4.0 == 0.0 {
            play(blocks::digging(id, x, y, z));
        }
        self.ticks += 1.0;
        if self.progress >= 1.0 {
            self.active = false;
            s.break_block(x, y, z, face, true);
            self.progress = 0.0;
            self.prev_progress = 0.0;
            self.ticks = 0.0;
            self.pause = PAUSE_AFTER_BREAK;
        }
    }

    fn retarget(&mut self, x: i32, y: i32, z: i32) {
        self.target = (x, y, z);
        self.progress = 0.0;
        self.prev_progress = 0.0;
        self.ticks = 0.0;
    }
}
