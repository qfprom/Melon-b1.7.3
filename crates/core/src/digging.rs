//! The mouse buttons of the player in the game: how often a held button clicks, and how a block is dug.
//!
//! The core's own input ([`crate::input`]), the client's single player and its multiplayer all use this.

type BlockAt = (i32, i32, i32);

/// Ticks to wait after a block breaks before the next one takes damage.
const PAUSE_AFTER_BREAK: i32 = 5;

/// Paces the mouse buttons of the local player.
///
/// Per tick: [`Clicks::next_tick`], [`Clicks::press`] for each click, [`Clicks::tick`], [`Clicks::repeats`] for each
/// held button, and [`Clicks::release`] if the left one is up. Then [`Digging::hold`] or [`Digging::stop`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clicks {
    now: i32,
    last: i32,
    /// Ticks left during which left clicks do nothing, after hitting thin air.
    miss: i32,
}

impl Clicks {
    /// As a game starts: the loading screen had the mouse until now.
    pub fn after_screen() -> Self { let mut clicks = Self::default(); clicks.pause(); clicks }
    pub fn next_tick(&mut self) { self.now += 1; }
    /// A screen took the mouse. Clicks count again after the button was up, and held buttons repeat only after a new press.
    pub fn pause(&mut self) { (self.miss, self.last) = (10_000, self.now + 10_000); }
    pub fn tick(&mut self) { if self.miss > 0 { self.miss -= 1; } }
    /// A button went down.
    pub fn press(&mut self) { self.last = self.now; }
    /// Does a held button click again? Every 5 ticks.
    pub fn repeats(&mut self) -> bool {
        let again = self.now - self.last >= 5;
        if again { self.last = self.now; }
        again
    }
    pub fn can_hit(&self) -> bool { self.miss <= 0 }
    /// A left click hit nothing.
    pub fn missed(&mut self) { self.miss = 10; }
    /// The left button is up.
    pub fn release(&mut self) { self.miss = 0; }
}

/// What digging needs to know and do. The player's own world does it at once; on a server it is also reported.
pub trait Ground {
    fn is_remote(&self) -> bool;
    fn block_id(&self, at: BlockAt) -> u8;
    /// Share of a block of this kind that one tick takes off; 1 or more breaks it at once.
    fn dig_speed(&self, id: u8) -> f32;
    /// Digging goes on: a server has to know which slot is in the hand.
    fn report_slot(&mut self) {}
    /// The player starts to hit a block: put out fire on that face, or tell the server.
    fn hit(&mut self, at: BlockAt, face: i32);
    /// The block's own answer to a left click (doors, note blocks, buttons).
    fn click(&mut self, at: BlockAt);
    /// Remove the block and harvest it. `dug` is false when the first hit broke it, which a server is not told.
    fn break_block(&mut self, at: BlockAt, face: i32, dug: bool);
    /// The tapping sound.
    fn tap(&mut self, id: u8, at: BlockAt);
}

/// Progress on the block being broken.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Digging {
    pub at: Option<BlockAt>,
    /// The block breaks at 1.
    pub progress: f32,
    pub prev_progress: f32,
    ticks: i32,
    pause: i32,
    /// Servers are told when digging starts, so there it matters whether it is still the same dig.
    active: bool,
}

impl Digging {
    /// A new tick begins.
    pub fn settle(&mut self) { self.prev_progress = self.progress; }

    /// Progress for the cracks between two ticks.
    pub fn shown(&self, partial: f32) -> f32 {
        if self.progress <= 0.0 { 0.0 } else { self.prev_progress + (self.progress - self.prev_progress) * partial }
    }

    /// The button is up, or the crosshair is on no block.
    pub fn stop(&mut self, remote: bool) {
        self.progress = 0.0;
        if remote { self.active = false; } else { self.pause = 0; }
    }

    /// A left click on a block.
    pub fn start(&mut self, ground: &mut (impl Ground + ?Sized), at: BlockAt, face: i32) {
        let remote = ground.is_remote();
        if remote && self.active && self.at == Some(at) { return; }
        ground.hit(at, face);
        // The click can change the block, but its strength is that of what was clicked.
        let id = ground.block_id(at);
        let solid = id > 0;
        if solid && self.progress == 0.0 { ground.click(at); }
        if solid && ground.dig_speed(id) >= 1.0 {
            ground.break_block(at, face, false);
        } else if remote {
            self.aim(at);
            self.active = true;
        }
    }

    /// The left button is held on a block for one more tick.
    pub fn hold(&mut self, ground: &mut (impl Ground + ?Sized), at: BlockAt, face: i32) {
        let remote = ground.is_remote();
        if remote {
            if !self.active { return; }
            ground.report_slot();
        }
        if self.pause > 0 { self.pause -= 1; return; }
        if self.at != Some(at) {
            if remote { self.start(ground, at, face); } else { self.aim(at); }
            return;
        }
        let id = ground.block_id(at);
        if id == 0 { self.active = false; return; }
        self.progress += ground.dig_speed(id);
        if self.ticks % 4 == 0 { ground.tap(id, at); }
        self.ticks += 1;
        if self.progress >= 1.0 {
            ground.break_block(at, face, true);
            *self = Self { at: self.at, pause: PAUSE_AFTER_BREAK, ..Self::default() };
        }
    }

    fn aim(&mut self, at: BlockAt) {
        *self = Self { at: Some(at), pause: self.pause, active: self.active, ..Self::default() };
    }
}
