//! Digging in a session of the client. The rules are the core's ([`melon_core::digging`]).

use crate::audio::blocks::{self, Cue};
use crate::plug::Session;
use melon_core::digging::Ground;

/// The world of a session. `play` gets the tapping sound.
pub struct InSession<'a> {
    pub session: &'a mut dyn Session,
    pub play: &'a mut dyn FnMut(Cue),
}

impl Ground for InSession<'_> {
    fn is_remote(&self) -> bool {
        self.session.is_remote()
    }
    fn block_id(&self, (x, y, z): (i32, i32, i32)) -> u8 {
        self.session.block_id(x, y, z)
    }
    fn dig_speed(&self, (x, y, z): (i32, i32, i32)) -> f32 {
        self.session.dig_speed(x, y, z)
    }
    fn report_slot(&mut self) {
        self.session.report_slot();
    }
    fn hit(&mut self, (x, y, z): (i32, i32, i32), face: i32) {
        self.session.hit_block(x, y, z, face);
    }
    fn click(&mut self, (x, y, z): (i32, i32, i32)) {
        self.session.click_block(x, y, z);
    }
    fn break_block(&mut self, (x, y, z): (i32, i32, i32), face: i32, dug: bool) {
        self.session.break_block(x, y, z, face, dug);
    }
    fn tap(&mut self, id: u8, (x, y, z): (i32, i32, i32)) {
        (self.play)(blocks::digging(id, x, y, z));
    }
}
